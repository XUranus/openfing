---
sidebar_position: 2
title: ARP Blocking
description: How OpenFing uses ARP spoofing to block devices from network access
---

import Mermaid from '@site/src/components/Mermaid';


# ARP Blocking

OpenFing can block devices from accessing the network by sending forged ARP replies. This is used for parental controls (time-based access schedules) and automatic blocking of unknown devices. This document explains how ARP spoofing works, how OpenFing implements it, and the design decisions behind the `ArpBlocker` system.

## How ARP Works

ARP (Address Resolution Protocol) resolves IP addresses to MAC addresses on a local network. Every device maintains an ARP cache -- a table mapping IP addresses to MAC addresses. When a device wants to send a packet to an IP on the same subnet, it looks up the destination MAC in its ARP cache.

### ARP Request and Reply

If the MAC is not cached, the device broadcasts an ARP Request:

```
"Who has 192.168.1.1? Tell 192.168.1.100"
```

The gateway (192.168.1.1) responds with a unicast ARP Reply:

```
"192.168.1.1 is at AA:BB:CC:DD:EE:FF"
```

The requesting device stores this mapping in its ARP cache. Crucially, devices also accept **unsolicited** ARP replies -- if a device receives an ARP reply it did not ask for, it updates its cache anyway. This is the vulnerability that ARP spoofing exploits.

### ARP Cache Poisoning

In ARP spoofing, an attacker sends forged ARP replies to a victim:

```
"192.168.1.1 is at <attacker MAC>"
```

The victim updates its ARP cache and now believes the gateway is at the attacker's MAC address. All traffic the victim sends to the gateway goes to the attacker instead.

## OpenFing's ARP Blocking Implementation

OpenFing's `ArpBlocker` (in `crates/openfing-core/src/network/blocker.rs`) uses bidirectional ARP spoofing to completely isolate a device from the network. It poisons both the gateway's and the victim's ARP caches.

### Bidirectional Spoofing

For each blocked device, OpenFing sends two forged ARP replies per cycle:

1. **To the gateway**: "I am `<victim_ip>`" with OpenFing's MAC as the sender
   - The gateway updates its ARP cache: victim IP -> OpenFing MAC
   - Traffic destined for the victim is now sent to OpenFing (and dropped)

2. **To the victim**: "I am `<gateway_ip>`" with OpenFing's MAC as the sender
   - The victim updates its ARP cache: gateway IP -> OpenFing MAC
   - Traffic the victim sends to the gateway goes to OpenFing (and dropped)

This creates a complete traffic blackhole. The victim cannot reach the gateway, and the gateway cannot reach the victim.

<Mermaid chart={`flowchart LR
    V[Victim<br/>192.168.1.50] -->|Traffic to gateway| O[OpenFing<br/>Spoofed MAC]
    G[Gateway<br/>192.168.1.1] -->|Traffic to victim| O
    O -->|Drop| X[ ]

    style O fill:#f96,stroke:#333
    style X fill:#fff,stroke:#fff,color:#fff`} />

### Packet Construction

Each forged ARP reply is a 42-byte Ethernet frame (14 bytes Ethernet header + 28 bytes ARP payload):

```rust
fn send_arp_reply(
    tx: &mut dyn DataLinkSender,
    sender_mac: MacAddr,    // Our MAC (the spoofer)
    sender_ip: IpAddr,      // IP we're claiming to own
    target_mac: MacAddr,    // Who to send the reply to
    target_ip: IpAddr,      // Who the reply is addressed to
) {
    let mut buf = vec![0u8; 42]; // 14 Ethernet + 28 ARP
    let mut eth = MutableEthernetPacket::new(&mut buf).unwrap();

    eth.set_destination(target_mac);       // Unicast to the target
    eth.set_source(sender_mac);            // Our MAC
    eth.set_ethertype(EtherTypes::Arp);    // 0x0806

    let mut arp = MutableArpPacket::new(eth.payload_mut()).unwrap();
    arp.set_hardware_type(ArpHardwareTypes::Ethernet);
    arp.set_protocol_type(EtherTypes::Ipv4);
    arp.set_hw_addr_len(6);
    arp.set_proto_addr_len(4);
    arp.set_operation(ArpOperations::Reply);  // Reply, not Request
    arp.set_sender_hw_addr(sender_mac);       // Our MAC
    arp.set_sender_proto_addr(sender_v4);     // The IP we're claiming
    arp.set_target_hw_addr(target_mac);       // Recipient's MAC
    arp.set_target_proto_addr(target_v4);     // Recipient's IP

    tx.send_to(eth.packet(), None);
}
```

The key insight is that `sender_mac` and `sender_ip` are decoupled parameters -- the function can claim any IP belongs to any MAC.

## ArpBlocker Struct Design

### Data Structures

```rust
/// Combined block state (single mutex for atomicity)
struct BlockState {
    blocked: HashSet<IpAddr>,              // Set of blocked IPs
    target_macs: HashMap<IpAddr, MacAddr>, // IP -> MAC mapping for blocked devices
}

pub struct ArpBlocker {
    interface: NetworkInterface,       // Network interface to operate on
    our_mac: MacAddr,                  // Our MAC address (the "attacker")
    gateway_ip: IpAddr,                // Gateway IP address
    gateway_mac: MacAddr,              // Gateway's real MAC (resolved at init)
    state: Arc<Mutex<BlockState>>,     // Shared block state
    running: Arc<AtomicBool>,          // Background thread control flag
    handle: Option<JoinHandle<()>>,    // Background thread handle
}
```

### Background Thread

The `ArpBlocker` spawns a native OS thread (not a tokio task) that runs the `block_loop` function. A native thread is used because:

1. The loop calls `std::thread::sleep` for the 2-second interval
2. It holds a `pnet` raw Ethernet channel which is not async-compatible
3. It needs to run independently of the tokio runtime lifecycle

```rust
pub fn start(&mut self) {
    if self.running.load(Ordering::SeqCst) { return; }
    self.running.store(true, Ordering::SeqCst);

    let state = self.state.clone();
    let running = self.running.clone();
    // ... clone other fields ...

    let handle = std::thread::spawn(move || {
        if let Err(e) = block_loop(iface, our_mac, gateway_ip, gateway_mac, state, running) {
            warn!("ArpBlocker thread exited with error: {}", e);
        }
    });

    self.handle = Some(handle);
}
```

### The Block Loop

The background thread runs a continuous loop that:

1. Locks the state mutex and collects the current set of blocked targets
2. Detects unblocked IPs (present in `prev_blocked` but not in current `blocked`)
3. Sends spoofing ARP replies for all blocked targets (2 per target)
4. Sends restoration ARP replies for recently-unblocked devices
5. Updates the `prev_blocked` snapshot
6. Sleeps for 2 seconds (`ARP_REPLY_INTERVAL`)

```rust
fn block_loop(...) -> Result<()> {
    let mut prev_blocked: HashSet<IpAddr> = HashSet::new();

    while running.load(Ordering::SeqCst) {
        // 1. Snapshot current state
        let (targets, unblocked) = {
            let s = state.lock().unwrap_or_else(|e| e.into_inner());
            let targets: Vec<(IpAddr, MacAddr)> = s.blocked.iter()
                .filter_map(|ip| s.target_macs.get(ip).map(|mac| (*ip, *mac)))
                .collect();
            let unblocked: Vec<IpAddr> = prev_blocked.difference(&s.blocked).copied().collect();
            (targets, unblocked)
        };

        // 2. Send blocking ARP replies
        for (victim_ip, victim_mac) in &targets {
            // To gateway: "I am <victim_ip>" with our MAC
            send_arp_reply(&mut *tx, our_mac, *victim_ip, gateway_mac, gateway_ip);
            // To victim: "I am <gateway_ip>" with our MAC
            send_arp_reply(&mut *tx, our_mac, gateway_ip, *victim_mac, *victim_ip);
        }

        // 3. Send restoration ARP replies for unblocked devices
        for victim_ip in &unblocked {
            send_arp_reply(&mut *tx, gateway_mac, gateway_ip, MacAddr::broadcast(), gateway_ip);
        }

        // 4. Update snapshot and sleep
        {
            let s = state.lock().unwrap_or_else(|e| e.into_inner());
            prev_blocked = s.blocked.clone();
        }
        std::thread::sleep(ARP_REPLY_INTERVAL); // 2 seconds
    }
    Ok(())
}
```

## Sequence Diagram: Blocking and Unblocking

<Mermaid chart={`sequenceDiagram
    participant U as User/UI
    participant AB as ArpBlocker
    participant BL as Background Thread
    participant G as Gateway
    participant V as Victim Device

    Note over AB: Initialization
    U->>AB: ArpBlocker::new(interface)
    AB->>AB: Resolve gateway MAC via ARP
    U->>AB: blocker.start()
    AB->>BL: Spawn background thread

    Note over U,V: Blocking a device
    U->>AB: blocker.block(victim_ip, victim_mac)
    AB->>AB: Insert into BlockState mutex
    BL->>BL: Lock mutex, read blocked set
    BL->>G: ARP Reply: "victim_ip is at our_mac"
    BL->>V: ARP Reply: "gateway_ip is at our_mac"
    Note over G,V: Both caches poisoned

    Note over BL: Every 2 seconds, repeat spoofing

    Note over U,V: Unblocking a device
    U->>AB: blocker.unblock(&victim_ip)
    AB->>AB: Remove from BlockState mutex
    BL->>BL: Lock mutex, detect unblock (set difference)
    BL->>G: ARP Reply: "gateway_ip is at gateway_mac" (restoration)
    Note over G: Gateway cache restored`} />

## Mutex Design

### Single Mutex for Atomicity

The `BlockState` struct uses a single `std::sync::Mutex` to protect both the `blocked` set and the `target_macs` map. This ensures atomicity -- the background thread always reads a consistent snapshot of both fields.

```rust
// GOOD: Single mutex -- atomic read of both fields
let s = state.lock().unwrap_or_else(|e| e.into_inner());
let targets: Vec<_> = s.blocked.iter()
    .filter_map(|ip| s.target_macs.get(ip).map(|mac| (*ip, *mac)))
    .collect();
drop(s);
```

If `blocked` and `target_macs` had separate mutexes, a TOCTOU (Time-of-Check-Time-of-Use) race could occur:

```rust
// BAD: Separate mutexes -- race condition
let blocked = blocked_mutex.lock().unwrap().clone();
// Another thread could modify target_macs here
let macs = macs_mutex.lock().unwrap();
// blocked and macs are now inconsistent
```

### Poison Recovery

All lock acquisitions use `unwrap_or_else(|e| e.into_inner())` to recover from poisoned mutexes. If a previous lock holder panicked, the mutex enters a "poisoned" state. Rather than propagating the panic, OpenFing recovers the inner data and continues:

```rust
let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
```

### std::sync::Mutex vs tokio::sync::Mutex

The `ArpBlocker` uses `std::sync::Mutex` rather than `tokio::sync::Mutex` because:

1. The background thread is a native OS thread, not a tokio task
2. Locks are held for very short durations (insert/remove operations)
3. `std::sync::Mutex` is faster for short critical sections
4. No `.await` occurs while the lock is held

## Gateway MAC Resolution

Before the `ArpBlocker` can send spoofed packets, it must know the gateway's real MAC address. This is resolved at initialization using a two-stage strategy:

### Strategy 1: Parse /proc/net/arp (Linux)

The kernel maintains an ARP cache in `/proc/net/arp`. OpenFing reads this file directly -- no raw socket needed:

```rust
fn try_arp_cache(target_ip: IpAddr) -> Option<MacAddr> {
    let content = std::fs::read_to_string("/proc/net/arp").ok()?;
    let target_str = target_ip.to_string();
    for line in content.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 4 && fields[0] == target_str && fields[2] != "0x0" {
            return parse_mac(fields[3]);
        }
    }
    None
}
```

The `fields[2] != "0x0"` check filters out incomplete ARP entries (devices that did not respond to ARP).

### Strategy 2: Send ARP Request

If the ARP cache does not contain the gateway entry, OpenFing sends a direct ARP Request and waits for the reply:

```rust
fn arp_request_resolve(iface: &NetworkInterface, gateway_ip: IpAddr) -> Result<MacAddr> {
    // Build ARP Request packet
    // ... set ARP fields for Request ...

    // Send and wait for reply (3-second deadline)
    tx.send_to(eth.packet(), None);
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        match rx.next() {
            Ok(frame) => {
                // Parse Ethernet -> ARP -> check if reply from gateway
                if arp.get_operation() == ArpOperations::Reply
                    && arp.get_sender_proto_addr() == gateway_v4 {
                    return Ok(arp.get_sender_hw_addr());
                }
            }
            Err(_) => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    bail!("ARP request timeout: could not resolve MAC for {}", gateway_ip)
}
```

## How Unblocking Works

When a device is unblocked, the `block_loop` detects the change by computing the set difference between `prev_blocked` (the snapshot from the previous cycle) and the current `blocked` set.

Restoration is best-effort. OpenFing broadcasts the gateway's real MAC with the gateway's IP to clear stale ARP entries on the network. However, it does not know the victim's real MAC (it was never stored), so the victim's ARP cache must be cleared by the victim itself (typically through ARP cache timeout or a reboot).

```rust
// Restoration: broadcast the gateway's real MAC
send_arp_reply(
    &mut *tx,
    gateway_mac,       // Gateway's real MAC
    gateway_ip,        // Gateway's IP
    MacAddr::broadcast(),  // Broadcast to all
    gateway_ip,        // "Gateway IP is at gateway MAC"
);
```

The victim will eventually re-ARP for the gateway and receive the correct mapping. The 2-second spoofing interval means the maximum recovery time after unblocking is approximately 2 seconds plus the victim's ARP cache timeout.

## Use Cases

### Parental Controls

The parental control system uses time-based schedule rules stored in the database:

```sql
CREATE TABLE IF NOT EXISTS schedule_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    device_ip TEXT NOT NULL,
    block_start_hour INTEGER NOT NULL,
    block_end_hour INTEGER NOT NULL,
    days_of_week TEXT NOT NULL,
    enabled INTEGER NOT NULL DEFAULT 1,
    created_at INTEGER NOT NULL
);
```

Every scan cycle, the background monitor checks if the current time falls within any active schedule rule. If so, it calls `blocker.block(ip, mac)`. When the time window expires, it calls `blocker.unblock(&ip)`.

```rust
// In the background monitor (apps/desktop/src-tauri/src/main.rs)
let active_rules = db.get_active_schedule_rules(hour, &day_name)?;
for rule in &active_rules {
    if let Some(mac_str) = last_results.iter().find(|d| d.ip == rule.ip).and_then(|d| d.mac) {
        let mac = parse_mac(&mac_str);
        blocker.block(rule.ip, mac);
    }
}
```

### Auto-Block Unknown Devices

When `settings.auto_block_unknown` is enabled, the background monitor blocks any newly discovered device that is not already in the database:

```rust
// In the background monitor
MonitorEvent::NewDevice { ip, mac, .. } => {
    if !db.is_device_blocked(ip) {
        db.block_device(ip, mac, "auto-block");
        if let Some(mac_addr) = mac.and_then(|m| parse_mac(&m)) {
            blocker.block(*ip, mac_addr);
        }
    }
}
```

### Manual Block/Unblock

Users can manually block or unblock devices through the UI, which calls Tauri commands that update both the database and the `ArpBlocker`:

```rust
#[tauri::command]
pub fn block_device(state: State<ScannerState>, ip: String, mac: String) -> Result<(), String> {
    let ip_addr: IpAddr = ip.parse().map_err(|e| format!("Invalid IP: {}", e))?;
    let mac_addr = parse_mac_addr(&mac)?;

    // Save to database
    state.db.block_device(&ip, &mac, "manual").map_err(|e| e.to_string())?;

    // Engage ARP blocker
    if let Ok(blocker) = state.blocker.lock() {
        if let Some(ref blocker) = *blocker {
            blocker.block(ip_addr, mac_addr);
        }
    }
    Ok(())
}
```

## Security and Ethical Considerations

### Network Disruption

ARP blocking disrupts network connectivity for the targeted device. The device loses all network access -- not just internet, but also local network services like printers, file shares, and streaming. This is by design for parental controls, but should be used carefully.

### Self-Blocking Risk

If OpenFing blocks its own IP address, it loses network access along with the target. The `ArpBlocker` does not currently guard against this -- the caller is responsible for not blocking the host running OpenFing.

### Scope of Effect

ARP blocking only works on the local subnet (Layer 2 broadcast domain). It cannot block devices on different VLANs or subnets. It also does not affect devices with static ARP entries (rare on consumer devices).

### Detection

ARP spoofing is detectable by ARP monitoring tools. Devices with intrusion detection systems may alert on unexpected ARP replies. On managed switches, features like Dynamic ARP Inspection (DAI) or port security can mitigate ARP spoofing.

### Restoration Limitations

The restoration mechanism after unblocking is best-effort. OpenFing broadcasts the gateway's real MAC but does not know the victim's real MAC. In practice, the victim's ARP cache times out within 30-60 seconds on most operating systems, and the victim re-ARPs for the gateway to get the correct mapping.

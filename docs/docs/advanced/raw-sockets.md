---
sidebar_position: 1
title: Raw Sockets
description: How OpenFing uses raw sockets for ARP scanning, ICMP ping, and traceroute
---

import Mermaid from '@site/src/components/Mermaid';


# Raw Sockets

OpenFing relies on raw sockets to perform low-level network operations that standard socket APIs cannot provide. This document explains how raw sockets work in the project, the three main use cases (ARP scanning, ICMP ping, and traceroute), the permission model across operating systems, and the security considerations involved.

## What Are Raw Sockets?

A raw socket gives a program direct access to network packets at the IP layer or below, bypassing the kernel's normal TCP/UDP processing. Normal sockets operate at the transport layer -- you send and receive byte streams through TCP or UDP. Raw sockets let you construct and inspect the actual wire-format bytes of protocols like ARP and ICMP, which have no transport-layer abstraction.

OpenFing uses raw sockets for three operations that cannot be implemented with standard sockets:

| Operation | Socket Type | Why Raw Is Needed |
|-----------|------------|-------------------|
| ARP scanning | `AF_PACKET` / `SOCK_RAW` (Ethernet) | ARP operates below IP; there is no TCP/UDP equivalent |
| ICMP ping | `AF_INET` / `SOCK_RAW` / `IPPROTO_ICMP` | ICMP is a network-layer protocol, not transport-layer |
| Traceroute | `AF_INET` / `SOCK_RAW` / `IPPROTO_ICMP` | Must receive ICMP Time Exceeded (type 11) from routers |

## ARP Scanning

ARP (Address Resolution Protocol) maps IP addresses to MAC addresses on a local network. OpenFing uses ARP scanning as its primary device discovery method on local subnets because ARP is the most reliable way to find hosts that block ICMP pings.

### How ARP Works

ARP operates at the data link layer (Layer 2). When a host wants to communicate with another host on the same subnet, it broadcasts an ARP Request: "Who has IP 192.168.1.10? Tell 192.168.1.1." The target host responds with an ARP Reply: "192.168.1.10 is at AA:BB:CC:DD:EE:FF."

OpenFing sends an ARP Request for every IP in the subnet and collects the replies. This is faster and more reliable than ICMP ping for local discovery because:

- ARP operates at Layer 2 and cannot be blocked by host firewalls
- ARP replies arrive within milliseconds (no TCP handshake overhead)
- Every device on a LAN must respond to ARP to participate in IP networking

### Packet Construction with pnet

OpenFing uses the [pnet](https://docs.rs/pnet) crate to construct raw Ethernet frames containing ARP payloads. The implementation lives in `crates/openfing-core/src/scanner/arp.rs`.

Each ARP request is a 42-byte Ethernet frame: 14 bytes of Ethernet header plus 28 bytes of ARP payload.

```rust
// Build the Ethernet frame
let mut ethernet_buffer = vec![0u8; 42];
let mut ethernet_packet = MutableEthernetPacket::new(&mut ethernet_buffer).unwrap();

ethernet_packet.set_destination(MacAddr::broadcast());  // FF:FF:FF:FF:FF:FF
ethernet_packet.set_source(iface_mac);                   // Our MAC address
ethernet_packet.set_ethertype(EtherTypes::Arp);          // 0x0806

// Build the ARP payload inside the Ethernet frame
let mut arp_buffer = vec![0u8; 28];
let mut arp_packet = MutableArpPacket::new(&mut arp_buffer).unwrap();

arp_packet.set_hardware_type(ArpHardwareTypes::Ethernet);  // 1
arp_packet.set_protocol_type(EtherTypes::Ipv4);            // 0x0800
arp_packet.set_hw_addr_len(6);                              // MAC = 6 bytes
arp_packet.set_proto_addr_len(4);                           // IPv4 = 4 bytes
arp_packet.set_operation(ArpOperations::Request);           // ARP Request (1)
arp_packet.set_sender_hw_addr(iface_mac);                   // Our MAC
arp_packet.set_sender_proto_addr(iface_ip);                 // Our IP
arp_packet.set_target_hw_addr(MacAddr::zero());             // Unknown (00:00:00:00:00:00)
arp_packet.set_target_proto_addr(target_ip);                // Target IP we're looking for

// Attach ARP payload to Ethernet frame and send
ethernet_packet.set_payload(arp_packet.packet());
tx.send_to(ethernet_packet.packet(), None);
```

### Channel Setup

pnet opens a raw Ethernet channel on the network interface. The channel provides a sender (`tx`) and receiver (`rx`) pair:

```rust
let config = Config {
    write_buffer_size: 4096,
    read_buffer_size: 4096,
    ..Default::default()
};

let (mut tx, mut rx) = match datalink::channel(&pnet_iface, config) {
    Ok(Channel::Ethernet(tx, rx)) => (tx, rx),
    Ok(_) => anyhow::bail!("Unsupported channel type"),
    Err(e) => anyhow::bail!("Failed to create channel: {}", e),
};
```

On Linux, this creates an `AF_PACKET` socket. On macOS, it uses BPF (Berkeley Packet Filter). On Windows, it uses Npcap.

### Scanning Loop

The scanner iterates over every host in the subnet (calculated from the interface IP and netmask), sends one ARP request per host, then collects replies for 2 seconds:

```rust
// Send ARP requests for all hosts
for i in 1..=host_count {
    let target_ip = Ipv4Addr::from(net_u32 + i);
    if target_ip == iface_ip { continue; }  // Skip ourselves
    // ... construct and send ARP request ...
}

// Collect responses for ARP_TIMEOUT_MS (2000ms)
let deadline = std::time::Instant::now() + Duration::from_millis(ARP_TIMEOUT_MS);
while std::time::Instant::now() < deadline {
    match rx.next() {
        Ok(frame) => {
            if let Some(eth) = EthernetPacket::new(frame) {
                if eth.get_ethertype() == EtherTypes::Arp {
                    if let Some(arp) = ArpPacket::new(eth.payload()) {
                        if arp.get_operation() == ArpOperations::Reply {
                            // Extract source IP and MAC from the reply
                            let src_ip = IpAddr::V4(arp.get_sender_proto_addr());
                            let src_mac = MacAddress::new(&arp.get_sender_hw_addr().to_string());
                            // ... add to device list ...
                        }
                    }
                }
            }
        }
        Err(e) => break,
    }
}
```

### ARP Packet Format

```
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|         Hardware Type (1)     |        Protocol Type (0x0800) |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
| HW Len (6)   | Proto Len (4) |        Operation (1=Req/2=Rep)|
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Sender MAC Address (6 bytes)                |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Sender IPv4 Address (4 bytes)               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Target MAC Address (6 bytes)                |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                   Target IPv4 Address (4 bytes)               |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

## ICMP Ping

OpenFing uses ICMP Echo Request/Reply for host discovery beyond the local subnet and for measuring round-trip latency and TTL (used for OS fingerprinting).

### surge-ping Crate

Unlike ARP scanning, the ICMP ping implementation uses the [surge-ping](https://docs.rs/surge-ping) crate rather than hand-crafted packets. surge-ping handles ICMP socket creation, packet construction, checksum calculation, and reply matching internally. It opens a `SOCK_RAW` socket with `IPPROTO_ICMP`.

```rust
use surge_ping::{Client, Config as PingConfig};

let client = Client::new(&PingConfig::default())?;
let mut pinger = client.pinger(host, surge_ping::PingIdentifier(0)).await;
pinger.timeout(std::time::Duration::from_millis(1500));

// Send PING_COUNT (2) ICMP Echo Requests
for i in 0..PING_COUNT {
    match pinger.ping(surge_ping::PingSequence(i as u16), &[]).await {
        Ok((packet, rtt)) => {
            total_rtt += rtt.as_secs_f64() * 1000.0;
            // Extract TTL from the ICMPv4 reply header
            if let surge_ping::IcmpPacket::V4(ref v4) = packet {
                last_ttl = v4.get_ttl().unwrap_or(0);
            }
        }
        Err(e) => { /* host unreachable */ }
    }
}
```

### TTL Extraction and OS Guessing

The TTL (Time To Live) field in the IP header is decremented by each router. Different operating systems set different initial TTL values. By reading the TTL from an ICMP reply, OpenFing can guess the remote OS:

```rust
pub fn guess_os_from_ttl(ttl: u8) -> Option<String> {
    match ttl {
        120..=128 => Some("Windows".to_string()),       // Default TTL: 128
        56..=64   => Some("Linux/macOS".to_string()),    // Default TTL: 64
        248..=255 => Some("Network Device".to_string()), // Default TTL: 255
        240..=247 => Some("Unix/Solaris".to_string()),   // Default TTL: 250
        _ => None,
    }
}
```

The TTL ranges account for the fact that packets may have traversed several hops before reaching OpenFing. A Windows host 8 hops away would show TTL 120 (128 - 8).

| OS Family | Default TTL | Detection Range |
|-----------|-------------|-----------------|
| Windows | 128 | 120 - 128 |
| Linux / macOS / Android | 64 | 56 - 64 |
| Cisco / Network Equipment | 255 | 248 - 255 |
| Solaris / AIX | 250 | 240 - 247 |

### Ping Sweep with Concurrency Control

For subnet-wide discovery, OpenFing spawns one async task per host but limits concurrency with a `tokio::sync::Semaphore`:

```rust
let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(100));
let mut handles = Vec::new();

for i in 1..=host_count {
    let target = IpAddr::V4(Ipv4Addr::from(net_u32 + i));
    let sem = sem.clone();

    let handle = tokio::spawn(async move {
        let _permit = sem.acquire_owned().await.unwrap();
        match ping_with_ttl_and_timeout(target, timeout_ms).await {
            Ok((rtt, ttl)) => Ok(Some((target, rtt, ttl))),
            Err(_) => Ok(None),
        }
    });
    handles.push(handle);
}
```

The semaphore cap of 100 prevents resource exhaustion on large subnets while still achieving high parallelism.

## Traceroute

Traceroute maps the network path to a target by sending packets with incrementing TTL values. When a router receives a packet with TTL=1, it decrements it to 0, discards the packet, and sends back an ICMP Time Exceeded message. By incrementing TTL from 1 to 30, traceroute discovers each hop along the path.

### Raw ICMP Socket

Unlike the ping implementation, traceroute uses direct `libc` syscalls to create a raw ICMP socket. This is necessary because traceroute must receive ICMP Time Exceeded (type 11) messages, which surge-ping does not expose.

```rust
// Create a raw ICMP socket (requires CAP_NET_RAW on Linux)
let sock = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };

// Set the TTL on outgoing packets
let ttl_val = ttl as libc::c_int;
unsafe {
    libc::setsockopt(
        sock,
        libc::IPPROTO_IP,
        libc::IP_TTL,
        &ttl_val as *const _ as *const libc::c_void,
        std::mem::size_of::<libc::c_int>() as libc::socklen_t,
    );
}

// Set receive timeout (2 seconds)
let tv = libc::timeval {
    tv_sec: 2,
    tv_usec: 0,
};
unsafe {
    libc::setsockopt(
        sock,
        libc::SOL_SOCKET,
        libc::SO_RCVTIMEO,
        &tv as *const _ as *const libc::c_void,
        std::mem::size_of::<libc::timeval>() as libc::socklen_t,
    );
}
```

### ICMP Echo Request Construction

OpenFing constructs ICMP Echo Request packets by hand. The packet is minimal: 8 bytes of header plus a timestamp payload for RTT measurement.

```rust
fn build_icmp_echo(id: u16, seq: u16) -> Vec<u8> {
    let mut pkt = vec![8u8, 0, 0, 0]; // Type=8 (Echo Request), Code=0, Checksum=0
    pkt.extend_from_slice(&id.to_be_bytes());   // Identifier
    pkt.extend_from_slice(&seq.to_be_bytes());  // Sequence number

    // Payload: timestamp for RTT measurement
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    pkt.extend_from_slice(&now.to_be_bytes());

    // Calculate and insert checksum
    let checksum = icmp_checksum(&pkt);
    pkt[2] = (checksum >> 8) as u8;
    pkt[3] = (checksum & 0xff) as u8;

    pkt
}
```

### ICMP Checksum

The ICMP checksum is a ones-complement sum over 16-bit words, with carry folding:

```rust
fn icmp_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum += ((data[i] as u32) << 8) | (data[i + 1] as u32);
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;  // Pad odd byte with zero
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);  // Fold carry bits
    }
    !(sum as u16)
}
```

### Response Validation

When the raw socket receives a response, it may be one of three ICMP types. OpenFing validates each to ensure it matches the original probe:

```rust
fn validate_icmp_response(data: &[u8], expected_id: u16, expected_seq: u16, ...) -> bool {
    let icmp_type = data[0];

    match icmp_type {
        // Echo Reply (type 0) -- from the final target
        0 => {
            let reply_id = u16::from_be_bytes([data[4], data[5]]);
            let reply_seq = u16::from_be_bytes([data[6], data[7]]);
            reply_id == expected_id && reply_seq == expected_seq
        }
        // Time Exceeded (type 11) -- from an intermediate router
        11 => {
            // Minimum: 8 (ICMP) + 20 (IP) + 8 (inner ICMP) = 36 bytes
            if data.len() < 36 { return false; }
            // Verify inner IP protocol is ICMP (1)
            let inner_ip_proto = data[8 + 9];
            if inner_ip_proto != 1 { return false; }
            // Verify inner ICMP is Echo Request (type 8) with our ID/seq
            let inner_type = data[28];
            let inner_id = u16::from_be_bytes([data[32], data[33]]);
            let inner_seq = u16::from_be_bytes([data[34], data[35]]);
            inner_type == 8 && inner_id == expected_id && inner_seq == expected_seq
        }
        // Destination Unreachable (type 3) -- same structure as Time Exceeded
        3 => { /* same validation as type 11 */ }
        _ => false,
    }
}
```

The Time Exceeded response embeds the original IP header and the first 8 bytes of the original ICMP packet. OpenFing parses this embedded header to verify the response belongs to its probe.

### Traceroute Flow

<Mermaid chart={`sequenceDiagram
    participant O as OpenFing
    participant R1 as Router 1
    participant R2 as Router 2
    participant R3 as Router 3
    participant T as Target

    Note over O: TTL=1
    O->>R1: ICMP Echo Request (TTL=1)
    R1-->>O: ICMP Time Exceeded (type 11)

    Note over O: TTL=2
    O->>R1: ICMP Echo Request (TTL=2)
    R1->>R2: Forward (TTL=1)
    R2-->>O: ICMP Time Exceeded (type 11)

    Note over O: TTL=3
    O->>R1: ICMP Echo Request (TTL=3)
    R1->>R2: Forward (TTL=2)
    R2->>R3: Forward (TTL=1)
    R3-->>O: ICMP Time Exceeded (type 11)

    Note over O: TTL=4
    O->>R1: ICMP Echo Request (TTL=4)
    R1->>R2: Forward (TTL=3)
    R2->>R3: Forward (TTL=2)
    R3->>T: Forward (TTL=1)
    T-->>O: ICMP Echo Reply (type 0)
    Note over O: Target reached -- stop`} />

## Permission Model

Raw sockets require elevated privileges because they can be used to sniff traffic, forge packets, and perform denial-of-service attacks. Each operating system handles this differently.

### Linux: CAP_NET_RAW

On Linux, creating `AF_PACKET` or `SOCK_RAW` sockets requires the `CAP_NET_RAW` capability. OpenFing detects this at startup by attempting to create a raw socket:

```rust
pub fn check_scan_permissions() -> PermissionStatus {
    #[cfg(target_os = "linux")]
    {
        let result = unsafe {
            libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be())
        };
        if result >= 0 {
            unsafe { libc::close(result); }
            return PermissionStatus { has_permission: true, needs_elevation: false };
        }
        return PermissionStatus { has_permission: false, needs_elevation: true };
    }
}
```

If the capability is missing, OpenFing uses `pkexec` (polkit) to run `setcap` on its own binary:

```bash
# set-caps.sh -- grants raw socket capability to the OpenFing binary
/usr/bin/setcap cap_net_raw,cap_net_admin+ep "$BINARY_PATH"
```

The polkit policy (`com.openfing.scanner.policy`) authorizes this action for active desktop sessions with `auth_admin_keep`, so the user enters their password once per session.

**Alternative**: Run OpenFing with `sudo`, or set the capability manually:
```bash
sudo setcap cap_net_raw,cap_net_admin+ep /path/to/openfing
```

### macOS: Root or BPF

On macOS, raw sockets require either:
- Running as root (`sudo openfing`)
- Access to `/dev/bpf*` devices (BPF - Berkeley Packet Filter)

pnet on macOS uses BPF automatically. The BPF devices are typically owned by group `wheel` with mode `0600`. Adding the user to the `wheel` group or setting appropriate permissions on BPF devices can allow non-root access, but this is uncommon.

### Windows: Npcap

On Windows, raw packet access requires [Npcap](https://npcap.com/) (the successor to WinPcap). Npcap provides a driver that allows user-mode applications to capture and send raw packets. The Npcap installer offers a "WinPcap API-compatible Mode" option that pnet requires.

Windows does not have a Linux-style capability system. If Npcap is installed, any user can use raw sockets. If it is not installed, ARP scanning fails gracefully.

### Platform-Specific Gateway Detection

Each platform requires different methods to discover the default gateway:

<Mermaid chart={`flowchart TD
    A[Detect Gateway] --> B{Operating System?}
    B -->|Linux| C["Parse /proc/net/route<br/>(destination 00000000)"]
    B -->|macOS| D["Parse \`netstat -rn -f inet\`<br/>(line starting with 'default')"]
    B -->|Windows| E["Parse \`ipconfig\` output<br/>(line containing 'Default Gateway')"]
    C --> F[Gateway IP]
    D --> F
    E --> F`} />

## Security Considerations

### Packet Forgery Risk

Raw sockets allow forging arbitrary packets, including spoofed source IPs. OpenFing only uses this capability for legitimate ARP scanning and traceroute, but the same access could be used for:

- ARP spoofing / man-in-the-middle attacks
- IP address spoofing
- ICMP flood attacks

This is why operating systems restrict raw socket access to privileged users.

### Minimal Privilege Principle

OpenFing requests only `CAP_NET_RAW` and `CAP_NET_ADMIN` on Linux, not full root access. This follows the principle of least privilege -- the binary gets exactly the capabilities it needs and nothing more.

### Capability Persistence

The `setcap` command sets file capabilities that persist across reboots. This means the user does not need to enter their password every time OpenFing starts. However, it also means any code that runs the OpenFing binary inherits raw socket access.

### Network Interface Selection

OpenFing only operates on the interface selected by the user. It enumerates available interfaces via `pnet::datalink::interfaces()` and filters for non-loopback, up interfaces. The scanning code uses the selected interface's IP, netmask, and MAC address -- it does not attempt to scan interfaces it does not own.

## Raw Socket Usage Summary

| Location | Socket Type | Purpose |
|----------|------------|---------|
| `scanner/arp.rs` | `pnet::datalink::Channel::Ethernet` | Send/receive raw Ethernet frames for ARP |
| `scanner/icmp.rs` | `surge_ping` (internal `SOCK_RAW`) | ICMP Echo ping with TTL extraction |
| `network/traceroute.rs` | `libc::socket(AF_INET, SOCK_RAW, IPPROTO_ICMP)` | Receive ICMP Time Exceeded from routers |
| `commands/scanner.rs` | `libc::socket(AF_PACKET, SOCK_RAW, ETH_P_ALL)` | Permission probe -- can we create raw sockets? |

## Key Dependencies

| Crate | Version | Role |
|-------|---------|------|
| `pnet` | 0.35 | Raw Ethernet frame construction (ARP), interface enumeration |
| `surge-ping` | 0.8 | ICMP Echo ping with TTL extraction |
| `libc` | workspace | Raw `SOCK_RAW` socket syscalls for traceroute and permission probing |

---
sidebar_position: 4
title: Performance
description: How OpenFing achieves fast scanning through async concurrency and optimized I/O
---

# Performance

OpenFing is designed to scan networks quickly and handle large subnets without overwhelming system resources. This document covers the async runtime model, concurrency control, parallel discovery, database optimization, memory management patterns, and practical profiling guidance.

## Async Runtime: Tokio Multi-Threaded Scheduler

OpenFing uses [Tokio](https://tokio.rs/) as its async runtime with the multi-threaded scheduler. This is configured in the Tauri desktop application entry point:

```rust
#[tokio::main]
async fn main() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

The `#[tokio::main]` macro creates a multi-threaded runtime with a worker thread per CPU core. This allows OpenFing to run hundreds of concurrent network I/O operations (TCP connections, ICMP pings, DNS lookups) without blocking OS threads.

### Why Async Matters for Network Scanning

A synchronous port scanner that connects to 24 ports sequentially with 1-second timeouts takes at least 24 seconds per host. An async scanner launches all 24 connections concurrently and waits for them in parallel, completing in roughly 1 second per host.

For a /24 subnet (254 hosts), sequential scanning would take over 100 minutes. With async concurrency, the entire scan completes in seconds.

## Port Scanning Concurrency

### Semaphore-Based Limiting

OpenFing uses `tokio::sync::Semaphore` to limit the number of concurrent port scan tasks. Without a semaphore, scanning 72 ports on 254 hosts would spawn 18,288 tasks simultaneously, potentially exhausting file descriptors and overwhelming the network stack.

```rust
pub async fn scan_ports_with_concurrency(
    ip: IpAddr,
    ports: &[u16],
    concurrency: usize,
) -> Result<Vec<Port>> {
    let sem = Arc::new(tokio::sync::Semaphore::new(concurrency));
    let mut handles = Vec::new();

    for &port in ports {
        let sem = sem.clone();
        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await?;
            let result = scan_tcp_port(ip, port).await;
            Ok::<_, anyhow::Error>(result)
        });
        handles.push(handle);
    }

    let mut open_ports = Vec::new();
    for handle in handles {
        match handle.await {
            Ok(Ok(Ok(Some(port_info)))) => open_ports.push(port_info),
            _ => {} // Ignore errors and closed ports
        }
    }
    Ok(open_ports)
}
```

The semaphore permit is acquired as an `OwnedSemaphorePermit` and held for the duration of the task. When the task completes, the permit is automatically released, allowing the next queued task to proceed.

### Concurrency Configuration

The default concurrency limit is 200 concurrent TCP connections per host, configurable via `ScanConfig`:

```rust
pub struct ScanConfig {
    pub scan_timeout_ms: u64,          // Default: 1000ms
    pub port_scan_concurrency: usize,  // Default: 200
    pub use_extended_ports: bool,      // Default: false
}
```

| Parameter | Default | Effect |
|-----------|---------|--------|
| `port_scan_concurrency` | 200 | Max simultaneous TCP connections per host |
| `scan_timeout_ms` | 1000 | TCP connect timeout in milliseconds |
| `use_extended_ports` | false | 24 common ports vs 72 extended ports |

### Why 200 and Not Unlimited?

Each concurrent TCP connection consumes a file descriptor and a small amount of kernel memory. On Linux, the default file descriptor limit is typically 1024. With 200 concurrent connections, there is comfortable headroom for the rest of the application. The semaphore also prevents SYN flood behavior that could trigger network intrusion detection systems.

## Parallel Discovery: ARP, ICMP, mDNS

The full scan in `Scanner::full_scan()` runs discovery methods sequentially (ARP first, then ICMP, then DNS, then mDNS) because each stage may enrich results from the previous one:

```rust
pub async fn full_scan(&self) -> Result<Vec<Device>> {
    // 1. ARP scan for local subnet (Layer 2 discovery)
    let mut devices = arp::scan_subnet(&self.interface).await?;

    // 2. ICMP ping sweep (Layer 3 discovery -- catches devices ARP missed)
    let ping_results = icmp::ping_sweep_with_timeout(
        &self.interface, self.config.scan_timeout_ms
    ).await?;

    // Merge ping results into device list
    for (ip, rtt, ttl) in ping_results {
        if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
            device.rtt_ms = Some(rtt);
            if device.os_guess.is_none() {
                device.os_guess = icmp::guess_os_from_ttl(ttl);
            }
        } else {
            // New device found by ICMP but not by ARP
            devices.push(Device { ip, ... });
        }
    }

    // 3. Reverse DNS for hostnames
    for device in &mut devices {
        if device.hostname.is_none() {
            if let Ok(name) = dns::reverse_lookup(device.ip).await {
                device.hostname = Some(name);
            }
        }
    }

    // 4. mDNS service discovery
    if let Ok(mdns_services) = mdns::discover_services().await {
        // Enrich hostnames from mDNS
    }

    Ok(devices)
}
```

### ICMP Ping Sweep Concurrency

The ICMP ping sweep spawns one task per host, capped at 100 concurrent pings via semaphore:

```rust
pub async fn ping_sweep_with_timeout(
    iface: &NetworkInterface,
    timeout_ms: u64,
) -> Result<Vec<(IpAddr, f64, u8)>> {
    let sem = Arc::new(tokio::sync::Semaphore::new(100));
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
    // ... collect results ...
}
```

On a /24 subnet (254 hosts), all 254 pings are launched nearly simultaneously but only 100 run at a time. With a 1500ms timeout, the worst case is approximately 4 seconds (254 / 100 * 1500ms).

### Per-Host Scanning Parallelism

When scanning a single host in detail (`Scanner::scan_host`), the ping and port scan run sequentially because the port scan benefits from knowing the host is online (from the ping result):

```rust
pub async fn scan_host(&self, ip: IpAddr) -> Result<Device> {
    // Ping first (check if online, get RTT + TTL)
    match icmp::ping_with_ttl(ip).await {
        Ok((rtt, ttl)) => {
            device.rtt_ms = Some(rtt);
            device.status = DeviceStatus::Online;
            device.os_guess = icmp::guess_os_from_ttl(ttl);
        }
        Err(_) => {
            device.status = DeviceStatus::Offline;
            return Ok(device);  // Skip port scan for offline hosts
        }
    }

    // Port scan (all ports concurrently via semaphore)
    device.open_ports = port::scan_ports_with_concurrency(
        ip, ports, self.config.port_scan_concurrency
    ).await?;

    // Reverse DNS
    if let Ok(name) = dns::reverse_lookup(ip).await {
        device.hostname = Some(name);
    }

    Ok(device)
}
```

This avoids wasting port scan connections on hosts that are offline.

## Database Optimization

### SQLite with Indexed Queries

OpenFing uses SQLite via the `rusqlite` crate. The database schema includes indexes on frequently queried columns:

```sql
CREATE INDEX IF NOT EXISTS idx_devices_ip ON devices(ip);
CREATE INDEX IF NOT EXISTS idx_devices_mac ON devices(mac);
CREATE INDEX IF NOT EXISTS idx_devices_last_seen ON devices(last_seen);
CREATE INDEX IF NOT EXISTS idx_ports_device_id ON ports(device_id);
CREATE INDEX IF NOT EXISTS idx_events_timestamp ON events(timestamp);
CREATE INDEX IF NOT EXISTS idx_presence_ip ON presence_events(device_ip);
```

These indexes ensure that lookups by IP, MAC, and timestamp are O(log n) rather than O(n) full table scans.

### Batch Writes with Transactions

When saving scan results, OpenFing wraps all database operations in a single transaction. This is critical for performance because SQLite's default mode commits after each statement, which involves an `fsync` call (~10ms on most disks). A transaction batches all writes into a single commit:

```rust
pub fn save_devices(&self, devices: &[Device]) -> Result<()> {
    let tx = self.conn.unchecked_transaction()?;
    for device in devices {
        self.upsert_device(device)?;  // INSERT + port UPSERTs
    }
    tx.commit()?;  // Single fsync for all devices
    Ok(())
}
```

For 50 devices with an average of 3 ports each, this reduces 200 individual `fsync` calls (50 device inserts + 150 port inserts) to a single `fsync`, improving write throughput by roughly 200x.

### Upsert Pattern

Device records use `INSERT ... ON CONFLICT(ip) DO UPDATE SET ...` to handle both new and existing devices in a single statement. This avoids the need to check for existence before inserting:

```sql
INSERT INTO devices (ip, mac, hostname, vendor, device_type, os_guess, status,
                     first_seen, last_seen, rtt_ms, is_gateway, is_local)
VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
ON CONFLICT(ip) DO UPDATE SET
    mac = COALESCE(excluded.mac, mac),
    hostname = COALESCE(excluded.hostname, hostname),
    vendor = COALESCE(excluded.vendor, vendor),
    device_type = CASE WHEN excluded.device_type != 'unknown'
                       THEN excluded.device_type ELSE device_type END,
    os_guess = COALESCE(excluded.os_guess, os_guess),
    status = excluded.status,
    last_seen = excluded.last_seen,
    rtt_ms = COALESCE(excluded.rtt_ms, rtt_ms),
    is_gateway = excluded.is_gateway
```

The `COALESCE` ensures that new data only overwrites existing data when it is actually present. The `CASE` for `device_type` prevents an `Unknown` classification from overwriting a previously-known type.

## Memory Management

### Device List Cloning to Release Mutexes

The `NetworkMonitor` stores the previous device list in memory. When `update()` is called, it compares the current scan results against the stored list. To avoid holding a lock during the comparison (which could be slow for large device lists), the monitor takes ownership of the device list:

```rust
pub fn update(&mut self, current_devices: Vec<Device>) -> Vec<MonitorEvent> {
    let mut events = Vec::new();

    // Check for devices that went offline
    for old in &self.devices {
        if !current_devices.iter().any(|d| d.ip == old.ip) {
            events.push(MonitorEvent::DeviceOffline { ip: old.ip, ... });
        }
    }

    // Check for new devices
    for new in &current_devices {
        if !self.devices.iter().any(|d| d.ip == new.ip) {
            events.push(MonitorEvent::NewDevice { ip: new.ip, ... });
            self.new_devices.push(new.clone());
            // Cap to prevent unbounded growth
            if self.new_devices.len() > 100 {
                self.new_devices.drain(..50);
            }
        }
    }

    // Replace stored devices (old list is dropped)
    self.devices = current_devices;

    events
}
```

The `new_devices` list is capped at 100 entries. When it exceeds this threshold, the oldest 50 entries are drained. This prevents unbounded memory growth during long-running monitoring sessions.

### Arc Sharing for ArpBlocker State

The `ArpBlocker` shares its block state between the main struct and the background thread via `Arc<Mutex<BlockState>>`. The mutex is held only for the duration of a read or write operation, then immediately released:

```rust
// Short lock duration: insert, then drop
pub fn block(&self, ip: IpAddr, mac: MacAddr) {
    let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
    s.blocked.insert(ip);
    s.target_macs.insert(ip, mac);
    // Lock released here when `s` goes out of scope
}
```

The background thread takes a snapshot of the blocked set under the lock, then releases the lock before performing network I/O:

```rust
// Snapshot under lock, send packets without lock
let (targets, unblocked) = {
    let s = state.lock().unwrap_or_else(|e| e.into_inner());
    let targets: Vec<(IpAddr, MacAddr)> = s.blocked.iter()
        .filter_map(|ip| s.target_macs.get(ip).map(|mac| (*ip, *mac)))
        .collect();
    let unblocked = prev_blocked.difference(&s.blocked).copied().collect();
    (targets, unblocked)
    // Lock released here
};

// Send packets without holding the lock
for (victim_ip, victim_mac) in &targets {
    send_arp_reply(&mut *tx, our_mac, *victim_ip, gateway_mac, gateway_ip);
}
```

## Background Monitor

### Configurable Interval

The background monitor runs on a configurable interval, performing a full network scan each cycle. The scan results are passed to the `NetworkMonitor` to detect state changes (new devices, devices going offline, latency spikes, internet outages).

### Capped Event Generation

The `NetworkMonitor` caps the `new_devices` list at 100 entries to prevent unbounded memory growth:

```rust
self.new_devices.push(new.clone());
if self.new_devices.len() > 100 {
    self.new_devices.drain(..50);
}
```

This is a sliding window approach -- the 50 oldest entries are removed when the cap is exceeded, keeping the most recent new devices in memory.

### Internet Outage Detection

The monitor detects internet outages by checking if **all** devices went offline simultaneously. This is a fast-path check that avoids per-device comparison when the entire network is down:

```rust
if !self.devices.is_empty()
    && current_devices.iter().all(|d| d.status == DeviceStatus::Offline)
{
    if self.internet_was_up {
        events.push(MonitorEvent::InternetDown { timestamp: now });
        self.internet_was_up = false;
    }
}
```

## Network Timeout Handling

Every network operation in OpenFing has an explicit timeout to prevent indefinite blocking:

| Operation | Default Timeout | Configurable? |
|-----------|----------------|---------------|
| TCP port connect | 1000ms | Yes (`scan_timeout_ms`) |
| Banner read | 2000ms | No |
| ICMP ping | 1500ms | Yes (via `ScanConfig`) |
| ARP response collection | 2000ms | No |
| mDNS discovery | 5000ms per service type | No |
| DNS reverse lookup | System default | No |
| Traceroute per-hop probe | 2000ms | No |

All timeouts use `tokio::time::timeout` for async operations:

```rust
match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
    Ok(Ok(mut stream)) => { /* Connection succeeded */ }
    Ok(Err(_)) => Ok(None),  // Connection refused
    Err(_) => Ok(None),      // Timeout
}
```

Timeouts are critical for scanning reliability. Without them, a single unresponsive host could block the entire scan indefinitely.

## UDP Port Scanning

OpenFing includes UDP port scanning alongside TCP. UDP scanning is inherently slower because there is no connection handshake -- the scanner must send a probe and wait for an ICMP Port Unreachable response (or lack thereof).

### Strategy

```rust
pub async fn probe_udp_port(ip: IpAddr, port: u16) -> Option<Port> {
    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0").await?;
    socket.connect(addr).await?;
    socket.send(&probe).await?;

    let result = tokio::time::timeout(
        Duration::from_millis(2000), socket.recv(&mut buf)
    ).await;

    match result {
        Ok(Ok(n)) => {
            // Got a UDP response -- port is open
            Some(Port { state: PortState::Open, ... })
        }
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::ConnectionRefused => {
            // ICMP Port Unreachable -- port is closed
            Some(Port { state: PortState::Closed, ... })
        }
        _ => {
            // Timeout -- no response, port is open|filtered
            Some(Port { state: PortState::OpenFiltered, ... })
        }
    }
}
```

UDP scanning uses a concurrency limit of 100 (hardcoded) and protocol-specific probe payloads for DNS, NTP, SNMP, SSDP, and mDNS.

## Profiling and Benchmarking Tips

### Measuring Scan Duration

The database stores scan history with duration:

```sql
CREATE TABLE IF NOT EXISTS scan_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp INTEGER NOT NULL,
    device_count INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL
);
```

Use this to track scan performance over time and detect regressions.

### Key Metrics to Monitor

| Metric | What It Tells You |
|--------|------------------|
| Total scan duration | End-to-end performance |
| ARP scan duration | Layer 2 discovery speed |
| ICMP sweep duration | Layer 3 discovery speed |
| Port scan duration per host | Per-device detail speed |
| Number of open ports found | Scan coverage |
| Number of Unknown devices | Fingerprinting effectiveness |

### Common Bottlenecks

**Slow ARP scan on large subnets**: ARP scanning sends one packet per host and waits for replies. On a /16 subnet (65534 hosts), this generates significant broadcast traffic. Solution: limit scanning to the local /24 or use CIDR notation to scan only relevant subnets.

**Slow port scan on firewalled hosts**: Hosts with strict firewalls silently drop connection attempts rather than refusing them. Each dropped connection waits for the full timeout (1000ms). With 24 common ports, this adds 24 seconds per firewalled host. Solution: reduce `scan_timeout_ms` at the cost of missing slow-responding hosts.

**DNS reverse lookup latency**: Reverse DNS lookups go to the configured DNS server, which may be slow or have rate limits. On networks with many devices, this can add 10-30 seconds to the scan. Solution: DNS lookups are done sequentially per device; parallelizing them would improve performance but risks overwhelming the DNS server.

**mDNS discovery timeout**: The mDNS scanner browses 12 service types with a 5-second timeout each, for a worst case of 60 seconds. In practice, most service types resolve or time out within 1-2 seconds. The total mDNS phase typically completes in 5-15 seconds.

### Reducing Scan Time

| Technique | Trade-off |
|-----------|-----------|
| Reduce `scan_timeout_ms` to 500ms | Faster scans, but may miss slow hosts |
| Disable extended port scanning | 24 ports instead of 72, less device detail |
| Reduce ICMP concurrency to 50 | Lower network load, slower sweep |
| Skip mDNS discovery | Faster scan, fewer hostnames |
| Skip reverse DNS | Faster scan, fewer hostnames |

## Performance Comparison

| Configuration | /24 Subnet (254 hosts) | /16 Subnet (65534 hosts) |
|--------------|----------------------|------------------------|
| ARP only | ~2 seconds | Not recommended (broadcast storm) |
| ARP + ICMP | ~5 seconds | Not recommended |
| ARP + ICMP + 24 ports | ~8 seconds | Not recommended |
| ARP + ICMP + 72 ports | ~15 seconds | Not recommended |
| ARP + ICMP + ports + DNS | ~15-25 seconds | Not recommended |
| Full scan (all signals) | ~20-30 seconds | Not recommended |

These are approximate values on a typical home network with a gigabit LAN. Actual performance depends on the number of online devices, firewall behavior, and DNS server responsiveness.

### Why /16 Scanning Is Not Recommended

ARP scanning on a /16 subnet generates 65534 broadcast ARP requests. This floods the local network with broadcast traffic, potentially disrupting other devices. The ICMP ping sweep would also require 65534 concurrent tasks (capped by semaphore to 100), taking over 15 minutes just for the sweep phase. OpenFing caps subnet scanning at 65536 hosts and recommends /24 scanning for typical use.

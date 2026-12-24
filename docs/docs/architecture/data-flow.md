---
sidebar_position: 3
title: Data Flow
description: How data moves through OpenFing — from scan triggers to SQLite persistence and UI updates.
---

import Mermaid from '@site/src/components/Mermaid';


# Data Flow

This document traces data through every major operation in OpenFing, from user interaction to final persistence.

## Scan Flow

A network scan is the core operation. It can be triggered three ways: clicking "Scan" in the desktop UI, calling the HTTP RPC endpoint, or the background monitor's periodic timer. All three paths converge on the same `Scanner::full_scan()` method in `openfing-core`.

### Full Scan Sequence

<Mermaid chart={`sequenceDiagram
    participant UI as Desktop UI<br/>(React)
    participant TC as Tauri Command<br/>(scan_network)
    participant SC as Scanner<br/>(openfing-core)
    participant ARP as arp::scan_subnet
    participant ICMP as icmp::ping_sweep
    participant DNS as dns::reverse_lookup
    participant MDNS as mdns::discover_services
    participant FP as fingerprint::fingerprint_all
    participant SS as ScannerState

    UI->>TC: invoke('scan_network', {interface})
    TC->>SS: lock last_results, clear
    TC->>TC: build ScanConfig from settings
    TC->>SC: Scanner::with_config(iface, config)

    Note over SC: Phase 1 — ARP Discovery
    SC->>ARP: scan_subnet(interface)
    ARP-->>SC: Vec<Device> (IP + MAC pairs)

    Note over SC: Phase 2 — ICMP Sweep
    SC->>ICMP: ping_sweep_with_timeout(interface, timeout)
    ICMP-->>SC: Vec<(IpAddr, rtt_ms, ttl)>

    SC->>SC: Merge ICMP into devices (add RTT, OS guess)
    Note over SC: Devices without MAC from ARP<br/>get added as new entries

    Note over SC: Phase 3 — Reverse DNS
    loop for each device without hostname
        SC->>DNS: reverse_lookup(ip)
        DNS-->>SC: hostname
    end

    Note over SC: Phase 4 — mDNS Enrichment
    SC->>MDNS: discover_services()
    MDNS-->>SC: Vec<MdnsService>
    SC->>SC: Match mDNS hostnames to devices by IP

    SC-->>TC: Ok(Vec<Device>)

    Note over TC: Phase 5 — Fingerprinting
    TC->>FP: fingerprint_all(&mut devices)
    FP->>FP: OUI vendor lookup (MAC prefix)
    FP->>FP: Port-based classification
    FP->>FP: Banner-based classification
    FP-->>TC: devices enriched with vendor, device_type

    TC->>TC: security::analyze_all(&devices)
    TC->>SS: lock last_results, store devices
    TC->>SS: lock db, save_devices(&devices)
    TC-->>UI: Ok(devices)
    UI->>UI: setState(devices) — re-render`} />

### Scan Phases in Detail

**Phase 1 — ARP Scan** (`scanner::arp::scan_subnet`):
- Constructs raw ARP request packets using `pnet`.
- Broadcasts to all hosts in the subnet (e.g., `192.168.1.0/24`).
- Collects replies to build a list of (IP, MAC) pairs.
- This is the fastest discovery method and catches devices that ignore ICMP.

**Phase 2 — ICMP Ping Sweep** (`scanner::icmp::ping_sweep_with_timeout`):
- Sends ICMP echo requests to every IP in the subnet using `surge-ping`.
- Concurrent: uses `tokio::spawn` with a semaphore for bounded concurrency.
- Returns RTT (round-trip time) and TTL for each responding host.
- TTL is used to guess the OS (Linux typically uses TTL=64, Windows TTL=128).
- Results are merged: devices found by ARP get RTT added; devices found only by ICMP get new entries without MAC.

**Phase 3 — Reverse DNS** (`scanner::dns::reverse_lookup`):
- Performs PTR record lookups via `trust-dns-resolver`.
- Only runs for devices without a hostname (from ARP or mDNS).
- Async, non-blocking.

**Phase 4 — mDNS Discovery** (`scanner::mdns::discover_services`):
- Listens for mDNS announcements on the local network using `mdns-sd`.
- Discovers services like `_http._tcp`, `_ssh._tcp`, `_smb._tcp`.
- Matches discovered hostnames to devices by IP address.

**Phase 5 — Fingerprinting** (`fingerprint::fingerprint_all`):
- Runs after all scan phases complete.
- Three-layer classification:
  1. **OUI vendor** — looks up the MAC prefix in the 40k+ entry IEEE OUI database (`data/oui.txt`, with curated overrides). Unambiguous vendors (Cisco -> Router, Hikvision -> Camera) are classified immediately.
  2. **Open ports** — maps port combinations to device types (e.g., port 80+443 -> Server, port 9100 -> Printer).
  3. **Service banners** — parses banner strings from open ports for additional clues.

## Background Monitor Flow

The background monitor is a long-running tokio task that runs alongside the Tauri event loop. It performs periodic scans, detects network events, persists data, and enforces security policies.

<Mermaid chart={`sequenceDiagram
    participant BM as Background Monitor<br/>(tokio::spawn loop)
    participant SC as Scanner::full_scan
    participant FP as fingerprint::fingerprint_all
    participant NM as NetworkMonitor::update
    participant DB as Database (SQLite)
    participant BLK as ArpBlocker
    participant SS as ScannerState
    participant UI as Desktop UI<br/>(polls get_monitor_events)

    loop every N seconds (configurable, default 60)
        BM->>BM: sleep(interval_secs)
        BM->>BM: Read settings (scan interval, auto_block, etc.)
        BM->>BM: platform::get_interfaces() → select first non-loopback

        BM->>SC: Scanner::with_config(iface, config).full_scan()
        SC-->>BM: Vec<Device>

        BM->>FP: fingerprint_all(&mut devices)
        FP-->>BM: devices enriched

        BM->>NM: monitor.update(devices)
        Note over NM: Compare with previous snapshot:<br/>- New devices → NewDevice event<br/>- Missing devices → DeviceOffline event<br/>- Reappeared devices → DeviceOnline event<br/>- All offline → InternetDown event
        NM-->>BM: Vec<MonitorEvent>

        BM->>SS: lock last_results, replace with fresh devices
        BM->>SS: lock monitor_events, append new events (cap at 1000)

        BM->>DB: save_devices(&devices)
        BM->>DB: record_event() for each event
        BM->>DB: record_presence() for online/offline events

        alt auto_block_unknown == true
            loop for each NewDevice event
                BM->>DB: is device already blocked?
                BM->>DB: block_device(ip, mac, "auto-block")
                BM->>BLK: blocker.block(ip, mac)
                Note over BLK: Sends continuous ARP replies<br/>to poison the gateway's ARP table
            end
        end

        Note over BM: Enforce parental control schedules
        BM->>DB: get_active_schedule_rules(hour, day_name)
        loop for each active rule
            BM->>DB: block_device(ip, reason="schedule")
            BM->>BLK: blocker.block(ip, mac)
        end
        loop for each schedule-blocked device whose rule expired
            BM->>DB: unblock_device(ip)
            BM->>BLK: blocker.unblock(ip)
        end
    end`} />

### Monitor Event Types

| Event | Trigger | Description |
|-------|---------|-------------|
| `DeviceOnline` | Device reappears after being offline | IP was missing in previous scan but present now |
| `DeviceOffline` | Device disappears from scan | IP was present in previous scan but missing now |
| `NewDevice` | Never-before-seen IP | IP not in any previous scan result |
| `LatencySpike` | RTT exceeds threshold | Device responds but with unusually high latency |
| `InternetDown` | All devices offline simultaneously | Indicates network or ISP outage |
| `InternetUp` | At least one device online after InternetDown | Connection restored |

## Speed Test Flow

The speed test measures download, upload, and latency using Cloudflare's CDN infrastructure.

<Mermaid chart={`sequenceDiagram
    participant UI as UI
    participant CMD as Tauri Command / RPC
    participant ST as network::speed::run_speed_test
    participant CF as Cloudflare CDN<br/>(speed.cloudflare.com)

    UI->>CMD: invoke('speed_test')
    CMD->>ST: run_speed_test()

    Note over ST: Phase 1 — Latency
    ST->>CF: GET /cdn-cgi/trace (small payload)
    CF-->>ST: response (with server location)
    ST->>ST: Measure RTT over 10 pings

    Note over ST: Phase 2 — Download
    ST->>CF: GET /__down?bytes=25000000 (25 MB)
    CF-->>ST: streaming response
    ST->>ST: Measure throughput (Mbps)

    Note over ST: Phase 3 — Upload
    ST->>CF: POST /__up (10 MB payload)
    CF-->>ST: response
    ST->>ST: Measure throughput (Mbps)

    ST-->>CMD: SpeedTestResult {download_mbps, upload_mbps, ping_ms, jitter_ms, server}

    CMD->>CMD: db.record_speed_test(result)
    CMD-->>UI: result`} />

The `SpeedTestResult` is persisted to the `speed_tests` table, enabling historical trend analysis on the SpeedTest page.

## RPC Flow

External tools can read scan state and trigger scans over HTTP when the optional REST API is enabled in Settings. It binds to `127.0.0.1` on `api_port` (default `9821`) and supports an optional `X-API-Key`.

<Mermaid chart={`sequenceDiagram
    participant Client as External Client<br/>(curl, script, automation)
    participant Axum as Optional REST API<br/>(127.0.0.1:9821)
    participant Handler as RPC Handler
    participant Core as openfing-core
    participant DB as SQLite Database

    Client->>Axum: POST /api/scan_network<br/>{"interface": {...}}
    Axum->>Axum: CORS check (localhost origins only)
    Axum->>Handler: scan_network(Json(body))

    Handler->>Handler: Deserialize interface from JSON
    Handler->>Handler: scan_network_inner(iface, &state)
    Handler->>Core: Scanner::full_scan()
    Core-->>Handler: Vec<Device>

    Handler->>Handler: fingerprint_all(&mut devices)
    Handler->>DB: save_devices(&devices)
    Handler-->>Axum: ok_json(devices)
    Axum-->>Client: 200 {"ok": true, "data": [...]}`} />

### RPC Error Handling

All RPC responses follow a consistent envelope:

```json
// Success
{"ok": true, "data": { ... }}

// Error
{"error": "description of what went wrong"}
```

Status codes:
- `200` — success
- `400` — bad request (missing/invalid parameters)
- `500` — internal error (scan failure, DB error, lock poisoned)

### RPC Security

- CORS is restricted to `localhost` and `127.0.0.1` origins only.
- No authentication is required since the server only binds to loopback.
- The server is started with graceful shutdown: dropping the `RpcHandle` sends a `Notify` signal that cleanly terminates the Axum listener.

## Data Persistence Flow

All data is persisted to a single SQLite database file (`~/.config/openfing/openfing.db` by default, configurable via settings).

<Mermaid chart={`graph LR
    subgraph "Data Sources"
        Scan["Scan Results<br/>Vec&lt;Device&gt;"]
        Monitor["Monitor Events<br/>Vec&lt;MonitorEvent&gt;"]
        SpeedTest["Speed Test Result<br/>SpeedTestResult"]
        ISP["ISP Benchmark<br/>IspBenchmarkResult"]
    end

    subgraph "Database Tables"
        DevicesTable["devices<br/>(IP, MAC, hostname, vendor,<br/>device_type, os_guess, status)"]
        PortsTable["ports<br/>(device_ip, port_number,<br/>protocol, service, banner)"]
        ScanHistory["scan_history<br/>(timestamp, device_count,<br/>interface_name)"]
        EventsTable["events<br/>(timestamp, event_type,<br/>ip, detail)"]
        SpeedTestsTable["speed_tests<br/>(timestamp, download_mbps,<br/>upload_mbps, ping_ms, jitter_ms)"]
        PresenceTable["presence_events<br/>(timestamp, ip, mac,<br/>hostname, status)"]
        BlockedTable["blocked_devices<br/>(ip, mac, reason,<br/>blocked_at)"]
        ScheduleTable["schedule_rules<br/>(device_ip, block_start_hour,<br/>block_end_hour, days_of_week)"]
        ISPTable["isp_records<br/>(timestamp, download, upload,<br/>ping, public_ip, isp_name)"]
    end

    Scan -->|save_devices| DevicesTable
    Scan -->|save_devices| PortsTable
    Scan -->|record_scan| ScanHistory
    Monitor -->|record_event| EventsTable
    Monitor -->|record_presence| PresenceTable
    SpeedTest -->|record_speed_test| SpeedTestsTable
    ISP -->|record_isp_benchmark| ISPTable`} />

### Database Schema

The `Database::open()` method creates all tables if they do not exist (SQLite `CREATE TABLE IF NOT EXISTS`). Key tables:

**devices** — One row per discovered device, updated on every scan.
```sql
CREATE TABLE devices (
    ip TEXT PRIMARY KEY,
    mac TEXT,
    hostname TEXT,
    vendor TEXT,
    device_type TEXT,
    os_guess TEXT,
    status TEXT,
    first_seen INTEGER,
    last_seen INTEGER,
    rtt_ms REAL,
    is_gateway BOOLEAN,
    is_local BOOLEAN
);
```

**events** — Append-only log of all network events detected by the monitor.
```sql
CREATE TABLE events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp INTEGER NOT NULL,
    event_type TEXT NOT NULL,
    ip TEXT,
    detail TEXT
);
```

**blocked_devices** — Devices blocked by the ARP blocker (manual, auto-block, or schedule).
```sql
CREATE TABLE blocked_devices (
    ip TEXT PRIMARY KEY,
    mac TEXT,
    reason TEXT,
    blocked_at INTEGER
);
```

### Lock Strategy

The `ScannerState` uses `std::sync::Arc<std::sync::Mutex<T>>` for each field. Locks are held for the minimum necessary duration:

1. **DB lock** — Acquired, operation performed, lock released immediately. The code explicitly drops the guard after each DB operation (documented as "R6: release DB lock as soon as done").
2. **last_results lock** — Acquired to read or replace the device list, released immediately.
3. **monitor_events lock** — Acquired to append events, capped at 1000 entries (oldest drained), released.

This prevents deadlocks and ensures that the background monitor does not block Tauri command handlers for extended periods.

---
title: Network Module
sidebar_position: 4
---

import Mermaid from '@site/src/components/Mermaid';


# Network Module

The `network` module provides 12 sub-modules for network analysis, monitoring, and control.

## Module Overview

<Mermaid chart={`graph TB
    subgraph "network module"
        SPEED[speed<br/>Download/Upload]
        LATENCY[latency<br/>RTT Measurement]
        MONITOR[monitor<br/>Event Detection]
        BLOCKER[blocker<br/>ARP Blocking]
        DNS[dns_bench<br/>DNS Benchmark]
        TRACE[traceroute<br/>Hop-by-Hop]
        WOL[wol<br/>Wake-on-LAN]
        ISP[isp_bench<br/>ISP Rating]
        BW[bandwidth<br/>Interface Stats]
        HEALTH[health<br/>0-100 Score]
        NOTIFY[notify<br/>Email + Webhook]
        INSIGHTS[insights<br/>Rule Engine]
    end

    style MONITOR fill:#0f3460,stroke:#00d2ff,color:#fff
    style BLOCKER fill:#0f3460,stroke:#ff6b6b,color:#fff
    style HEALTH fill:#0f3460,stroke:#7877c6,color:#fff`} />

## Speed Test (`speed.rs`)

Measures download and upload speed using Cloudflare's CDN.

- **Download**: Streams bytes from `https://speed.cloudflare.com/__down` and measures throughput
- **Upload**: POSTs data to `https://speed.cloudflare.com/__up` and measures throughput
- Returns `SpeedResult { download_bps, upload_bps, latency_ms }`

## Network Monitor (`monitor.rs`)

The `NetworkMonitor` runs periodic background scans and detects events.

**Event types:**
| Event | Trigger |
|-------|---------|
| `DeviceOnline(ip)` | Device seen for first time or after being offline |
| `DeviceOffline(ip)` | Device not seen in this scan cycle |
| `NewDeviceFound(ip)` | Never seen before in the database |
| `InternetDown` | All devices appear offline simultaneously |
| `InternetUp` | Internet restored after outage |

Each event carries a `timestamp` for the timeline feature.

:::info
The monitor caps `new_devices` at 100 per cycle to prevent flooding during initial setup.
:::

## ARP Blocker (`blocker.rs`)

Disrupts network connectivity for a target device by sending forged ARP replies.

**How it works:**
1. Resolve gateway MAC from `/proc/net/arp` or ARP request
2. Send forged ARP replies every 2 seconds:
   - To gateway: "Victim's IP is at attacker's MAC"
   - To victim: "Gateway's IP is at attacker's MAC"
3. Both devices update their ARP caches with the wrong MAC
4. Traffic between them is effectively blocked

**Unblocking:**
- Send restoration ARP replies with the correct MAC mappings
- Background thread stops sending spoofed replies

**Thread safety:**
```rust
struct BlockState {
    blocked: HashSet<IpAddr>,
    target_macs: HashMap<IpAddr, MacAddr>,
}
// Single mutex protects all state — no TOCTOU race
struct ArpBlocker {
    state: Arc<Mutex<BlockState>>,
    handle: JoinHandle<()>,
}
```

## DNS Benchmark (`dns_bench.rs`)

Tests 7 public DNS servers for latency and reliability:

| DNS Server | IP |
|-----------|-----|
| Google | 8.8.8.8 |
| Cloudflare | 1.1.1.1 |
| OpenDNS | 208.67.222.222 |
| Quad9 | 9.9.9.9 |
| AdGuard | 94.140.14.14 |
| NextDNS | 45.90.28.0 |
| Level3 | 4.2.2.1 |

For each server: sends DNS queries and measures response time, validates transaction IDs.

## Traceroute (`traceroute.rs`)

ICMP traceroute implementation using raw sockets:

```rust
// Send ICMP echo with incrementing TTL
for ttl in 1..=max_hops {
    setsockopt(socket, IP_TTL, ttl)?;
    send_icmp_echo(socket, target)?;
    let (reply, addr) = recv_icmp_reply(socket, timeout)?;
    // Reply is either ICMP Time-Exceeded (intermediate) or Echo-Reply (destination)
    hops.push(TracerouteHop { ttl, addr, rtt });
}
```

## Network Health (`health.rs`)

Computes a 0-100 health score based on 5 factors:

| Factor | Weight | Measurement |
|--------|--------|-------------|
| Gateway reachability | 20% | Can ping gateway? |
| Internet latency | 25% | Average RTT to Google/Cloudflare/OpenDNS |
| Jitter | 20% | Latency variance |
| Packet loss | 20% | % of pings that fail |
| DNS latency | 15% | DNS resolution time + leak detection |

**Score mapping:** 90-100 = Excellent, 70-89 = Good, 50-69 = Fair, < 50 = Poor

## ISP Benchmark (`isp_bench.rs`)

Combines speed test with ISP detection and baseline comparison:

1. Detect ISP via `https://ipinfo.io/json`
2. Run speed test
3. Compare against baseline data for 30+ known ISPs (Comcast, AT&T, Verizon, BT, etc.)
4. Grade each metric: Excellent / Good / Average / Below Average / Poor

## Insights Engine (`insights.rs`)

Rule-based analysis engine that generates actionable recommendations across 4 categories:

| Category | Example Rules |
|----------|--------------|
| **Security** | Risky open ports, unknown devices, gateway exposure |
| **Performance** | High latency devices, network overload |
| **Reliability** | Device count fluctuation, presence flapping |
| **Optimization** | Speed degradation, jitter increase |

## Notifications (`notify.rs`)

Two notification channels:

- **SMTP email** via `lettre` crate with `AsyncTransport`
- **HTTP webhook** — POSTs JSON to configured URL

## Bandwidth Monitor (`bandwidth.rs`)

Reads `/proc/net/dev` for per-interface byte/packet counters. Computes delta between samples to calculate bandwidth rates.

:::note
Bandwidth monitoring currently only works on Linux (reads `/proc/net/dev`). macOS and Windows support is planned.
:::

---
title: Scanner Module
sidebar_position: 2
---

import Mermaid from '@site/src/components/Mermaid';


# Scanner Module

The `scanner` module orchestrates device discovery through multiple scanning techniques: ARP, ICMP, mDNS, and port scanning.

## Scan Flow

<Mermaid chart={`flowchart TB
    START[scan_network] --> ENUM[Enumerate Network Interfaces]
    ENUM --> ARP[ARP Scan<br/>Raw Ethernet frames]
    ARP --> ICMP[ICMP Ping Sweep<br/>TTL-based OS guessing]
    ICMP --> DNS[Reverse DNS<br/>Hostname resolution]
    DNS --> MDNS[mDNS Discovery<br/>24 service types]
    MDNS --> DHCP[DHCP + SSDP/UPnP enrichment]
    DHCP --> PORTS[Port Scan + HTTP/TLS/SNMP/NetBIOS probes]
    PORTS --> GW[Mark Gateway Device]
    GW --> FINGER[Fingerprint Each Device<br/>OUI + TLS/UPnP + Ports + Banners]
    FINGER --> RETURN[Return Vec<Device>]

    style ARP fill:#0f3460,stroke:#00d2ff,color:#fff
    style ICMP fill:#0f3460,stroke:#7877c6,color:#fff
    style MDNS fill:#0f3460,stroke:#ff6b6b,color:#fff`} />

## ARP Scanning (`arp.rs`)

ARP scanning is the fastest and most reliable way to discover devices on a local subnet. It works by sending ARP request packets to every IP in the subnet and collecting replies.

```rust
// Build ARP request frame
let mut frame = [0u8; 42]; // 14 Ethernet + 28 ARP
// Ethernet header
frame[0..6].copy_from_slice(&[0xff; 6]); // broadcast
frame[6..12].copy_from_slice(&local_mac);
frame[12..14].copy_from_slice(&[0x08, 0x06]); // ARP
// ARP payload
frame[14..16].copy_from_slice(&[0x00, 0x01]); // hardware type: Ethernet
frame[16..18].copy_from_slice(&[0x08, 0x00]); // protocol type: IPv4
frame[18] = 6;  // hardware size
frame[19] = 4;  // protocol size
frame[20..22].copy_from_slice(&[0x00, 0x01]); // opcode: request
// ... sender/target MAC and IP
```

**Key implementation details:**
- Uses `pnet` crate for raw Ethernet frame construction
- Sends to broadcast MAC `ff:ff:ff:ff:ff:ff`
- Timeout of 2 seconds for replies
- Extracts MAC address from ARP reply for each responding IP

## ICMP Ping Sweep (`icmp.rs`)

ICMP ping discovers devices that don't respond to ARP (e.g., across subnets) and extracts TTL values for OS fingerprinting.

```rust
// TTL-based OS detection
fn guess_os_from_ttl(ttl: u8) -> Option<String> {
    match ttl {
        128 => Some("Windows".into()),
        64 => Some("Linux/macOS".into()),
        255 => Some("Network Device".into()),
        _ => None,
    }
}
```

**Features:**
- Uses `surge-ping` crate for ICMP echo requests
- Extracts TTL from reply packets
- Concurrent pinging with configurable parallelism
- Falls back gracefully when raw sockets unavailable

## Port Scanning (`port.rs`)

TCP and UDP port scanning identifies running services on discovered devices.

**Common port list (24 by default; 72 when extended ports are enabled):**

| Port | Service | Device Type Hint |
|------|---------|-----------------|
| 22 | SSH | Server/IoT |
| 80 | HTTP | Router/Web |
| 443 | HTTPS | Web Server |
| 554 | RTSP | Camera |
| 1883 | MQTT | IoT |
| 3389 | RDP | Windows |
| 5353 | mDNS | Apple/IoT |
| 8080 | HTTP Alt | Router |
| 9100 | Printer | Printer |
| 37777 | DVR | Camera |

**Concurrency control:**
```rust
let semaphore = Arc::new(Semaphore::new(max_concurrent));
for port in ports {
    let permit = semaphore.clone().acquire_owned().await?;
    tokio::spawn(async move {
        // TCP connect scan
        let result = TcpStream::connect_timeout(&addr, timeout).await;
        drop(permit);
    });
}
```

## mDNS Discovery (`mdns.rs`)

mDNS discovers services advertised on the local network via multicast DNS.

**Browsed service types (24):**

| Service Type | Device Category |
|-------------|----------------|
| `_airplay._tcp`, `_raop._tcp` | Apple TV / HomePod / AirPlay |
| `_googlecast._tcp` | Chromecast / Google Cast |
| `_printer._tcp`, `_ipp._tcp`, `_ipps._tcp`, `_scanner._tcp` | Network printers/scanners |
| `_http._tcp`, `_https._tcp` | Web servers / devices |
| `_ssh._tcp`, `_smb._tcp`, `_afpovertcp._tcp`, `_daap._tcp` | Servers / file sharing |
| `_homekit._tcp`, `_hap._tcp`, `_matter._tcp` | HomeKit / Matter smart home |
| `_esphomelib._tcp` | ESPHome IoT |
| `_workstation._tcp`, `_device-info._tcp` | Workstations / Apple device info |
| `_companion-link._tcp`, `_touch-able._tcp`, `_appletv-v2._tcp` | Apple ecosystem |
| `_spotify-connect._tcp` | Spotify Connect speakers |
| `_androidtvremote._tcp` | Android TV |

mDNS results enrich hostname, `device_model`, vendor (from TXT `manufacturer/vendor/brand/usb_MFG/ty/...` and service-type hints) and MAC (from `deviceid`/`mac` TXT keys). Printer TXT records (`ty`, `usb_MFG`, `usb_MDL`, `product`) are also parsed.

## Camera Detection (`camera_detect.rs`)

Hidden camera detection uses multiple signals:

1. **OUI check**: 27 known camera manufacturer MAC prefixes (Hikvision, Dahua, Axis, Reolink, etc.)
2. **Port check**: RTSP (554, 8554), ONVIF (37777, 8000, 8080), proprietary DVR ports
3. **Banner keywords**: "RTSP", "ONVIF", "camera", "DVR", "NVR" in service banners
4. **Vendor name**: Camera-related keywords in vendor name

<Mermaid chart={`flowchart LR
    DEV[Device] --> OUI{OUI Match?}
    OUI -->|Yes| RISK[High Risk]
    OUI -->|No| PORT{Camera Ports?}
    PORT -->|Yes| BANNER{Banner Match?}
    PORT -->|No| SAFE[Low Risk]
    BANNER -->|Yes| RISK
    BANNER -->|No| MEDIUM[Medium Risk]

    style RISK fill:#ff6b6b,stroke:#fff,color:#fff
    style MEDIUM fill:#ffd93d,stroke:#333,color:#333
    style SAFE fill:#6bff6b,stroke:#333,color:#333`} />

---
title: Fingerprint Module
sidebar_position: 3
---

import Mermaid from '@site/src/components/Mermaid';


# Fingerprint Module

The `fingerprint` module identifies device types by combining multiple signals: MAC vendor lookup, port analysis, and banner grabbing.

## Fingerprinting Pipeline

<Mermaid chart={`flowchart TB
    DEV[Device IP + MAC] --> OUI[OUI Lookup<br/>MAC prefix → Vendor]
    DEV --> PORTS[Port Scan<br/>Open ports → Services]
    PORTS --> BANNER[Banner Grabbing<br/>Read service responses]
    OUI --> COMBINE[Combine Signals]
    PORTS --> COMBINE
    BANNER --> COMBINE
    COMBINE --> TYPE[DeviceType<br/>Router, Camera, Printer, etc.]

    style OUI fill:#0f3460,stroke:#00d2ff,color:#fff
    style COMBINE fill:#16213e,stroke:#7877c6,color:#fff`} />

## OUI Database (`oui.rs`)

The OUI (Organizationally Unique Identifier) database maps MAC address prefixes to manufacturer names. OpenFing ships with the **full IEEE OUI database (~40,000 prefixes)** in `crates/openfing-core/data/oui.txt`, plus a small curated override map for common vendors. The table is parsed lazily on first lookup.

**Format:**
```rust
static OUI_DB: &[(&str, &str)] = &[
    ("00:50:56", "VMware"),
    ("00:0C:29", "VMware"),
    ("B8:27:EB", "Raspberry Pi"),
    ("DC:A6:32", "Raspberry Pi"),
    ("F0:18:98", "Apple"),
    ("3C:22:FB", "Apple"),
    ("00:1A:79", "Hikvision"),
    ("E0:50:8B", "Dahua"),
    // ... curated overrides, plus full DB from data/oui.txt
];
```

**Lookup algorithm:**
1. Normalize MAC to uppercase with colons
2. Check curated `OUI_DB` first, then the lazily-loaded full OUI file (`FULL_OUI_DB`)
3. Match first 3 octets (`XX:XX:XX`) and return the vendor name, or `None`

## Port Classification (`ports.rs`)

Maps common open ports to likely device types:

| Port | Service | Implied Type |
|------|---------|-------------|
| 22 | SSH | Server / IoT |
| 80, 443, 8080 | HTTP(S) | Router / Web Server |
| 554, 8554 | RTSP | Camera |
| 9100 | Raw Printer | Printer |
| 515 | LPD | Printer |
| 3389 | RDP | Windows Desktop |
| 5353 | mDNS | Apple / IoT |
| 1883, 8883 | MQTT | IoT Device |
| 37777 | DVR | Camera / DVR |
| 5000 | UPnP | Smart Device |
| 62078 | Apple lockdownd | Apple mobile device (also sets vendor Apple) |

**Classification logic:**
```rust
pub fn classify_by_ports(ports: &[Port]) -> DeviceType {
    for port in ports {
        match port.number {
            554 | 8554 | 37777 => return DeviceType::Camera,
            9100 | 515 => return DeviceType::Printer,
            3389 => return DeviceType::Desktop,
            1883 | 8883 => return DeviceType::IoT,
            _ => {}
        }
    }
    DeviceType::Unknown
}
```

## Banner Grabbing (`banner.rs`)

Banner grabbing connects to open TCP ports and reads the first bytes of the service response.

**Common banners:**
- Port 22: `SSH-2.0-OpenSSH_8.9`
- Port 80: `HTTP/1.1 200 OK` (with Server header)
- Port 554: `RTSP/1.0 200 OK`
- Port 9100: Printer job header strings

**Implementation:**
```rust
async fn grab_banner(addr: SocketAddr, timeout: Duration) -> Option<String> {
    let stream = TcpStream::connect_timeout(&addr, timeout).await.ok()?;
    let mut buf = [0u8; 1024];
    let n = tokio::time::timeout(timeout, stream.read(&mut buf)).await.ok()??;
    let banner = std::str::from_utf8(&buf[..n]).ok()?;
    Some(banner.trim().to_string())
}
```

:::tip
Banner grabbing is best-effort. Many services don't send banners until prompted (e.g., HTTP requires a request), and some close connections immediately. OpenFing uses the banner as a supplementary signal, not the primary one.
:::

## Decision Tree

The final `DeviceType` is determined by combining all signals:

<Mermaid chart={`flowchart TB
    START[Device] --> CHECK_OUI{OUI Known Camera Vendor?}
    CHECK_OUI -->|Yes| CAMERA[Camera]
    CHECK_OUI -->|No| CHECK_PORT{Camera Ports Open?<br/>554, 8554, 37777}
    CHECK_PORT -->|Yes| CHECK_BANNER{Banner has<br/>camera keywords?}
    CHECK_PORT -->|No| CHECK_PRINTER{Printer Port?<br/>9100, 515}
    CHECK_BANNER -->|Yes| CAMERA
    CHECK_BANNER -->|No| MEDIUM_CAM[Probable Camera]
    CHECK_PRINTER -->|Yes| PRINTER[Printer]
    CHECK_PRINTER -->|No| CHECK_SERVER{Server Ports?<br/>22, 3389}
    CHECK_SERVER -->|Yes| SERVER[Server/Desktop]
    CHECK_SERVER -->|No| CHECK_ROUTER{Router Ports?<br/>80, 8080 + Gateway}
    CHECK_ROUTER -->|Yes| ROUTER[Router]
    CHECK_ROUTER -->|No| CHECK_IOT{IoT Ports?<br/>1883, 5353}
    CHECK_IOT -->|Yes| IOT[IoT Device]
    CHECK_IOT -->|No| UNKNOWN[Unknown]

    style CAMERA fill:#ff6b6b,stroke:#fff,color:#fff
    style PRINTER fill:#ffd93d,stroke:#333,color:#333
    style ROUTER fill:#6bff6b,stroke:#333,color:#333`} />

---
sidebar_position: 3
title: Device Fingerprinting
description: How OpenFing identifies device types using multiple signal sources
---

import Mermaid from '@site/src/components/Mermaid';


# Device Fingerprinting

OpenFing identifies what kind of device is on your network by combining multiple signals: MAC address vendor lookup, open port analysis, banner grabbing, TTL-based OS guessing, mDNS service discovery, and dedicated camera detection. This document explains each signal source, how they are combined, and the confidence model that governs classification decisions.

## The Fingerprinting Pipeline

When a device is discovered, OpenFing runs it through a cascading fingerprinting pipeline. The first signal that produces a non-Unknown result wins:

<Mermaid chart={`flowchart TD
    A[Device Discovered] --> B{MAC Address<br/>Available?}
    B -->|Yes| C[OUI Vendor Lookup]
    C --> D{Vendor maps to<br/>unambiguous type?}
    D -->|Yes| E[Classified by Vendor]
    D -->|No| F{Open Ports<br/>Available?}
    B -->|No| F
    F --> G[Port Classification]
    G --> H{Ports match a<br/>device pattern?}
    H -->|Yes| I[Classified by Ports]
    H -->|No| J{Banners<br/>Available?}
    J -->|Yes| K[Banner Classification]
    K --> L{Banner matches a<br/>known pattern?}
    L -->|Yes| M[Classified by Banner]
    L -->|No| N[DeviceType::Unknown]
    J -->|No| N

    style E fill:#4CAF50,color:#fff
    style I fill:#4CAF50,color:#fff
    style M fill:#4CAF50,color:#fff
    style N fill:#f44336,color:#fff`} />

The pipeline is implemented in `crates/openfing-core/src/fingerprint/mod.rs`:

```rust
pub fn identify_device(device: &mut Device) {
    // 1. Try MAC vendor (highest priority)
    if let Some(mac) = &device.mac {
        if let Some(oui) = mac.oui() {
            if let Some(vendor) = oui::lookup_vendor(oui) {
                let dt = classify_by_vendor(&vendor);
                if dt != DeviceType::Unknown {
                    device.device_type = dt;
                    device.vendor = Some(vendor);
                    return;  // Early return -- vendor determined type
                }
                device.vendor = Some(vendor);  // Vendor stored but type unknown
            }
        }
    }

    // 2. Try open ports
    let port_dt = ports::classify_by_ports(&device.open_ports);
    if port_dt != DeviceType::Unknown {
        device.device_type = port_dt;
        return;
    }

    // 3. Try banners (lowest priority)
    for port in &device.open_ports {
        if let Some(banner) = &port.banner {
            if let Some(dt) = banner::classify_by_banner(banner) {
                device.device_type = dt;
                return;
            }
        }
    }
}
```

## DeviceType Enum

OpenFing classifies devices into 13 categories:

```rust
pub enum DeviceType {
    Router,
    Desktop,
    Laptop,
    Smartphone,
    Tablet,
    SmartTV,
    Printer,
    IoT,
    Camera,
    GameConsole,
    Server,
    NetworkDevice,
    Unknown,
}
```

## Signal 1: OUI MAC Vendor Lookup

The first 3 octets of a MAC address (the OUI -- Organizationally Unique Identifier) identify the hardware manufacturer. OpenFing maintains a curated OUI map in `crates/openfing-core/src/fingerprint/oui.rs` plus the full IEEE OUI database (~40,000 prefixes) in `crates/openfing-core/data/oui.txt`, parsed lazily on first lookup.

### How It Works

`lookup_vendor` checks the curated `OUI_DB` first, then falls back to the full `FULL_OUI_DB` parsed lazily from `data/oui.txt`:

```rust
pub fn lookup_vendor(oui: &str) -> Option<String> {
    // curated overrides first, then full IEEE OUI database
    OUI_DB.get(oui).or_else(|| FULL_OUI_DB.get(oui)).map(|s| s.to_string())
}
```

The `MacAddress::oui()` method extracts the first 3 octets from a MAC string:

```rust
// MAC "AA:BB:CC:DD:EE:FF" -> OUI "AA:BB:CC"
pub fn oui(&self) -> Option<String> {
    if self.0.len() >= 8 {
        Some(self.0[..8].to_uppercase())
    } else {
        None
    }
}
```

### Unambiguous vs Ambiguous Vendors

Not all vendors map to a single device type. Apple makes phones, laptops, tablets, routers, and TVs. Samsung makes phones, TVs, and appliances. OpenFing only classifies by vendor when the vendor's product line is unambiguous:

| Vendor | DeviceType | Reasoning |
|--------|-----------|-----------|
| Cisco, Netgear, TP-Link, D-Link, Ubiquiti, MikroTik, Arista, Juniper | Router | Primarily network equipment |
| Canon, Epson, Brother, Xerox, Ricoh | Printer | Primarily printers |
| Hikvision, Dahua, Axis | Camera | Primarily surveillance cameras |
| OnePlus, Oppo, Vivo, Realme, Nothing | Smartphone | Primarily smartphones |
| Roku, Hisense, TCL, Vizio | SmartTV | Primarily TVs |
| Apple, Samsung, Sony, LG, Amazon, Google, Intel, Microsoft, ZTE | **Unknown** | Multi-category vendors |

When a vendor is ambiguous, the pipeline continues to port and banner analysis to determine the actual device type.

### Example Entries

```
"00:1A:2B" -> "Cisco"
"3C:22:FB" -> "Apple"
"A4:77:33" -> "Google"
"D8:3A:DD" -> "Raspberry Pi"
"00:12:16" -> "Hikvision"
"B0:C5:54" -> "Reolink"
```

## Signal 2: Port Classification

OpenFing scans 24 common ports (or 72 extended ports) on each device. The set of open ports reveals strong hints about the device type. The classification logic in `crates/openfing-core/src/fingerprint/ports.rs` uses a priority-ordered set of rules:

### Port-to-Device Mapping

| Ports | DeviceType | Rationale |
|-------|-----------|-----------|
| 161 (SNMP), 179 (BGP), 8291 (MikroTik Winbox) | Router | Management protocols for network equipment |
| 631 (IPP), 9100 (JetDirect) | Printer | Printing protocols |
| 8008/8009/8443 **AND** 3689/7000 | SmartTV | Chromecast ports + AirPlay/DACP ports |
| 3074 | GameConsole | Xbox Live |
| 9293, 3478, 3479 | GameConsole | PlayStation Network |
| 3+ of {22, 3306, 5432, 6379, 27017, 8080, 443, 80} | Server | Multiple server-class ports |
| 3389 (RDP), 5900 (VNC) | Desktop | Remote desktop protocols |
| 135, 445, 139 | Desktop | Windows SMB/RPC |
| 22 alone (no DB ports) | Laptop | SSH but not a server |
| 554, 8554 (RTSP) | Camera | Streaming protocols |

### SmartTV Detection Logic

Smart TV detection requires **both** casting ports and media ports:

```rust
// Smart TV indicators (Chromecast + AirPlay)
if port_nums.contains(&8008) || port_nums.contains(&8009) || port_nums.contains(&8443) {
    if port_nums.contains(&3689) || port_nums.contains(&7000) {
        return DeviceType::SmartTV;
    }
}
```

A device with only Chromecast ports (8008/8009) might be a Chromecast dongle (IoT), not a smart TV. A device with both Chromecast and AirPlay/DACP ports is more likely a full smart TV.

### Server Detection Threshold

Server classification requires 3 or more server-indicator ports. This prevents a single common port (like 80 or 443) from triggering a false server classification on a device that happens to run a web interface:

```rust
let server_ports = [22, 3306, 5432, 6379, 27017, 8080, 443, 80];
let server_count = server_ports.iter().filter(|p| port_nums.contains(p)).count();
if server_count >= 3 {
    return DeviceType::Server;
}
```

### Port Scanner Implementation

The port scanner connects to each TCP port with a 1000ms timeout. If the connection succeeds, it attempts to grab a banner before moving on:

```rust
async fn scan_tcp_port(ip: IpAddr, port: u16) -> Result<Option<Port>> {
    let addr = SocketAddr::new(ip, port);
    let timeout = Duration::from_millis(1000);

    match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
        Ok(Ok(mut stream)) => {
            let banner = grab_banner(&mut stream).await;
            Ok(Some(Port {
                number: port,
                protocol: Protocol::TCP,
                state: PortState::Open,
                service: guess_service(port),
                banner,
            }))
        }
        Ok(Err(_)) => Ok(None),  // Connection refused
        Err(_) => Ok(None),      // Timeout
    }
}
```

## Signal 3: Banner Grabbing

When a TCP connection succeeds, OpenFing reads up to 1024 bytes from the socket with a 2000ms timeout. Many services send a banner on connection (SSH version string, HTTP server header, printer status, etc.).

### Banner Reading

```rust
async fn grab_banner(stream: &mut TcpStream) -> Option<String> {
    let timeout = Duration::from_millis(2000);
    let mut buf = [0u8; 1024];

    match tokio::time::timeout(timeout, stream.read(&mut buf)).await {
        Ok(Ok(n)) if n > 0 => {
            let banner: String = String::from_utf8_lossy(&buf[..n])
                .chars()
                .filter(|c| c.is_ascii_graphic() || c.is_ascii_whitespace())
                .take(512)
                .collect();
            if !banner.is_empty() { return Some(banner); }
            None
        }
        _ => None,
    }
}
```

The banner is filtered to printable ASCII and truncated to 512 characters to prevent storage issues.

### Banner Classification

The banner classifier in `crates/openfing-core/src/fingerprint/banner.rs` matches keywords in the lowercased banner text. The ordering is significant -- more specific checks come before general ones to avoid false matches:

```rust
pub fn classify_by_banner(banner: &str) -> Option<DeviceType> {
    let b = banner.to_lowercase();

    // Network equipment -- check BEFORE "ios" to avoid misclassifying Cisco IOS
    if b.contains("cisco") || b.contains("mikrotik") || b.contains("routeros") {
        return Some(DeviceType::Router);
    }

    if b.contains("microsoft windows") || b.contains("windows nt") {
        return Some(DeviceType::Desktop);
    }

    if b.contains("ubuntu") || b.contains("debian") || b.contains("centos") || b.contains("fedora") {
        return Some(DeviceType::Server);
    }

    // ... more checks ...

    // Generic "linux" or "apple" -- don't assume device type
    if b.contains("linux") || b.contains("apple") {
        return None;  // Let other heuristics decide
    }

    None
}
```

### Banner Classification Table

| Banner Keyword | DeviceType | Example Banner |
|---------------|-----------|----------------|
| `cisco`, `mikrotik`, `routeros` | Router | `SSH-2.0-RouterOS 7.5` |
| `microsoft windows`, `windows nt` | Desktop | `Server: Microsoft-IIS/10.0` |
| `ubuntu`, `debian`, `centos`, `fedora` | Server | `SSH-2.0-OpenSSH_8.9p1 Ubuntu-3` |
| `macos`, `darwin` | Laptop | `Server: Darwin/22.1.0` |
| `android` | Smartphone | `Server: Android/13` |
| `iphone`, `ipad` | Smartphone | User-Agent strings |
| `apache`, `nginx`, `iis`, `sshd`, `openssh` | Server | `Server: nginx/1.18.0` |
| `samsung`, `smart tv`, `tizen` | SmartTV | `Server: Samsung HTTP Server` |
| `roku` | SmartTV | `Server: Roku/12.5.0` |
| `sonos` | IoT | `Server: Sonos/15.1` |
| `hikvision`, `dahua`, `ip camera` | Camera | `WWW-Authenticate: Hikvision` |
| `printer`, `hp laserjet`, `canon` | Printer | `Server: HP HTTP` |
| `playstation`, `xbox`, `nintendo` | GameConsole | Various |
| `amazon echo`, `alexa` | IoT | Various |
| `chromecast`, `google home` | IoT | Various |

### Ordering Rationale

The Cisco/MikroTik check comes before all OS checks because "Cisco IOS" contains the substring "ios" which would match an Apple iOS check. Similarly, "apple" alone returns `None` because it could refer to an Apple router, phone, laptop, or TV -- the pipeline lets port analysis disambiguate.

## Signal 4: TTL-Based OS Detection

The ICMP ping reply contains a TTL (Time To Live) field that reveals the remote OS's default TTL setting. This is not a device type signal but an OS family signal stored in `device.os_guess`.

| TTL Range | OS Guess | Default TTL |
|-----------|----------|-------------|
| 120 - 128 | Windows | 128 |
| 56 - 64 | Linux/macOS | 64 |
| 248 - 255 | Network Device | 255 |
| 240 - 247 | Unix/Solaris | 250 |

```rust
pub fn guess_os_from_ttl(ttl: u8) -> Option<String> {
    match ttl {
        120..=128 => Some("Windows".to_string()),
        56..=64   => Some("Linux/macOS".to_string()),
        248..=255 => Some("Network Device".to_string()),
        240..=247 => Some("Unix/Solaris".to_string()),
        _ => None,
    }
}
```

TTL-based OS guessing is a supplementary signal. It does not directly set `DeviceType` but provides context for the user (e.g., "This device is probably running Windows").

## Signal 5: mDNS Service Discovery

OpenFing browses **24** mDNS service types to discover devices that advertise services on the local network (`crates/openfing-core/src/scanner/mdns.rs`).

### Browsed Service Types

```
_http._tcp.local.              _https._tcp.local.
_ssh._tcp.local.               _smb._tcp.local.
_workstation._tcp.local.       _device-info._tcp.local.
_printer._tcp.local.           _ipp._tcp.local.
_ipps._tcp.local.              _scanner._tcp.local.
_afpovertcp._tcp.local.        _daap._tcp.local.
_airplay._tcp.local.           _raop._tcp.local.
_homekit._tcp.local.           _hap._tcp.local.
_companion-link._tcp.local.    _touch-able._tcp.local.
_appletv-v2._tcp.local.        _googlecast._tcp.local.
_spotify-connect._tcp.local.   _androidtvremote._tcp.local.
_esphomelib._tcp.local.        _matter._tcp.local.
```

### What mDNS Enriches

- **Hostname**: service hostname when reverse DNS is unavailable.
- **Device model**: Google Cast `md`/`fn`, AirPlay `model`/`am` (resolved to friendly Apple model names), HomeKit `md`, generic `model/device/product/ty/usb_MDL`.
- **Vendor**: TXT keys `manufacturer`, `manufacturer_name`, `vendor`, `brand`, `make`, `mfg`, `usb_MFG` (with inference fallback to raw manufacturer), model/name TXT keys, plus service-type hints (AirPlay/RAOP/HomeKit/HAP/Companion-Link/Touch-able/AppleTV → Apple, ESPHome → Espressif, Google Cast → Google).
- **MAC**: AirPlay/HomeKit `deviceid` or `mac` TXT fields when exposed (helps on Android where ARP cache is blocked).

## Signal 7: HTTPS Certificate Inspection

`scanner/tls_probe.rs` connects to HTTPS ports (443/8443) and parses the leaf certificate's Subject/Issuer `CN`, `O`, and `OU` with a small DER/X.509 parser. The certificate text feeds vendor inference (e.g. `O=ZTE Corporation, CN=ZXHN E1630` → ZTE + model), and a non-generic Subject CN can fill `device_model`. This is especially valuable on Android where client MACs are unavailable.

## Signal 8: Android AP BSSID and Port Hints

- On Android, the connected WiFi AP's BSSID is read through `WifiManager` (see [Android JNI Bridge](../mobile/ffi-bridge.md)); its OUI fills the gateway vendor when unknown.
- Port `62078` (Apple lockdownd) implies an Apple mobile device and sets `vendor = Apple` when vendor is unset.
- Port `515` (LPD) joins `631`/`9100` as a printer signal.

## Signal 6: Camera Detection

Camera detection is a standalone subsystem in `crates/openfing-core/src/scanner/camera_detect.rs` that combines five independent signals. Unlike the general fingerprinting pipeline, camera detection accumulates all matching signals rather than stopping at the first match.

### The Five Signals

**Signal 1 -- Camera Vendor OUI Prefixes**

27 MAC prefixes known to belong to camera manufacturers:

```
00:12:16, 00:1E:C0, 28:57:BE, 44:19:B6, E0:50:8B  -- Hikvision
24:86:13, 3C:EF:8C, 40:F4:EC                         -- Dahua
B0:C5:54, 8C:1E:80, D8:EB:46                         -- Reolink
A4:BA:DB, F0:F0:A4                                    -- Amcrest
00:40:8C, AC:CC:8E, B8:A4:4F                          -- Axis
70:B3:D5, 4C:11:BF                                    -- Uniview
00:62:6E, 00:9A:CD                                    -- Foscam
2C:DC:78, D0:76:50                                    -- Wyze
24:4B:FE, 5C:A6:E6                                    -- TP-Link Tapo
30:DE:4B, 54:C9:DF                                    -- Ezviz
```

**Signal 2 -- Camera-Specific Ports**

```rust
const CAMERA_PORTS: &[(u16, &str)] = &[
    (554,    "RTSP"),
    (8554,   "RTSP (alt)"),
    (8080,   "HTTP (possible ONVIF)"),
    (80,     "HTTP (possible ONVIF)"),
    (37777,  "Dahua proprietary"),
    (34567,  "Dahua video"),
    (8999,   "Hikvision SDK"),
    (8000,   "Hikvision ISAPI"),
];
```

**Signal 3 -- Banner Keywords**

```
camera, cam, rtsp, onvif, hikvision, dahua, reolink, amcrest,
axis, uniview, foscam, wyze, ipc, nvr, dvr, surveillance,
webcam, ipcam
```

**Signal 4 -- Vendor Name Keywords**

The device's vendor string (from OUI lookup) is checked against: `hikvision`, `dahua`, `reolink`, `amcrest`, `axis`, `uniview`, `foscam`, `wyze`, `camera`, `surveillance`.

**Signal 5 -- Prior Classification**

If the general fingerprinting pipeline already classified the device as `DeviceType::Camera`.

### How Signals Combine

Unlike the main pipeline's early-return model, camera detection runs all five checks and collects matching reasons:

```rust
pub fn detect_cameras(devices: &[Device]) -> Vec<CameraFinding> {
    for device in devices {
        let mut reasons = Vec::new();

        // Check 1: Known camera vendor OUI
        if let Some(ref mac) = device.mac {
            if let Some(oui) = mac.oui() {
                for vendor_prefix in CAMERA_VENDORS {
                    if oui.to_uppercase() == vendor_prefix.to_uppercase() {
                        reasons.push(format!("Known camera vendor OUI: {}", oui));
                        break;
                    }
                }
            }
        }

        // Check 2: Camera-related ports open
        for port in &device.open_ports {
            if port.state == PortState::Open {
                for &(cam_port, desc) in CAMERA_PORTS {
                    if port.number == cam_port {
                        reasons.push(format!("Camera port {} open ({})", cam_port, desc));
                    }
                }
            }
        }

        // Check 3: Banner keywords
        // Check 4: Vendor name keywords
        // Check 5: Already classified as Camera

        reasons.sort();
        reasons.dedup();

        if !reasons.is_empty() {
            findings.push(CameraFinding { ip, mac, vendor, hostname, reasons });
        }
    }
    findings
}
```

A device is flagged as a potential camera if it matches **any** of the five signals. The accumulated reasons provide transparency -- the user can see exactly why a device was flagged.

## Decision Tree

The complete fingerprinting decision tree, combining all signals:

<Mermaid chart={`flowchart TD
    A[Device Discovered] --> B[OUI Vendor Lookup]
    B --> B1{Vendor in<br/>unambiguous list?}
    B1 -->|Yes| B2[Set DeviceType from vendor]
    B1 -->|No| C[Port Classification]

    C --> C1{Router ports?}
    C1 -->|161, 179, 8291| C2[Router]
    C1 -->|No| C3{Printer ports?}
    C3 -->|631, 9100| C4[Printer]
    C3 -->|No| C5{Smart TV ports?}
    C5 -->|8008/8009 + 3689/7000| C6[SmartTV]
    C5 -->|No| C7{Game console ports?}
    C7 -->|3074, 3478, 9293| C8[GameConsole]
    C7 -->|No| C9{3+ server ports?}
    C9 -->|Yes| C10[Server]
    C9 -->|No| C11{Desktop ports?}
    C11 -->|3389, 5900, 135, 445| C12[Desktop]
    C11 -->|No| C13{Camera ports?}
    C13 -->|554, 8554| C14[Camera]
    C13 -->|No| D[Banner Classification]

    D --> D1{Banner keyword<br/>match?}
    D1 -->|Yes| D2[Set DeviceType from banner]
    D1 -->|No| E[TTL OS Guess]
    E --> E1[Set os_guess only]

    F[Camera Detection] --> F1{Any of 5 signals?}
    F1 -->|Yes| F2[Report CameraFinding]
    F1 -->|No| F3[No camera detected]

    style B2 fill:#4CAF50,color:#fff
    style C2 fill:#4CAF50,color:#fff
    style C4 fill:#4CAF50,color:#fff
    style C6 fill:#4CAF50,color:#fff
    style C8 fill:#4CAF50,color:#fff
    style C10 fill:#4CAF50,color:#fff
    style C12 fill:#4CAF50,color:#fff
    style C14 fill:#4CAF50,color:#fff
    style D2 fill:#4CAF50,color:#fff`} />

## Confidence and Fallback

OpenFing does not use an explicit confidence scoring system. Instead, confidence is implicit in the cascading priority:

1. **OUI vendor** (highest implicit confidence) -- Only triggers for vendors whose entire product line is one device type. If Cisco's OUI is seen, it is almost certainly a router.

2. **Port classification** (medium confidence) -- Port patterns are strong indicators but not definitive. Port 554 (RTSP) strongly suggests a camera, but a media server might also listen on that port.

3. **Banner classification** (lower confidence) -- Banners can be spoofed or generic. "Linux" alone is too broad to classify.

4. **Unknown** (fallback) -- When no signal produces a classification, the device remains `DeviceType::Unknown`.

### Reducing Unknowns

The insights engine monitors the ratio of Unknown devices. If more than 30% of devices are unidentified, it suggests enabling extended port scanning:

```rust
if unknown_ratio > 0.3 && devices.len() > 3 {
    insights.push(Insight {
        code: "many_unidentified",
        title: "Many devices are unidentified".to_string(),
        recommendation: "Enable 'Extended Port Scan' in Settings for better device fingerprinting.".to_string(),
    });
}
```

Extended scanning adds 48 additional ports (bringing the total to 72) and increases the chance of finding classification-relevant open ports.

## When Fingerprinting Runs

Fingerprinting is called at two points:

1. **After full network scan**: `fingerprint::fingerprint_all(&mut devices)` processes all discovered devices
2. **After single-host scan**: `fingerprint::identify_device(&mut device)` processes one device

The shared Tauri backend invokes fingerprinting immediately after scans on both desktop and Android: `fingerprint_all` after a network scan and `identify_device`/`enrich_vendors` after a single-host scan.

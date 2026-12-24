<img src="docs/static/img/logo.svg" alt="OpenFing logo" width="44" height="44" align="top" />

# OpenFing

> Open-source, cross-platform network scanner and security tool — an alternative to Fing.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Build](https://github.com/openfing/openfing/actions/workflows/ci.yml/badge.svg)](https://github.com/openfing/openfing/actions)

## Features

- **Device Discovery** — Raw ARP scan + rootless UDP/TCP probing + ICMP ping sweep
- **Port Scanning** — TCP/UDP port scanning with service and banner detection
- **Device Fingerprinting** — 40k+ IEEE OUI vendor database, mDNS/UPnP/SSDP/NetBIOS/SNMP/HTTP probing, HTTPS certificate Subject/Issuer extraction, and vendor/model heuristics
- **Vendor Logos** — Real brand marks for common vendors (Apple, Samsung, Xiaomi, TP-Link, ZTE, Epson, Ugreen, Dahua, Hikvision, Reolink, Foxconn, etc.)
- **mDNS Discovery** — Browses 24 service types (AirPlay, Chromecast, printers/IPP, HomeKit, ESPHome, Matter, etc.)
- **Speed Test** — Download/upload speed, latency, jitter, plus ISP benchmarking
- **Security & Privacy Scan** — Risky services, router vulnerabilities, hidden-camera detection and WiFi privacy checks
- **Network Monitoring** — Presence tracking, timeline events, outage history, bandwidth samples, alerts and automation rules
- **Network Diagnostics** — DNS benchmark, traceroute, network health check (including path MTU), WiFi channel analysis
- **Parental Controls & ARP Blocking** — Time schedules, daily limits and per-device blocking
- **Cross-Platform** — Linux, macOS, Windows and Android (Tauri v2)

## Architecture

```
┌─────────────────────────────────────────────────────┐
│                   openfing monorepo                  │
├──────────────────────────┬──────────────────────────┤
│  Desktop / Android UI    │  Shared Core             │
│  Tauri v2 + React + TS   │  Rust Library            │
│  (src/ + src-tauri/)     │  (crates/openfing-core)  │
│                          │                          │
│  Linux / macOS / Windows │  - ARP + ICMP discovery  │
│  Android (Tauri mobile)  │  - Port scan + probes    │
│                          │  - Device fingerprinting │
│                          │  - Network diagnostics   │
│                          │  - Background monitor    │
│                          │  - SQLite storage        │
│                          │  - REST API (localhost)  │
└──────────────────────────┴──────────────────────────┘
```

The core scanning engine is written in **Rust** for performance and safety. The desktop and
Android apps are Tauri v2 shells; every operation is delegated to `openfing-core` through
Tauri commands. External tools can use the optional REST API (disabled by default,
localhost-only, port 9821).

## Project Structure

```
openfing/
├── crates/
│   └── openfing-core/        # Rust core scanning library
│       └── src/
│       ├── data/oui.txt      # Full IEEE OUI vendor database
│       ├── src/scanner/      # ARP, ICMP, ports, TLS probe, mDNS, NetBIOS, SNMP, UPnP/SSDP, DHCP
│       ├── src/fingerprint/  # OUI vendor DB + classification rules
│       ├── src/network/      # speed, DNS, traceroute, health, WiFi, blocker, insights, monitor
│       ├── src/storage/      # SQLite via rusqlite
│       ├── src/monitor.rs    # background monitor + automation/schedules
│       ├── src/state.rs      # shared scan state + merge logic
│       ├── src/settings.rs   # persistent settings
│       └── src/api/          # optional Axum REST API (localhost)
├── src/                      # Shared React + TypeScript UI (desktop + Android)
├── public/vendors/           # Packaged raster vendor logos
├── src-tauri/                # Tauri v2 backend (desktop + Android)
│   ├── src/commands/         # Tauri command modules
│   └── gen/android/          # Android project (MainActivity, WifiHelper, Gradle)
├── docs/                     # Docusaurus documentation
└── scripts/                  # Linux capability setup scripts
```

## Getting Started

### Prerequisites

- **Rust** (1.75+) — [rustup.rs](https://rustup.rs)
- **Node.js** (18+) — [nodejs.org](https://nodejs.org)
- **Tauri CLI** — `cargo install tauri-cli` (or use `npx tauri`)

### Desktop (Tauri)

```bash
# Install dependencies
npm install

# Run in development mode
npx tauri dev

# Build for production
npx tauri build
```

### Android (Tauri mobile)

The Android project lives in `src-tauri/gen/android`. Install the Android SDK/NDK,
Java 17+, and Rust Android targets (`rustup target add aarch64-linux-android`), then:

```bash
# Development
npx tauri android dev

# Release APK (universal)
npx tauri android build --apk

# Output (unsigned by default)
# src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
```

The Android app reuses the same React frontend and Tauri commands. It scans without
root by falling back to UDP/TCP/ICMP probing because Android's SELinux policy blocks
reading the ARP neighbor table. See `docs/docs/mobile/overview.md` for details.

### Core Library Only

```bash
cargo build -p openfing-core
cargo test -p openfing-core
```

## Platform Notes

| Platform | Requirements |
|----------|-------------|
| **macOS** | Network permission; may need `sudo` for ARP scan |
| **Windows** | [Npcap](https://npcap.com) required for packet capture |
| **Linux** | Optional `CAP_NET_RAW`/`CAP_NET_ADMIN` via `setcap` or polkit for raw ARP/ICMP; rootless fallback works without elevation |
| **Android** | Rootless scanning; `ACCESS_FINE_LOCATION` + `NEARBY_WIFI_DEVICES` for WiFi scan/BSSID vendor lookup |

## Tech Stack

| Component | Technology |
|-----------|-----------|
| Core Engine | Rust (`pnet`, `surge-ping`, `mdns-sd`, `reqwest`/rustls, `tokio`) |
| Desktop UI | Tauri v2 + React + TypeScript + Vite |
| Mobile UI | Tauri v2 Android (same React frontend + Kotlin JNI WiFi bridge) |
| Database | SQLite (`rusqlite`) |
| Device DB | IEEE OUI MAC vendor database (40k+ prefixes) + vendor logos (Simple Icons + official brand assets) |

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) first.

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## License

This project is licensed under the MIT License — see [LICENSE](LICENSE) for details.

## Acknowledgments

- [Fing](https://www.fing.com) — the original inspiration
- [Tauri](https://tauri.app) — cross-platform desktop and mobile framework
- [Simple Icons](https://simpleicons.org) — brand icons (CC0)
- [pnet](https://github.com/libpnet/libpnet) — Rust network library

<img src="docs/static/img/logo.svg" alt="OpenFing logo" width="44" height="44" align="top" />

# OpenFing

> Open-source, cross-platform network scanner and security tool — an alternative to Fing.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Build](https://github.com/openfing/openfing/actions/workflows/ci.yml/badge.svg)](https://github.com/openfing/openfing/actions)

## Features

- **Device Discovery** — ARP scan + ICMP ping sweep to find all devices on your network
- **Port Scanning** — TCP/UDP port scanning with service detection
- **Device Fingerprinting** — Identify device types (router, phone, TV, etc.) via MAC vendor, ports, and banners
- **mDNS Discovery** — Discover services via multicast DNS (AirPlay, Chromecast, printers, etc.)
- **Speed Test** — Measure download/upload speed, latency, and jitter
- **Security Scan** — Identify open ports, risky services, and unknown devices
- **Network Monitoring** — Get alerted when new devices join your network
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
│           ├── scanner/      # ARP, ICMP, ports, mDNS, NetBIOS, SNMP, UPnP/SSDP, DHCP
│           ├── fingerprint/  # OUI vendor DB + classification rules
│           ├── network/      # speed, DNS, traceroute, health, WiFi, blocker, monitor
│           ├── storage/      # SQLite via rusqlite
│           ├── monitor.rs    # background monitor + automation/schedules
│           ├── state.rs      # shared scan state + merge logic
│           ├── settings.rs   # persistent settings
│           └── api/          # Axum REST API
├── src/                      # React + TypeScript frontend
├── src-tauri/                # Tauri v2 backend (desktop + Android)
│   └── gen/android/          # generated Android project
├── docs/                     # Docusaurus documentation
├── scripts/                  # Linux capability setup scripts
└── data/                     # optional local data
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

The Android project lives in `src-tauri/gen/android`. Install Android SDK/NDK and the
Tauri Android init tooling (`npx tauri android init` if regenerating), then:

```bash
npx tauri android dev
npx tauri android build
```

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
| **Linux** | `sudo` or `CAP_NET_RAW` capability for raw sockets |
| **iOS** | `NSLocalNetworkUsageDescription` in Info.plist |
| **Android** | `ACCESS_FINE_LOCATION` + `NEARBY_WIFI_DEVICES` permissions |

## Tech Stack

| Component | Technology |
|-----------|-----------|
| Core Engine | Rust (`pnet`, `surge-ping`, `mdns-sd`, `tokio`) |
| Desktop UI | Tauri v2 + React + TypeScript + Vite |
| Mobile UI | Tauri v2 Android (same React frontend) |
| Database | SQLite (`rusqlite`) |
| Device DB | IEEE OUI MAC vendor database |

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
- [Tauri](https://tauri.app) — the desktop framework
- [Flutter](https://flutter.dev) — the mobile framework
- [pnet](https://github.com/libpnet/libpnet) — Rust network library

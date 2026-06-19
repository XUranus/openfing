# 🌐 OpenFing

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
- **Cross-Platform** — macOS, Windows, Linux (Tauri) + iOS, Android (Flutter)

## Architecture

```
┌─────────────────────────────────────────────────────┐
│                   openfing monorepo                  │
├──────────────┬──────────────────┬────────────────────┤
│  Desktop     │  Mobile          │  Shared Core       │
│  Tauri v2    │  Flutter 3       │  Rust Library      │
│  React + TS  │  Dart            │  (FFI bindings)    │
│              │                  │                    │
│  macOS       │  iOS             │  - ARP scan        │
│  Windows     │  Android         │  - ICMP Ping       │
│  Linux       │                  │  - Port scan       │
│              │                  │  - mDNS discovery  │
│              │                  │  - Device fingerp. │
│              │                  │  - Network quality │
│              │                  │  - SQLite storage  │
└──────────────┴──────────────────┴────────────────────┘
```

The core scanning engine is written in **Rust** for performance and safety. It's used directly by the Tauri desktop app and called via FFI from the Flutter mobile app.

## Project Structure

```
openfing/
├── crates/
│   ├── openfing-core/        # Rust core scanning library
│   └── openfing-ffi/         # C-ABI FFI bindings for Flutter
├── apps/
│   ├── desktop/              # Tauri v2 + React desktop app
│   │   ├── src-tauri/        # Rust backend
│   │   └── src/              # React frontend
│   └── mobile/               # Flutter mobile app
│       └── lib/              # Dart code
├── data/                     # OUI database, port mappings
└── scripts/                  # Build scripts
```

## Getting Started

### Prerequisites

- **Rust** (1.75+) — [rustup.rs](https://rustup.rs)
- **Node.js** (18+) — [nodejs.org](https://nodejs.org)
- **Flutter** (3.16+) — [flutter.dev](https://flutter.dev)
- **Tauri CLI** — `cargo install tauri-cli`

### Desktop (Tauri)

```bash
# Install dependencies
cd apps/desktop
npm install

# Run in development mode
cargo tauri dev

# Build for production
cargo tauri build
```

### Mobile (Flutter)

```bash
# Get dependencies
cd apps/mobile
flutter pub get

# Run on connected device
flutter run

# Build APK
flutter build apk

# Build iOS
flutter build ios
```

### Core Library Only

```bash
# Build the Rust core
cargo build -p openfing-core

# Run tests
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
| Mobile UI | Flutter 3 + Material Design 3 |
| FFI Bridge | C-ABI exports (desktop: native, mobile: `flutter_rust_bridge`) |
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

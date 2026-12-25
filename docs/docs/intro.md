---
slug: /
sidebar_position: 1
---

import Mermaid from '@site/src/components/Mermaid';


# OpenFing Documentation

Welcome to **OpenFing** — an open-source, cross-platform network scanner and security tool built as a modern alternative to Fing.

## What is OpenFing?

OpenFing discovers devices on your local network, identifies them through MAC OUI lookup, protocol probes and service fingerprints, then monitors them for security and reliability issues. The same Rust core and React/TypeScript UI power both the desktop app and the Android app.

<Mermaid chart={`graph TB
    subgraph "Your Network"
        GW[Gateway/Router]
        D1[Laptop]
        D2[Phone]
        D3[IoT Device]
        D4[Unknown Device]
    end

    subgraph "OpenFing"
        CORE[Rust Core Engine<br/>openfing-core]
        DESK[Desktop App<br/>Tauri v2 + React]
        MOB[Android App<br/>Tauri v2 + React + Kotlin JNI]
    end

    GW --- CORE
    D1 --- CORE
    D2 --- CORE
    D3 --- CORE
    D4 --- CORE
    CORE --> DESK
    CORE --> MOB

    style CORE fill:#0f3460,stroke:#00d2ff,color:#fff
    style DESK fill:#16213e,stroke:#7877c6,color:#fff
    style MOB fill:#16213e,stroke:#7877c6,color:#fff`} />

## Key Capabilities

| Feature | Description |
|---------|-------------|
| **Device Discovery** | Raw ARP scan when permitted, rootless UDP/TCP/ICMP probing otherwise |
| **Port Scanning** | TCP/UDP port scanning with service and banner identification |
| **Device Fingerprinting** | 40k+ OUI vendor database, TTL OS guess, ports, banners, mDNS/UPnP/SSDP, NetBIOS, SNMP, HTTP and HTTPS certificate Subject/Issuer analysis |
| **mDNS Discovery** | Browses 24 service types (AirPlay, RAOP, Chromecast, printers/IPP, HomeKit, ESPHome, Matter, etc.) |
| **Vendor Recognition** | OUI lookup, mDNS/UPnP text hints, TLS certificates, Apple lockdownd port and connected AP BSSID OUI (Android) |
| **Security & Privacy** | Risky services, router vulnerability checks, hidden camera detection, WiFi privacy findings |
| **Network Monitoring** | Presence tracking, timeline events, outage history, bandwidth samples, notifications and automation |
| **Diagnostics** | Speed test, ISP benchmark, DNS benchmark, traceroute, network health check, WiFi channel analysis |
| **Blocking & Parental Controls** | ARP-based blocking, schedules and daily usage limits |
| **Localization** | English, 简体中文, 繁體中文, 日本語, 한국어 |

## Architecture at a Glance

<Mermaid chart={`graph LR
    subgraph "UI (Desktop & Android)"
        FE[React 18 + TypeScript<br/>21 Pages] --> IPC[Tauri IPC invoke()]
    end

    subgraph "Tauri Rust Backend (src-tauri)"
        CMD[54 Tauri Commands]
        API[Optional REST API<br/>127.0.0.1:9821]
        MON[Background Monitor]
        JNI[Android JNI WiFi Bridge]
    end

    subgraph "Core (crates/openfing-core)"
        SC[Scanner] --> FP[Fingerprint]
        SC --> NET[Network Tools]
        SC --> DB[(SQLite)]
        NET --> DB
        FP --> DB
    end

    IPC --> CMD
    CMD --> SC
    CMD --> NET
    API --> SC
    MON --> SC
    JNI --> CMD

    style FE fill:#16213e,stroke:#00d2ff,color:#fff
    style SC fill:#0f3460,stroke:#7877c6,color:#fff
    style DB fill:#1a1a2e,stroke:#ff6b6b,color:#fff`} />

## Quick Links

- **[Installation](./getting-started/installation)** — Build from source for desktop and Android
- **[Quick Start](./getting-started/quick-start)** — Run your first network scan
- **[Architecture Overview](./architecture/overview)** — Understand the system design
- **[Core Library](./core/overview)** — Deep dive into the Rust scanning engine
- **[Android App](./mobile/overview)** — Android-specific UI, permissions and JNI bridge
- **[Headless Agent](./agent/overview)** — 24/7 daemon, Docker/systemd deployment and local dashboard
- **[Hub and Remote Control](./agent/hub)** — Self-hosted enrollment, multi-site sync and remote commands
- **[API Reference](./api/tauri-commands)** — Tauri commands and optional REST API

## Tech Stack

| Layer | Technology | Purpose |
|-------|-----------|---------|
| Core Engine | Rust + Tokio | Async scanning, raw sockets, SQLite |
| Desktop UI | Tauri v2 + React 18 + TypeScript + Vite | Native desktop app with shared web UI |
| Mobile UI | Tauri v2 Android + same React frontend + Kotlin | Android app with native WiFi bridge |
| Android Bridge | JNI (`WifiHelper.kt`) | WiFi scan and BSSID lookup through `WifiManager` |
| Storage | SQLite (`rusqlite`) | Device history, events, settings, usage and bandwidth samples |
| Networking | `pnet`, `surge-ping`, `mdns-sd`, `reqwest` (rustls) | ARP, ICMP, mDNS, HTTP/HTTPS probing |
| Localization | Built-in typed i18n (5 locales) | UI and insight copy localization |

## License

OpenFing is released under the [MIT License](https://github.com/openfing/openfing/blob/main/LICENSE).

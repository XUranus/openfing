---
slug: /
sidebar_position: 1
---

import Mermaid from '@site/src/components/Mermaid';


# OpenFing Documentation

Welcome to **OpenFing** — an open-source, cross-platform network scanner and security tool built as a modern alternative to Fing.

## What is OpenFing?

OpenFing discovers every device on your network, identifies them through MAC vendor lookup, port scanning, and banner analysis, then monitors them for security threats — all from a single desktop or mobile app.

<Mermaid chart={`graph TB
    subgraph "Your Network"
        GW[Gateway/Router]
        D1[Laptop]
        D2[Phone]
        D3[IoT Device]
        D4[Unknown Device]
    end

    subgraph "OpenFing"
        CORE[Rust Core Engine]
        DESK[Desktop App<br/>Tauri + React]
        MOB[Mobile App<br/>Flutter]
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
| **Device Discovery** | ARP scan + ICMP ping sweep finds devices on your local subnet |
| **Port Scanning** | TCP/UDP port scanning with service identification |
| **Device Fingerprinting** | MAC vendor (1500+ OUI entries), OS detection via TTL, banner grabbing |
| **mDNS Discovery** | Browses 12 service types (AirPlay, Chromecast, printers, etc.) |
| **Security Scanning** | Hidden camera detection, router vulnerability checks, risk assessment |
| **Network Monitoring** | Real-time presence tracking, new device alerts, event timeline |
| **Speed Test** | Download/upload speed measurement with history |
| **DNS Benchmark** | Tests 7 public DNS servers for latency and reliability |
| **Traceroute** | ICMP traceroute with per-hop latency |
| **ISP Benchmark** | Speed test + ISP detection with baseline comparison |
| **Network Health** | 0-100 score based on gateway, latency, jitter, packet loss, DNS |
| **Device Blocking** | ARP-based blocking to disconnect devices from the network |
| **Parental Controls** | Schedule-based device blocking with day/hour rules |
| **Insights Engine** | Rule-based analysis with security, performance, reliability recommendations |
| **Notifications** | SMTP email + webhook alerts for events |

## Architecture at a Glance

<Mermaid chart={`graph LR
    subgraph "Desktop (Tauri v2)"
        FE[React + TypeScript<br/>16 Pages] --> IPC[Tauri IPC]
        IPC --> CMD[40+ Commands]
        CMD --> RPC[HTTP RPC :9821]
    end

    subgraph "Core (Rust)"
        SC[Scanner] --> FP[Fingerprint]
        SC --> NET[Network Tools]
        NET --> DB[(SQLite)]
        FP --> DB
    end

    subgraph "Mobile (Flutter)"
        FLUT[Dart UI] --> FFI[flutter_rust_bridge]
    end

    CMD --> SC
    FFI --> SC

    style FE fill:#16213e,stroke:#00d2ff,color:#fff
    style SC fill:#0f3460,stroke:#7877c6,color:#fff
    style DB fill:#1a1a2e,stroke:#ff6b6b,color:#fff`} />

## Quick Links

- **[Installation](./getting-started/installation)** — Build from source on Linux, macOS, or Windows
- **[Quick Start](./getting-started/quick-start)** — Run your first network scan
- **[Architecture Overview](./architecture/overview)** — Understand the system design
- **[Core Library](./core/overview)** — Deep dive into the Rust scanning engine
- **[API Reference](./api/rpc-endpoints)** — HTTP RPC and Tauri command reference

## Tech Stack

| Layer | Technology | Purpose |
|-------|-----------|---------|
| Core Engine | Rust + Tokio | Async scanning, raw sockets, SQLite |
| Desktop UI | Tauri v2 + React + TypeScript | Native desktop app with web UI |
| Mobile UI | Flutter 3 + Material Design | Cross-platform mobile app |
| FFI Bridge | C-ABI / flutter_rust_bridge | Connect Flutter to Rust |
| Storage | SQLite (rusqlite) | Device history, events, settings |
| Networking | pnet, surge-ping, mdns-sd | ARP, ICMP, mDNS protocols |

## License

OpenFing is released under the [MIT License](https://github.com/openfing/openfing/blob/main/LICENSE).

---
title: Core Library Overview
sidebar_position: 1
---

import Mermaid from '@site/src/components/Mermaid';


# Core Library Overview

The `openfing-core` crate is the heart of OpenFing — a platform-agnostic Rust library containing all scanning, fingerprinting, network analysis, and storage logic.

## Module Structure

<Mermaid chart={`graph TB
    subgraph "openfing-core"
        MODEL[model<br/>Device, Network, Port]
        SCANNER[scanner<br/>ARP, ICMP, mDNS, TLS, Ports]
        FINGERPRINT[fingerprint<br/>OUI, Vendor Inference, Ports, Banners]
        NETWORK[network<br/>Speed, Monitor, Blocker, DNS, Health, Insights]
        STORAGE[storage<br/>SQLite Database]
        PLATFORM[platform<br/>Linux, macOS, Windows, Android]
    end

    SCANNER --> FINGERPRINT
    SCANNER --> MODEL
    FINGERPRINT --> MODEL
    NETWORK --> MODEL
    NETWORK --> STORAGE
    SCANNER --> PLATFORM
    SCANNER --> STORAGE

    style SCANNER fill:#0f3460,stroke:#00d2ff,color:#fff
    style NETWORK fill:#0f3460,stroke:#7877c6,color:#fff
    style STORAGE fill:#1a1a2e,stroke:#ff6b6b,color:#fff`} />

## Public API

The library re-exports key types from `lib.rs`:

```rust
pub mod model;       // Device, NetworkInterface, Port, etc.
pub mod scanner;     // Scanner (orchestrates discovery)
pub mod fingerprint; // OUI, port classification, banners
pub mod network;     // Speed, monitoring, blocking, DNS, health
pub mod storage;     // SQLite Database
pub mod platform;    // OS-specific networking

// Convenience re-exports
pub use model::*;
pub use scanner::Scanner;
pub use storage::Database;
```

## Key Dependencies

| Crate | Purpose |
|-------|---------|
| `pnet 0.35` | Raw Ethernet/ARP frames |
| `surge-ping 0.8` | ICMP ping with TTL extraction |
| `mdns-sd 0.11` | mDNS service discovery |
| `trust-dns-resolver 0.23` | DNS resolution |
| `rusqlite 0.31` | SQLite database (bundled) |
| `reqwest 0.12` | HTTP client for speed test + ISP detection |
| `lettre 0.11` | SMTP email notifications |
| `tokio` | Async runtime |
| `serde` | Serialization |
| `anyhow` / `thiserror` | Error handling |
| `libc 0.2` | Raw socket syscalls |
| `tracing` | Structured logging |

## Design Principles

1. **Platform-agnostic**: All logic works on Linux, macOS, and Windows. OS-specific code lives in `platform/`.
2. **Async-first**: Uses Tokio for concurrent I/O. Scanning operations run in parallel.
3. **Error-resilient**: Uses `anyhow::Result` throughout. Individual scan failures don't crash the whole scan.
4. **Memory-conscious**: Clones data early to release mutexes, preventing long lock contention.
5. **Well-tested**: Unit tests for fingerprinting, OUI lookup, bandwidth computation, and more.

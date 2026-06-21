---
sidebar_position: 2
title: Monorepo Structure
description: How the Cargo workspace, desktop app, and mobile app are organized in a single repository.
---

import Mermaid from '@site/src/components/Mermaid';


# Monorepo Structure

OpenFing uses a monorepo that unifies three distinct build systems — Cargo (Rust), npm (desktop frontend), and pubspec (Flutter) — under a single Git repository. This enables atomic cross-cutting changes and guarantees that the core library, desktop app, and mobile app always use compatible versions.

## Directory Tree

```
openfing/
├── Cargo.toml                    # Workspace root — defines members + shared deps
├── crates/
│   ├── openfing-core/            # Platform-agnostic scanning library
│   │   ├── Cargo.toml
│   │   └── src/
│   │       ├── lib.rs            # Re-exports: model, scanner, storage
│   │       ├── model/
│   │       │   ├── mod.rs
│   │       │   ├── device.rs     # Device, DeviceType, DeviceStatus, Port
│   │       │   └── network.rs    # NetworkInterface
│   │       ├── scanner/
│   │       │   ├── mod.rs        # Scanner orchestrator + ScanConfig
│   │       │   ├── arp.rs        # ARP subnet scan (pnet raw packets)
│   │       │   ├── icmp.rs       # ICMP ping sweep + TTL-based OS guess
│   │       │   ├── port.rs       # TCP connect port scan (24/72 ports)
│   │       │   ├── mdns.rs       # mDNS service discovery
│   │       │   ├── dns.rs        # Reverse DNS lookup
│   │       │   ├── security.rs   # Open port security analysis
│   │       │   ├── router_vuln.rs # Router vulnerability detection
│   │       │   └── camera_detect.rs # IP camera detection
│   │       ├── fingerprint/
│   │       │   ├── mod.rs        # identify_device + fingerprint_all
│   │       │   ├── oui.rs        # MAC OUI vendor database (~26K entries)
│   │       │   ├── ports.rs      # Port-based device classification
│   │       │   └── banner.rs     # Service banner parsing
│   │       ├── network/
│   │       │   ├── mod.rs        # Re-exports all submodules
│   │       │   ├── monitor.rs    # NetworkMonitor (event detection)
│   │       │   ├── speed.rs      # Cloudflare CDN speed test
│   │       │   ├── latency.rs    # Latency measurement
│   │       │   ├── dns_bench.rs  # DNS resolver benchmark
│   │       │   ├── traceroute.rs # ICMP/UDP traceroute
│   │       │   ├── blocker.rs    # ARP-based device blocking
│   │       │   ├── isp_bench.rs  # ISP benchmark (download/upload/ping)
│   │       │   ├── bandwidth.rs  # Interface bandwidth stats
│   │       │   ├── health.rs     # Network health check (DNS, gateway, internet)
│   │       │   ├── notify.rs     # SMTP email notifications
│   │       │   ├── insights.rs   # AI-style network insights
│   │       │   └── wol.rs        # Wake-on-LAN magic packet
│   │       ├── storage/
│   │       │   ├── mod.rs
│   │       │   └── db.rs         # SQLite database (8 tables)
│   │       └── platform/
│   │           ├── mod.rs        # get_interfaces() + mask_from_prefix()
│   │           ├── linux.rs      # /proc/net/route gateway parsing
│   │           ├── macos.rs      # netstat-based gateway detection
│   │           └── windows.rs    # ipconfig-based gateway detection
│   └── openfing-ffi/             # C-ABI FFI bridge for mobile
│       ├── Cargo.toml            # crate-type = ["cdylib", "staticlib"]
│       └── src/
│           └── lib.rs            # #[no_mangle] extern "C" functions
├── apps/
│   ├── desktop/                  # Tauri v2 desktop application
│   │   ├── package.json          # npm dependencies (React, Vite)
│   │   ├── vite.config.ts
│   │   ├── src/                  # React + TypeScript frontend
│   │   │   ├── main.tsx
│   │   │   ├── App.tsx
│   │   │   ├── types.ts          # TypeScript type definitions
│   │   │   ├── context/
│   │   │   │   └── ScanContext.tsx
│   │   │   ├── pages/            # 19 page components
│   │   │   │   ├── Dashboard.tsx
│   │   │   │   ├── Devices.tsx
│   │   │   │   ├── DeviceDetail.tsx
│   │   │   │   ├── SpeedTest.tsx
│   │   │   │   ├── Security.tsx
│   │   │   │   ├── TraceroutePage.tsx
│   │   │   │   ├── Topology.tsx
│   │   │   │   ├── DnsBenchmark.tsx
│   │   │   │   ├── HealthCheck.tsx
│   │   │   │   ├── History.tsx
│   │   │   │   ├── Insights.tsx
│   │   │   │   ├── IspBenchmark.tsx
│   │   │   │   ├── ParentalControls.tsx
│   │   │   │   ├── Presence.tsx
│   │   │   │   ├── Settings.tsx
│   │   │   │   ├── Timeline.tsx
│   │   │   │   └── ...
│   │   │   └── utils/
│   │   │       └── theme.ts
│   │   └── src-tauri/            # Tauri Rust backend
│   │       ├── Cargo.toml        # Depends on openfing-core
│   │       ├── build.rs
│   │       ├── tauri.conf.json
│   │       └── src/
│   │           ├── main.rs       # App setup, tray icon, background monitor
│   │           └── commands/
│   │               ├── mod.rs
│   │               ├── scanner.rs  # 25+ Tauri commands
│   │               ├── network.rs  # speed test, traceroute, DNS, etc.
│   │               ├── settings.rs # AppSettings read/write
│   │               └── rpc.rs      # Axum HTTP RPC server
│   └── mobile/                   # Flutter mobile application
│       ├── pubspec.yaml          # Flutter dependencies
│       ├── lib/
│       │   ├── main.dart
│       │   ├── app.dart
│       │   ├── bridge/
│       │   │   └── native_bridge.dart  # dart:ffi bindings
│       │   ├── models/
│       │   │   └── device.dart
│       │   ├── pages/            # 5 page components
│       │   │   ├── dashboard_page.dart
│       │   │   ├── devices_page.dart
│       │   │   ├── device_detail_page.dart
│       │   │   ├── speed_test_page.dart
│       │   │   └── settings_page.dart
│       │   ├── providers/        # Provider state management
│       │   │   ├── scan_provider.dart
│       │   │   └── settings_provider.dart
│       │   └── services/
│       │       └── scanner_service.dart
│       ├── android/              # Android platform project
│       └── ios/                  # iOS platform project
└── docs/                         # Docusaurus documentation site
```

## Cargo Workspace Configuration

The root `Cargo.toml` defines the workspace and shared dependency versions. Every member crate uses `workspace = true` to inherit versions, avoiding duplication and version drift.

```toml
[workspace]
resolver = "2"
members = [
    "crates/openfing-core",
    "crates/openfing-ffi",
    "apps/desktop/src-tauri",
]

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "MIT"
repository = "https://github.com/openfing/openfing"

[workspace.dependencies]
openfing-core = { path = "crates/openfing-core" }
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
anyhow = "1"
thiserror = "1"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
axum = "0.7"
reqwest = { version = "0.12", features = ["rustls-tls"], default-features = false }
libc = "0.2"
```

**Key points:**

- `openfing-core` is a path dependency available to all workspace members.
- `tokio` with `features = ["full"]` provides the async runtime for the scanner, RPC server, and background monitor.
- `serde` with `derive` enables `#[derive(Serialize, Deserialize)]` on all model types.
- `reqwest` uses `rustls-tls` (not `native-tls`) to avoid OpenSSL system dependency issues on Linux and cross-compilation targets.

## How Tauri Integrates with the Workspace

The Tauri backend at `apps/desktop/src-tauri` is a workspace member. Its `Cargo.toml` declares:

```toml
[dependencies]
openfing-core.workspace = true
tauri = { version = "2", features = ["tray-icon"] }
# ... other deps
```

Tauri's build system (`tauri-build`) compiles the Rust backend into a binary that embeds the React frontend as static assets. The `main.rs` file:

1. Creates a `ScannerState` (shared state container).
2. Registers 40+ Tauri commands via `invoke_handler`.
3. Starts the background network monitor via `tauri::async_runtime::spawn`.
4. Starts the Axum HTTP RPC server on a dedicated thread.
5. Sets up the system tray icon.

The frontend communicates with the backend via `window.__TAURI__.core.invoke('command_name', { args })`, which is a JSON-over-IPC call into the Rust process.

## How Flutter Connects via FFI

The mobile app does not depend on the Cargo workspace directly. Instead, it uses `openfing-ffi`, which produces a C-compatible shared library:

| Target | Output |
|--------|--------|
| Android | `libopenfing_ffi.so` (loaded via `DynamicLibrary.open`) |
| iOS | `openfing_ffi.framework/openfing_ffi` |
| Linux (desktop dev) | `libopenfing_ffi.so` |

The FFI crate's `crate-type = ["cdylib", "staticlib"]` produces both library formats. The `staticlib` is used by iOS (which prefers static linking), while `cdylib` is used by Android and Linux.

On the Dart side, `NativeBridge` in `bridge/native_bridge.dart` uses `dart:ffi` to look up each `#[no_mangle] extern "C"` function by name. All functions accept and return `*mut c_char` (JSON strings), keeping the FFI surface minimal — no complex struct marshalling is needed.

Heavy operations (scan, speed test) are wrapped in `compute()` to run on a background Dart isolate, preventing UI jank.

## Shared Dependencies

These dependencies are defined at the workspace level and inherited by all Rust crates:

| Dependency | Used By | Purpose |
|-----------|---------|---------|
| `tokio` | core, ffi, desktop | Async runtime for scanning, monitoring, RPC |
| `serde` + `serde_json` | core, ffi, desktop | JSON serialization for all data exchange |
| `anyhow` | core, ffi, desktop | Error handling with context |
| `thiserror` | core | Typed error enums |
| `tracing` | core, ffi, desktop | Structured logging |
| `tracing-subscriber` | ffi, desktop | Log output configuration |
| `axum` | desktop | HTTP RPC server |
| `reqwest` | core, desktop | HTTP client for speed tests |
| `libc` | core, desktop | Raw system calls (traceroute sockets) |

**Core-only dependencies** (not shared with desktop/ffi):

| Dependency | Purpose |
|-----------|---------|
| `pnet` | Raw ARP packet construction and network interface enumeration |
| `surge-ping` | ICMP ping with TTL support |
| `trust-dns-resolver` | Async DNS resolution (reverse lookups, benchmarks) |
| `mdns-sd` | mDNS service discovery |
| `rusqlite` | SQLite database access (bundled) |
| `lettre` | SMTP email notifications |

## Build Order and Dependency Graph

<Mermaid chart={`graph TB
    Core["openfing-core<br/>(crates/openfing-core)"]
    FFI["openfing-ffi<br/>(crates/openfing-ffi)"]
    Desktop["openfing-desktop<br/>(apps/desktop/src-tauri)"]
    Frontend["Desktop Frontend<br/>(apps/desktop — npm)"]
    Mobile["Mobile App<br/>(apps/mobile — Flutter)"]

    Core --> FFI
    Core --> Desktop
    FFI --> Mobile
    Desktop --> Frontend

    style Core fill:#f9f,stroke:#333
    style FFI fill:#bbf,stroke:#333
    style Desktop fill:#bfb,stroke:#333
    style Frontend fill:#ffb,stroke:#333
    style Mobile fill:#fbf,stroke:#333`} />

Build order:

1. **`openfing-core`** compiles first — no internal dependencies.
2. **`openfing-ffi`** and **`openfing-desktop`** compile in parallel — both depend only on `openfing-core`.
3. **Desktop frontend** (`npm run build`) produces static assets that Tauri embeds at build time.
4. **Mobile app** links against the pre-built `libopenfing_ffi.so` / framework at compile time.

## CI Pipeline

<Mermaid chart={`graph LR
    Push["git push"] --> Lint["Lint + Format<br/>cargo fmt --check<br/>cargo clippy"]
    Lint --> Test["rust-test<br/>cargo test --workspace"]
    Test --> DesktopBuild["desktop-build<br/>cargo tauri build"]
    Test --> FlutterTest["flutter-test<br/>flutter test"]
    DesktopBuild --> Artifacts["Release Artifacts<br/>(.dmg, .msi, .AppImage)"]
    FlutterTest --> APK["Android APK<br/>flutter build apk"]`} />

**Pipeline stages:**

1. **Lint + Format** — `cargo fmt --check` and `cargo clippy --workspace` catch style violations and common mistakes.
2. **rust-test** — `cargo test --workspace` runs unit and integration tests for `openfing-core`, `openfing-ffi`, and `openfing-desktop`.
3. **desktop-build** — `cargo tauri build` produces platform installers (`.dmg` on macOS, `.msi` on Windows, `.AppImage`/`.deb` on Linux). Depends on `rust-test` passing.
4. **flutter-test** — `flutter test` runs Dart unit tests for the mobile app. Runs in parallel with `desktop-build`.
5. **Artifacts** — Release binaries are published as GitHub Release assets.

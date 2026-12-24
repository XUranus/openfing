---
sidebar_position: 2
title: Monorepo Structure
description: How the Cargo workspace, shared React UI, Tauri backend, and docs are organized.
---

import Mermaid from '@site/src/components/Mermaid';


# Monorepo Structure

OpenFing uses a monorepo that unifies two build systems — Cargo (Rust workspace) and npm (React/Vite frontend + docs) — under one Git repository. Desktop and Android share the same frontend source, Tauri backend, and Rust core.

## Directory Tree

```
openfing/
├── Cargo.toml                    # Workspace root: members = core + src-tauri
├── crates/
│   └── openfing-core/            # Platform-agnostic core library
│       ├── Cargo.toml
│       ├── data/oui.txt          # Full IEEE OUI vendor database (~40k prefixes)
│       ├── tests/fixtures/       # X.509 certificate test fixture
│       └── src/
│           ├── lib.rs
│           ├── model/            # Device, NetworkInterface, Port, Insight...
│           ├── scanner/          # arp, icmp, port, tls_probe, mdns, upnp,
│           │                     # ssdp, dhcp, netbios, snmp, http_probe,
│           │                     # dns, security, router_vuln, camera_detect, privacy
│           ├── fingerprint/      # oui, ports, banner, vendor/model inference
│           ├── network/          # monitor, speed, dns_bench, traceroute,
│           │                     # health, wifi, blocker, bandwidth, quality,
│           │                     # insights, notify, wol, isp_bench
│           ├── storage/          # SQLite (12 tables)
│           ├── platform/         # interfaces + gateway detection
│           ├── monitor.rs        # background monitor + automation/schedules
│           ├── state.rs          # ScannerState, merge logic, elevation
│           ├── settings.rs       # AppSettings + atomic persistence
│           └── api/              # optional localhost Axum REST API
├── src/                          # Shared React + TypeScript UI
│   ├── components/               # AdaptiveSelect, PullToRefresh, IpAddress,
│   │                             # deviceColumns, vendorBrandData, icons, Logo...
│   ├── context/ScanContext.tsx
│   ├── pages/                    # 21 pages (Dashboard, Devices, Security...)
│   ├── i18n/locales/             # en, zh-CN, zh-TW, ja, ko
│   ├── styles/global.css
│   └── utils/platform.ts         # isAndroid detection
├── public/
│   ├── logo.svg                  # App logo
│   └── vendors/                  # Packaged raster vendor logos
├── src-tauri/
│   ├── Cargo.toml                # Tauri backend (desktop + Android)
│   ├── tauri.conf.json
│   ├── icons/                    # Generated desktop/mobile icons
│   └── gen/android/              # Android project
│       └── app/src/main/java/com/openfing/desktop/
│           ├── MainActivity.kt   # Edge-to-edge bars, WebView setup, WiFi init
│           └── WifiHelper.kt     # WifiManager scan/BSSID via JNI
├── index.html                    # Vite entry + splash screen
├── package.json                  # React/Vite/Tauri CLI/simple-icons
└── docs/                         # Docusaurus documentation site
```

## Cargo Workspace Configuration

```toml
[workspace]
resolver = "2"
members = [
    "crates/openfing-core",
    "src-tauri",
]

[workspace.package]
version = "0.1.0"
edition = "2021"
license = "MIT"
```

Key shared dependencies are defined at the workspace level (`tokio`, `serde`, `anyhow`, `tracing`, `reqwest` with rustls, `libc`). Core-only dependencies include `pnet`, `surge-ping`, `trust-dns-resolver`, `mdns-sd`, `rusqlite`, `lettre`, `axum` and `chrono`.

## How Tauri Integrates with the Workspace

`src-tauri` depends on `openfing-core` as a path dependency. On startup (`src-tauri/src/lib.rs`):

1. Initializes reloadable tracing with the configured log level.
2. Creates `ScannerState` with the app config directory and loads `settings.json`.
3. Registers 54 Tauri commands across `commands::{scan, scanner, network, security, database, settings, automation}`.
4. Spawns the background monitor task.
5. Optionally starts the localhost REST API when `api_enabled` is true.
6. Sets up the system tray icon on desktop.

The frontend calls commands with `invoke()` from `@tauri-apps/api/core`. Tauri serializes arguments/returns as JSON automatically.

## Android Integration

Android uses the same `src/` frontend and `src-tauri` backend. The Android-specific pieces live in `src-tauri/gen/android`:

- Gradle builds the Rust library for Android ABIs and packages it as a JNI `.so`.
- `WifiHelper.connectedBssid` / `WifiHelper.scan` are exposed to Rust over JNI (`src-tauri/src/lib.rs` exports `JNI_OnLoad`).
- Release builds enable R8 minification; `proguard-rules.pro` keeps `MainActivity` and `WifiHelper` native-call targets.
- The UI detects Android at runtime and switches to touch-optimized layouts (bottom navigation, bottom-sheet selects, pull-to-refresh).

## Build Order

<Mermaid chart={`graph TB
    Core["openfing-core<br/>(crates/openfing-core)"]
    Backend["Tauri Backend<br/>(src-tauri)"]
    Frontend["Shared React UI<br/>(. — npm/Vite)"]
    DesktopArtifact["Desktop binary"]
    AndroidArtifact["Android APK"]

    Core --> Backend
    Frontend --> DesktopArtifact
    Frontend --> AndroidArtifact
    Backend --> DesktopArtifact
    Backend --> AndroidArtifact`} />

1. `openfing-core` compiles first (no internal dependencies).
2. `npm install` / `npm run build` builds the shared frontend into `dist/`.
3. `npx tauri build` embeds `dist/` into the desktop binary.
4. `npx tauri android build --apk` compiles the Rust backend for Android, packages `dist/` and the JNI library into an APK.

## Verification Commands

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p openfing-core
npx tsc --noEmit
npm test
npm run build
```

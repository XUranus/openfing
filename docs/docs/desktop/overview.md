---
sidebar_position: 1
title: Desktop App Overview
---

import Mermaid from '@site/src/components/Mermaid';


# Desktop App Overview

OpenFing Desktop is a native network scanner and monitoring application built with **Tauri v2**, combining a Rust backend (`src-tauri` + `openfing-core`) with a shared React/TypeScript frontend (`src/`). The same frontend is also used by the Android app.

## Architecture

<Mermaid chart={`graph TB
    subgraph "Frontend (Webview)"
        React["React 18 + TypeScript"]
        Router["react-router-dom v6 (HashRouter)"]
        ScanCtx["ScanContext (state)"]
        Pages["21 Pages"]
        React --> Router
        React --> ScanCtx
        Router --> Pages
    end

    subgraph "Tauri IPC Bridge"
        Invoke["invoke() calls"]
    end

    subgraph "Backend (Rust)"
        Cmds["Tauri Commands (54)"]
        State["ScannerState"]
        Monitor["Background Monitor"]
        Tray["System Tray"]
        API["Optional REST API (127.0.0.1:9821)"]
        DB["SQLite Database"]
        Core["openfing-core crate"]
    end

    Pages --> Invoke
    Invoke --> Cmds
    Cmds --> State
    Cmds --> Core
    Monitor --> State
    Monitor --> DB
    Cmds --> DB
    API --> State
    Tray --> Cmds`} />

## Why Tauri v2?

| Factor | Tauri | Electron |
|--------|-------|----------|
| Binary size | ~10–15 MB | ~150+ MB |
| Memory usage | ~30–50 MB | ~150+ MB |
| Runtime | System webview (WebKitGTK/WebView2/WebKit) | Bundled Chromium |
| Backend language | Rust | Node.js |
| Mobile support | Tauri v2 Android reuses the same UI/backend | Separate stack |

## Frontend Stack

Located at `src/`:

- **React 18 + TypeScript + Vite**
- **react-router-dom v6** with `HashRouter`
- **lucide-react** icons + **Simple Icons**/official brand logos for vendors and OS
- **@tauri-apps/api** (`invoke`) for IPC
- **framer-motion** for page/card transitions
- Built-in typed i18n with 5 locales (`en`, `zh-CN`, `zh-TW`, `ja`, `ko`)

Global state lives in `src/context/ScanContext.tsx` (devices, interfaces, scanning/progress, notifications, permission state). Shared table columns are in `src/components/deviceColumns.tsx`; shared UI atoms include `AdaptiveSelect`, `PullToRefresh`, `IpAddress`, `GlassTable`, `Logo`.

## Backend Stack

Located at `src-tauri/`:

- **54 registered Tauri commands** across 7 modules:
  - `scan.rs` (12) — permissions, interfaces, scan network/host, progress, cancel, monitor events, custom/UDP ports, DHCP leases
  - `scanner.rs` (1) — `request_elevation`
  - `network.rs` (15) — speed test, DNS, traceroute, health, quality score, ISP benchmark, WOL, insights, WiFi, bandwidth, outages, MAC vendor lookup
  - `security.rs` (5) — security findings, router vulns, camera findings, privacy findings, router security scores
  - `database.rs` (13) — history, timeline, presence, blocking, schedules, custom fields
  - `settings.rs` (3) — get/save settings, dynamic log level
  - `automation.rs` (5) — automation rules CRUD/toggle
- **Background monitor** (`openfing-crate::monitor`) — periodic scans when `auto_scan_interval_secs > 0`; event detection, notifications, automation actions, auto-block and parental schedule/daily-limit enforcement.
- **Optional REST API** (`openfing-core::api`) — Axum server on `127.0.0.1:9821`, disabled by default, optional `X-API-Key` auth; see [REST Server](./rpc-server.md).
- **System tray** — Scan, Show, Quit.
- **`openfing-core`** — shared scanner, TLS/mDNS/UPnP probes, 40k+ OUI DB, fingerprinting, diagnostics and SQLite storage.

## Frontend–Backend Communication

```typescript
import { invoke } from "@tauri-apps/api/core";

const devices = await invoke<Device[]>("scan_network", {
  interface: selectedInterface,
});
```

```rust
#[tauri::command]
pub async fn scan_network(
    interface: NetworkInterface,
    state: State<'_, AppState>,
) -> Result<Vec<Device>, String> {
    openfing_core::state::scan_network_inner(interface, &state.scanner).await
}
```

Arguments/returns are serialized as JSON automatically; Rust `Err` becomes a rejected promise.

## Permissions

On Linux desktop, `check_scan_permissions` checks for `AF_PACKET` raw socket access. If missing, a shared `ElevationBanner` appears on Dashboard and Devices; clicking **Grant Permission** runs `pkexec setcap cap_net_raw,cap_net_admin+ep <binary>` and automatically restarts the app so capabilities take effect. Permission is checked once at app startup, so switching tabs does not re-prompt. Rootless fallback scanning works even without elevation.

## Build and Development

```bash
npm install
npx tauri dev       # desktop dev
npx tauri build     # production build
```

### Project Structure

```
./
  src/                    # Shared React frontend
    App.tsx               # Router + sidebar/bottom nav
    context/ScanContext.tsx
    components/           # AdaptiveSelect, IpAddress, deviceColumns, icons...
    pages/                # 21 pages
    i18n/locales/         # en, zh-CN, zh-TW, ja, ko
    styles/global.css
  src-tauri/              # Tauri Rust backend
    src/lib.rs            # Command registration, setup, monitor, JNI_OnLoad
    src/commands/         # scan, scanner, network, security, database, settings, automation
    gen/android/          # Android project (Kotlin WifiHelper/MainActivity)
  crates/openfing-core/   # Shared core library
```

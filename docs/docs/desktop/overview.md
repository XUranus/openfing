---
sidebar_position: 1
title: Desktop App Overview
---

import Mermaid from '@site/src/components/Mermaid';


# Desktop App Overview

OpenFing Desktop is a native network scanner and monitoring application built with **Tauri v2**, combining a Rust backend with a React frontend. It provides real-time device discovery, port scanning, security analysis, and network health diagnostics -- all from a single lightweight binary.

## Architecture

<Mermaid chart={`graph TB
    subgraph "Frontend (Webview)"
        React["React 18 + TypeScript"]
        Router["react-router-dom v6"]
        ScanCtx["ScanContext (state)"]
        Pages["16 Pages"]
        React --> Router
        React --> ScanCtx
        Router --> Pages
    end

    subgraph "Tauri IPC Bridge"
        Invoke["invoke() calls"]
    end

    subgraph "Backend (Rust)"
        Cmds["Tauri Commands (37+)"]
        State["ScannerState"]
        Monitor["Background Monitor"]
        Tray["System Tray"]
        RPC["RPC Server :9877"]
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
    RPC --> Cmds
    Tray --> Cmds`} />

## Why Tauri v2?

Tauri was chosen over Electron and native GUI frameworks for several reasons:

| Factor | Tauri | Electron |
|--------|-------|----------|
| Binary size | ~10-15 MB | ~150+ MB |
| Memory usage | ~30-50 MB | ~150+ MB |
| Runtime | System webview (WebView2/Webkit) | Bundled Chromium |
| Backend language | Rust (native performance) | Node.js |
| Security | Fine-grained IPC permissions | Full Node.js access |
| OS integration | System tray, file access, raw sockets | Limited without native modules |

Tauri's architecture means OpenFing uses the operating system's native web renderer rather than bundling a browser engine, resulting in a significantly smaller footprint. The Rust backend provides direct access to raw sockets for ARP scanning, which would be difficult or impossible from a pure JavaScript environment.

## Frontend Stack

The frontend is a single-page application located at `apps/desktop/src/`:

- **React 18** -- Component-based UI with hooks
- **TypeScript** -- Type-safe development with interfaces that mirror Rust structs
- **Vite** -- Fast dev server and optimized production builds
- **react-router-dom v6** -- Hash-based routing (`HashRouter`) for Tauri compatibility
- **lucide-react** -- Icon library used across all pages
- **@tauri-apps/api** -- IPC bridge (`invoke` function) to call Rust commands

The frontend maintains 19 TSX page components. Global scan state is provided through a React Context (`ScanContext`) that wraps the entire application, giving every page access to devices, interfaces, scanning status, and notifications.

## Backend Stack

The backend is a Rust application at `apps/desktop/src-tauri/`:

- **Tauri commands** -- 37 registered commands across 4 modules (`scanner`, `network`, `settings`, `rpc`)
- **Background monitor** -- A tokio async task that periodically scans the network, detects device state changes, persists results to SQLite, auto-blocks unknown devices, and enforces parental control schedules
- **RPC server** -- An Axum HTTP server on `localhost:9877` that mirrors all Tauri commands as REST endpoints, enabling external tools and scripts to control OpenFing
- **System tray** -- Scan, Show, and Quit menu items with tooltip
- **openfing-core** -- Shared Rust crate providing ARP scanning, port scanning, device fingerprinting, OUI MAC vendor lookup, and network monitoring

## Frontend-Backend Communication

Communication between the React frontend and the Rust backend happens through Tauri's IPC mechanism. The frontend calls `invoke()` from `@tauri-apps/api/core`, and Tauri routes the call to the corresponding Rust function:

```typescript
// Frontend (TypeScript)
import { invoke } from '@tauri-apps/api/core';

const devices = await invoke<Device[]>('scan_network', {
  interface: selectedInterface,
});
```

```rust
// Backend (Rust)
#[tauri::command]
async fn scan_network(
    interface: NetworkInterface,
    state: State<'_, ScannerState>,
) -> Result<Vec<Device>, String> {
    // ... ARP scan, fingerprinting, persistence
    Ok(devices)
}
```

Tauri serializes arguments and return values as JSON automatically. Rust `Result::Err` values become JavaScript exceptions that the frontend catches with `try/catch`.

## Build and Development

### Prerequisites

- **Rust** toolchain (stable, via rustup)
- **Node.js** 18+ and npm
- **System dependencies** (Linux): `webkit2gtk-4.1`, `libappindicator3`, `librsvg2`

### Development

```bash
# Install frontend dependencies
cd apps/desktop && npm install

# Run the desktop app in development mode (hot-reload frontend)
cd apps/desktop && npm run tauri dev
```

### Production Build

```bash
# Build optimized binary
cd apps/desktop && npm run tauri build
```

The build output is a platform-specific binary (e.g., `.deb` and `.AppImage` on Linux, `.dmg` on macOS, `.msi` on Windows).

### Project Structure

```
apps/desktop/
  src/                    # React frontend
    App.tsx               # Router + layout + sidebar
    main.tsx              # React entry point
    types.ts              # TypeScript interfaces (mirror Rust structs)
    context/
      ScanContext.tsx      # Global scan state provider
    pages/                # 16 page components
      Dashboard.tsx
      Devices.tsx
      DeviceDetail.tsx
      Topology.tsx
      Presence.tsx
      Timeline.tsx
      SpeedTest.tsx
      Security.tsx
      Insights.tsx
      History.tsx
      DnsBenchmark.tsx
      TraceroutePage.tsx
      HealthCheck.tsx
      ParentalControls.tsx
      IspBenchmark.tsx
      Settings.tsx
    styles/
      global.css
  src-tauri/              # Rust backend
    src/
      main.rs             # App entry, command registration, tray, monitor
      commands/
        mod.rs            # Module declarations
        scanner.rs        # 28 scan/device/blocking commands
        network.rs        # 7 network utility commands
        settings.rs       # 2 settings commands
        rpc.rs            # Axum HTTP RPC server (37 endpoints)
    scripts/              # Helper scripts (e.g., set-caps.sh for elevation)
    Cargo.toml

crates/
  openfing-core/          # Shared core library
    src/
      scanner/            # ARP scanning, ICMP, port scanning
      network/            # Monitor, bandwidth, DNS benchmark, blocker
      fingerprint/        # OUI vendor lookup, device type detection
      storage/            # SQLite database layer
```

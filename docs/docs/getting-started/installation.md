---
slug: /getting-started/installation
sidebar_position: 1
title: Installation
description: How to install and build OpenFing from source on Linux, macOS, and Windows.
---

import Mermaid from '@site/src/components/Mermaid';


# Installation

This guide walks you through building OpenFing from source. OpenFing is a Rust workspace with three main components -- the core scanning library, a Tauri v2 desktop app, and a Flutter mobile app. This page covers all prerequisites, build steps, and platform-specific configuration.

## Prerequisites

Before you begin, make sure the following tools are installed on your system:

| Tool | Minimum Version | Purpose |
|------|-----------------|---------|
| **Rust** | 1.75+ | Core library and Tauri backend |
| **Node.js** | 18+ | Desktop frontend (React + Vite) |
| **pnpm or npm** | Latest | Frontend package management |
| **SQLite** | 3.35+ | Embedded database (bundled via rusqlite) |
| **Flutter SDK** | 3.2+ | Mobile app (optional) |

### Installing Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustc --version   # verify >= 1.75
```

### Installing Node.js

Use [nvm](https://github.com/nvm-sh/nvm) or your system package manager:

```bash
# via nvm
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.39.7/install.sh | bash
nvm install 18
node --version    # verify >= 18
```

### Installing Flutter (Mobile Only)

Follow the [official Flutter install guide](https://docs.flutter.dev/get-started/install) for your platform. Verify:

```bash
flutter --version   # verify >= 3.2.0
```

## Clone the Repository

```bash
git clone https://github.com/xuranus/openfing.git
cd openfing
```

## Build Dependency Graph

The project is organized as a Cargo workspace. Understanding how the components relate helps when building:

<Mermaid chart={`graph TD
    CORE["crates/openfing-core<br/>(Rust core library)"]
    FFI["crates/openfing-ffi<br/>(C-ABI FFI bridge)"]
    TAURI["apps/desktop/src-tauri<br/>(Tauri v2 backend)"]
    FRONTEND["apps/desktop/<br/>(React + TypeScript + Vite)"]
    MOBILE["apps/mobile/<br/>(Flutter + dart:ffi)"]

    CORE --> TAURI
    CORE --> FFI
    FFI --> MOBILE
    TAURI --> FRONTEND

    style CORE fill:#e1f5fe,stroke:#0288d1
    style FFI fill:#fff3e0,stroke:#f57c00
    style TAURI fill:#e8f5e9,stroke:#388e3c
    style FRONTEND fill:#e8f5e9,stroke:#388e3c
    style MOBILE fill:#fce4ec,stroke:#c62828`} />

**openfing-core** is the foundation -- it contains the scanner, network monitor, fingerprinting engine, database layer, and all domain logic. Both the desktop Tauri backend and the mobile FFI bridge depend on it.

## Build the Core Library

Start by verifying the core library compiles:

```bash
cargo build -p openfing-core
```

This downloads all Rust dependencies (pnet, surge-ping, mdns-sd, rusqlite, tokio, etc.) and compiles the scanning engine. If this step succeeds, you know the foundation is solid.

:::tip
Run `cargo test -p openfing-core` to verify everything works before proceeding to the desktop or mobile builds.
:::

## Desktop App Setup

The desktop app uses **Tauri v2** with a **React 18 + TypeScript + Vite** frontend. The dev server runs on port **5173** (Vite default) and Tauri wraps it in a native webview window.

### Install Frontend Dependencies

```bash
cd apps/desktop
npm install
```

This installs React, react-router-dom, lucide-react, @tauri-apps/api v2, and all dev tooling.

### Run in Development Mode

```bash
npm run dev
```

This starts the Vite dev server on `http://localhost:5173` and launches the Tauri native window. Changes to React/TypeScript files hot-reload instantly. Rust backend changes trigger a full recompile and window restart.

:::info
The first `npm run dev` invocation compiles the entire Tauri Rust backend from scratch, which may take 2-5 minutes depending on your hardware. Subsequent runs use incremental compilation and are much faster.
:::

### Build for Production

```bash
npm run build
```

This runs `tsc && vite build` to produce optimized frontend assets, then Tauri packages everything into a native binary for your platform.

### Window Configuration

The Tauri window opens at **1200x800** pixels (minimum 800x600). A system tray icon is enabled by default. The Content Security Policy allows connections to `self` and `https://speed.cloudflare.com` for the speed test feature.

## Mobile App Setup

The mobile app uses **Flutter 3** with **flutter_rust_bridge v2** to call the Rust core library via C-ABI FFI.

### Install Flutter Dependencies

```bash
cd apps/mobile
flutter pub get
```

### Build and Run

```bash
# Android
flutter run -d android

# iOS (macOS only)
flutter run -d ios
```

The `ScannerService` runs scans on background isolates via `compute()` to keep the UI responsive.

:::warning
The mobile app requires the FFI bridge (`crates/openfing-ffi`) to be compiled for your target architecture. This happens automatically during `flutter run`, but can take several minutes on first build.
:::

## Linux Permissions

On Linux, OpenFing requires **raw socket access** for ARP scanning, ICMP ping sweeps, and device blocking (ARP spoofing). Without elevated capabilities, scans will either fail or return incomplete results.

### How It Works

OpenFing uses a **polkit-based elevation prompt**. When you first attempt a scan, the app detects missing capabilities and offers to elevate via a system dialog. Behind the scenes, this runs:

```bash
pkexec setcap cap_net_raw,cap_net_admin+ep /path/to/openfing-binary
```

This grants the binary raw socket and network admin capabilities without running the entire app as root.

### Option A: Polkit Setup (Recommended)

The project includes a setup script and polkit policy:

```bash
cd apps/desktop/scripts
chmod +x setup-permissions.sh
sudo ./setup-permissions.sh
```

This installs the polkit policy file to `/usr/share/polkit-1/actions/com.openfing.scanner.policy`, enabling the graphical elevation prompt.

### Option B: Manual setcap

If you prefer to set capabilities manually:

```bash
# Find the binary
BINARY=$(which openfing 2>/dev/null || echo "./target/release/openfing")

# Grant raw socket capabilities
sudo setcap cap_net_raw,cap_net_admin+ep "$BINARY"

# Verify
getcap "$BINARY"
# Output: /path/to/openfing = cap_net_admin,cap_net_raw+ep
```

:::warning
Capabilities are lost when the binary is recompiled. You need to re-run `setcap` after each rebuild, or use the polkit approach which handles this automatically.
:::

### Option C: Run as Root (Not Recommended)

```bash
sudo ./target/release/openfing
```

Running the full application as root is discouraged because the Tauri webview, React frontend, and all subprocesses inherit root privileges.

## macOS Notes

- No special permissions are needed for ICMP ping or ARP scanning on macOS.
- The mDNS discovery works out of the box via the system resolver.
- Build with: `cargo build -p openfing-core && cd apps/desktop && npm install && npm run dev`
- Tauri produces a `.app` bundle on `npm run build`.

## Windows Notes

- ICMP ping works without elevation on Windows.
- ARP scanning and device blocking may require **Administrator** privileges. Right-click the app and select "Run as administrator" if scans return no results.
- The Tauri build produces an `.msi` installer.

## Troubleshooting

### "Permission denied" or empty scan results on Linux

Your binary lacks raw socket capabilities. Run the polkit setup script or apply `setcap` manually (see [Linux Permissions](#linux-permissions)).

### `cargo build` fails with linking errors

Make sure you have a C linker installed:

```bash
# Debian/Ubuntu
sudo apt install build-essential pkg-config libssl-dev

# Fedora
sudo dnf install gcc openssl-devel pkg-config

# Arch
sudo pacman -S base-devel openssl pkg-config
```

### Vite dev server port conflict

If port 5173 is already in use, Vite will prompt you to use another port. Alternatively, stop the conflicting process:

```bash
lsof -i :5173
kill <PID>
```

### Tauri window shows a blank screen

This usually means the frontend failed to compile. Check the terminal output for TypeScript errors. You can test the frontend independently:

```bash
cd apps/desktop
npm run dev   # starts only the Vite server without Tauri
```

Then open `http://localhost:5173` in your browser.

### Flutter build fails on mobile

Ensure the FFI bridge compiles first:

```bash
cargo build -p openfing-ffi --target aarch64-linux-android  # Android
cargo build -p openfing-ffi --target aarch64-apple-ios      # iOS
```

### Database locked errors

Only one instance of OpenFing should access the SQLite database at a time. Close any other running instances before starting a new one.

## Next Steps

Once everything is installed and running, head to the [Quick Start](./quick-start.md) guide to run your first network scan.

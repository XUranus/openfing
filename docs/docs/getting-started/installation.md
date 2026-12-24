---
slug: /getting-started/installation
sidebar_position: 1
title: Installation
description: How to install and build OpenFing from source on desktop and Android.
---

import Mermaid from '@site/src/components/Mermaid';


# Installation

OpenFing is a Rust workspace with a shared React/TypeScript frontend and Tauri v2 shells for desktop and Android. This guide covers prerequisites, build steps and platform-specific permissions.

## Prerequisites

| Tool | Minimum Version | Purpose |
|------|-----------------|---------|
| **Rust** | 1.75+ | Core library and Tauri backend |
| **Node.js** | 18+ | Shared React frontend (React + Vite) |
| **npm** | Latest | Frontend dependencies |
| **SQLite** | 3.35+ | Embedded database (bundled via rusqlite) |
| **Android SDK/NDK + Java 17+** | Optional | Android builds only |

### Installing Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustc --version   # verify >= 1.75
```

### Installing Node.js

Use [nvm](https://github.com/nvm-sh/nvm) or your system package manager:

```bash
curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.39.7/install.sh | bash
nvm install 18
node --version
```

### Android Toolchain (Mobile Only)

Install Android Studio or the SDK command-line tools, then configure `ANDROID_HOME`, `NDK_HOME`, and Java 17+. Add the Rust target:

```bash
rustup target add aarch64-linux-android
```

## Clone the Repository

```bash
git clone https://github.com/openfing/openfing.git
cd openfing
```

## Build Dependency Graph

<Mermaid chart={`graph TD
    CORE["crates/openfing-core<br/>(Rust core library)"]
    TAURI["src-tauri<br/>(Tauri v2 backend)"]
    FRONTEND["src/<br/>(shared React + TypeScript + Vite)"]
    DESKTOP["Desktop build"]
    ANDROID["Android APK<br/>(Tauri mobile + Kotlin JNI)"]

    CORE --> TAURI
    TAURI --> DESKTOP
    TAURI --> ANDROID
    FRONTEND --> DESKTOP
    FRONTEND --> ANDROID

    style CORE fill:#e1f5fe,stroke:#0288d1
    style TAURI fill:#e8f5e9,stroke:#388e3c
    style FRONTEND fill:#e8f5e9,stroke:#388e3c
    style DESKTOP fill:#fce4ec,stroke:#c62828
    style ANDROID fill:#fce4ec,stroke:#c62828`} />

## Build the Core Library

```bash
cargo build -p openfing-core
cargo test -p openfing-core
```

## Desktop App

```bash
npm install
npx tauri dev       # development
npx tauri build     # production binary/installers
```

`npm run dev` starts only the Vite frontend at `http://localhost:5173`; `npx tauri dev` wraps it in the native desktop window.

### Window Configuration

The Tauri window opens at 1200x800 (minimum 800x600) with a system tray icon. CSP allows `'self'` and `https://speed.cloudflare.com` for speed tests.

## Android App

The Android project lives in `src-tauri/gen/android` and reuses the same frontend and Tauri commands.

```bash
# Build unsigned universal release APK
npx tauri android build --apk

# Output
# src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
```

Sign for local installation (debug keystore example):

```bash
$ANDROID_HOME/build-tools/36.0.1/apksigner sign \
  --ks ~/.android/debug.keystore \
  --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias androiddebugkey \
  --out app-universal-release-signed.apk \
  app-universal-release-unsigned.apk

adb install -r app-universal-release-signed.apk
```

Android scans without root (UDP/TCP/ICMP probing) because the sandbox blocks raw sockets and ARP table access. See [Android App Overview](../mobile/overview.md) and [Android JNI Bridge](../mobile/ffi-bridge.md).

## Linux Permissions

Raw ARP/ICMP and ARP blocking need `CAP_NET_RAW` / `CAP_NET_ADMIN`. Without them, OpenFing uses a rootless fallback (`/proc/net/arp`, `ip neigh`, UDP/TCP probes, DGRAM ICMP).

### Option A: Polkit prompt (Recommended)

Click **Grant Permission** in the app when prompted. It runs:

```bash
pkexec setcap cap_net_raw,cap_net_admin+ep /path/to/openfing-binary
```

File capabilities only apply to newly started processes, so the app restarts automatically after a successful grant. The permission check runs once at app startup and is not re-prompted on tab switches.

### Option B: Manual setcap

```bash
BINARY=$(which openfing 2>/dev/null || echo "./target/release/openfing")
sudo setcap cap_net_raw,cap_net_admin+ep "$BINARY"
getcap "$BINARY"
```

:::warning
Capabilities are lost when the binary is overwritten by a rebuild. Re-run `setcap` after rebuilding, or rely on the rootless fallback for basic scanning.
:::

### Option C: Run as Root (Not Recommended)

Running the entire Tauri app as root is discouraged; prefer capabilities.

## macOS Notes

- ICMP/ARP behavior varies by macOS version; `sudo` may be needed for ARP scanning.
- `npm install && npx tauri dev` works for development; `npx tauri build` produces a `.app`/`.dmg`.

## Windows Notes

- ICMP ping works without elevation.
- ARP scanning/blocking may require Npcap and Administrator privileges.
- `npx tauri build` produces an installer.

## Troubleshooting

### "Permission denied" or empty results on Linux

Run the polkit grant or apply `setcap` manually. If you see the permission banner repeatedly, ensure you are running the rebuilt binary with capabilities; the app now auto-restarts after granting.

### `cargo build` linking errors

Install build tools and OpenSSL/pkg-config:

```bash
# Debian/Ubuntu
sudo apt install build-essential pkg-config libssl-dev
# Fedora
sudo dnf install gcc openssl-devel pkg-config
# Arch
sudo pacman -S base-devel openssl pkg-config
```

### Tauri window blank

Check TypeScript/Vite errors and test the frontend independently:

```bash
npm run build
npm run dev
```

### Android build fails

- Ensure `ANDROID_HOME` / `NDK_HOME` are set and Java 17+ is active.
- Ensure `rustup target add aarch64-linux-android` has been run.
- If release build crashes with JNI `NoSuchMethodError`, verify `proguard-rules.pro` still keeps `WifiHelper` and `MainActivity`.
- First Gradle build downloads dependencies and can take several minutes.

### Database locked errors

Only one OpenFing instance should access the SQLite database at once. Close other instances.

## Next Steps

Continue to the [Quick Start](./quick-start.md) guide to run your first scan.

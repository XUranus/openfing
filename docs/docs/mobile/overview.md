---
sidebar_position: 1
title: Android App Overview
description: Tauri v2 Android app architecture, shared UI, native WiFi bridge, permissions and build steps.
---

import Mermaid from '@site/src/components/Mermaid';


# Android App Overview

The OpenFing Android app is a **Tauri v2 mobile** application that reuses the same React + TypeScript UI (`src/`) and Rust backend (`src-tauri/`) as the desktop app. Android-specific code is limited to a small Kotlin layer for system UI integration and `WifiManager` access via JNI.

## Architecture

<Mermaid chart={`graph TB
    subgraph "Shared React UI (src/)"
        Pages["21 Pages<br/>Dashboard, Devices, Security, ..."]
        Ctx["ScanContext<br/>devices, interfaces, scan state"]
        Platform["platform.ts<br/>isAndroid responsive mode"]
    end

    subgraph "Tauri IPC"
        Invoke["invoke() commands"]
    end

    subgraph "Rust Backend (src-tauri)"
        Cmds["54 Tauri Commands"]
        Core["openfing-core<br/>rootless scanner + fingerprint"]
        Wifi["network::wifi"]
    end

    subgraph "Android Native (Kotlin)"
        Main["MainActivity.kt<br/>edge-to-edge, system bars, zoom off"]
        Helper["WifiHelper.kt<br/>WifiManager scan + connectedBssid"]
    end

    Pages --> Ctx
    Pages --> Platform
    Pages --> Invoke
    Invoke --> Cmds
    Cmds --> Core
    Cmds --> Wifi
    Wifi -->|JNI| Helper
    Main -->|registerNative| Wifi`} />

## Shared UI with Android Adaptations

All desktop pages are available on Android; the UI detects Android via `isAndroid` in `src/utils/platform.ts`:

- **Bottom navigation** — phone layout shows at most 4 tabs (Dashboard, Devices, Security, More); remaining pages live in the More sheet.
- **Pull-to-refresh** — data pages support touch pull-to-refresh, and refresh buttons are hidden on Android.
- **AdaptiveSelect** — native `<select>` is replaced by a custom bottom-sheet picker.
- **Device list** — two-line rows (hostname/title + IP subtitle with masked host number bold), offline rows dimmed, vendor logo column blank when no logo exists.
- **Dashboard** — interface dropdown and scan/cancel buttons span the full width.
- **Topology / Traceroute** — larger node icons and full-width inputs/buttons.
- **System UI** — status bar is visible above the app (not full-screen immersive), bottom nav respects gesture safe areas, WebView zoom is disabled.
- **Security page** — uses cached WiFi results instead of blocking on a multi-second scan.

## State Management

`src/context/ScanContext.tsx` owns shared scan state:

| Field | Description |
|-------|-------------|
| `devices` | Last scan results (loaded from backend cache at startup) |
| `interfaces` / `selectedInterface` | Available interfaces and current selection |
| `scanning` / `scanMessage` | Scan progress polled from `get_scan_progress` |
| `needsElevation` | Desktop-only raw-socket permission banner state; Android always has rootless access |
| `notifications` | Monitor event notifications (new device, offline/online, latency spike) |

Editable device fields (custom name, notes) are persisted through `update_device_custom_fields`; scanner merges preserve them.

## Android Scanning Model

Android's SELinux policy blocks raw sockets, `/proc/net/arp`, and `ip neigh` for normal apps. OpenFing therefore scans without root:

1. **Discovery** — UDP probes to populate kernel neighbor state, TCP connect probe on common ports, ICMP sweep (DGRAM ICMP).
2. **Enrichment** — reverse DNS, mDNS (24 service types), DHCP lease files, SSDP/UPnP descriptions, NetBIOS, SNMP, HTTP title/server, HTTPS certificate Subject/Issuer.
3. **Vendor inference** — MAC OUI when a MAC is available (e.g., mDNS/UPnP `deviceid`), UPnP manufacturer, model/hostname/HTTP/SNMP text hints, TLS certificate organization, Apple lockdownd port `62078`, and connected WiFi AP BSSID OUI via `WifiManager`.
4. **Limitation** — because client MACs are generally unavailable, Android vendor recognition can be less complete than desktop; the app shows `—`/blank rather than guessing when no evidence exists.

## Native Android Layer

### `MainActivity.kt`

- Extends `TauriActivity`.
- Enables edge-to-edge drawing while keeping status/navigation bars visible with dark/light icon contrast.
- Calls `WifiHelper.registerNative(this)` so JNI can call static Kotlin methods with a valid class loader.
- Disables WebView zoom (`setSupportZoom(false)`, `builtInZoomControls = false`, `displayZoomControls = false`).

### `WifiHelper.kt`

| Method | Purpose |
|--------|---------|
| `registerNative(activity)` | Calls `nativeInit(activity)` to store JavaVM/class/activity refs in Rust |
| `scan(context)` | Requests location permission if needed, runs `WifiManager.startScan()`, waits for results broadcast, returns JSON (SSID, BSSID, signal, channel, encryption, connected flag) |
| `connectedBssid(context)` | Returns current AP BSSID from `WifiManager.connectionInfo` without triggering a scan |

See [Android JNI Bridge](./ffi-bridge.md) for JNI details.

### Permissions (AndroidManifest.xml)

- `INTERNET`
- `ACCESS_WIFI_STATE`, `CHANGE_WIFI_STATE`
- `ACCESS_FINE_LOCATION`, `ACCESS_COARSE_LOCATION`, `NEARBY_WIFI_DEVICES`

Location / Nearby WiFi permission is needed for WiFi scan results and BSSID access on Android 6+/13+.

## Building and Installing

### Prerequisites

- Rust stable + Android target: `rustup target add aarch64-linux-android`
- Node.js 18+ and npm
- Android SDK / NDK and Java 17+ (`ANDROID_HOME` / `NDK_HOME` configured)
- Tauri CLI (`@tauri-apps/cli` is already a dependency)

### Build Release APK

```bash
# Build shared frontend + Android Rust library + Gradle APK
npx tauri android build --apk

# Output (unsigned)
# src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk
```

Sign for local installation (example with Android debug keystore):

```bash
$ANDROID_HOME/build-tools/36.0.1/apksigner sign \
  --ks ~/.android/debug.keystore \
  --ks-pass pass:android --key-pass pass:android \
  --ks-key-alias androiddebugkey \
  --out app-universal-release-signed.apk \
  app-universal-release-unsigned.apk

adb install -r app-universal-release-signed.apk
```

### Development

```bash
npx tauri android dev
```

### Release Build Notes

- R8 minification is enabled for release; `proguard-rules.pro` keeps `com.openfing.desktop.WifiHelper`, `MainActivity`, and native method holders so JNI calls do not break in release builds.
- `JNI_OnLoad` is exported from `src-tauri/src/lib.rs` and stores the `JavaVM` pointer for background Rust threads.

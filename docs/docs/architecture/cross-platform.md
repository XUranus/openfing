---
sidebar_position: 4
title: Cross-Platform Architecture
description: How OpenFing shares one Rust core and React UI across desktop and Android.
---

import Mermaid from '@site/src/components/Mermaid';


# Cross-Platform Architecture

OpenFing currently ships for **Linux, macOS, Windows and Android** with a single Rust core and a single React/TypeScript UI. Platform differences are isolated to the `platform` module, Tauri capabilities, and a small Android JNI bridge for WiFi APIs.

<Mermaid chart={`graph TB
    subgraph "Shared UI (src/)"
        React["React 18 + TypeScript"]
    end

    subgraph "Desktop (Tauri v2)"
        Desktop["Native webview<br/>Linux/macOS/Windows"]
        DesktopCmds["Tauri Commands"]
        DesktopNet["Raw sockets / ARP / ICMP<br/>rootless fallback"]
    end

    subgraph "Android (Tauri v2 mobile)"
        Mobile["Android WebView"]
        MobileCmds["Same Tauri Commands"]
        JNI["Kotlin WifiHelper via JNI<br/>WifiManager scan + BSSID"]
        Rootless["Rootless discovery<br/>UDP/TCP/ICMP"]
    end

    subgraph "Core (openfing-core)"
        Logic["Scanner + Fingerprint + Network + Storage"]
    end

    React --> DesktopCmds
    React --> MobileCmds
    DesktopCmds --> DesktopNet
    MobileCmds --> Rootless
    MobileCmds --> JNI
    DesktopNet --> Logic
    Rootless --> Logic
    JNI --> Logic

    style React fill:#16213e,stroke:#00d2ff,color:#fff
    style Logic fill:#0f3460,stroke:#7877c6,color:#fff`} />

## Platform Support Matrix

| Capability | Linux | macOS | Windows | Android |
|------------|-------|-------|---------|---------|
| UI | Tauri v2 | Tauri v2 | Tauri v2 | Tauri v2 mobile |
| Raw ARP / ICMP | With `CAP_NET_RAW` (optional) | Usually with `sudo`/permissions | Npcap / admin | Not available to sandboxed apps |
| Rootless discovery | `/proc/net/arp` + `ip neigh` + probes | `arp -an` + probes | `arp -a` + probes | UDP/TCP/ICMP probes |
| Client MAC addresses | Yes | Yes | Yes | Generally blocked by SELinux |
| WiFi scan | `iw` / `nmcli` | via system tools | via system tools | `WifiManager` via JNI |
| Connected AP BSSID vendor hint | `iw link` / `nmcli` | — | — | `WifiManager.connectionInfo` |
| Elevation flow | `pkexec setcap` + auto-restart | `osascript` | PowerShell/UAC | Not required (rootless) |
| ARP blocking | Yes with raw sockets | With root | With Npcap/admin | Not supported |

## Desktop (Linux / macOS / Windows)

- Tauri v2 shell with the shared React frontend.
- On Linux, `check_scan_permissions` probes `AF_PACKET` raw sockets. If missing, users can grant `cap_net_raw,cap_net_admin` to the binary via `pkexec setcap`; the app restarts once to apply capabilities and caches the result at app level.
- If raw sockets are unavailable, scanning falls back to rootless discovery (ARP cache + UDP/TCP probes + ICMP DGRAM).
- On macOS/Windows, platform-specific raw-socket and command-line helpers are used as documented in the core platform module.

## Android (Tauri v2 mobile)

The Android app reuses the same React UI and Tauri commands, with Android-specific native code in `src-tauri/gen/android/app/src/main/java/com/openfing/desktop/`:

- **`MainActivity.kt`** — edge-to-edge system bars, visible status bar, disabled WebView zoom, native bridge registration.
- **`WifiHelper.kt`** — `WifiManager` WiFi scan, connected BSSID helper, permission handling.
- **`proguard-rules.pro`** — keeps `MainActivity` and `WifiHelper` native-call targets for release builds.

### Scanning without root

Android's SELinux policy (`untrusted_app`) blocks `AF_PACKET`, `/proc/net/arp`, and `ip neigh` netlink access. OpenFing therefore:

1. Discovers hosts with UDP/TCP probes and ICMP.
2. Reads ARP cache only when the OS allows it.
3. Enriches devices via mDNS, SSDP/UPnP, DHCP, reverse DNS, NetBIOS, SNMP, HTTP and HTTPS TLS certificates.
4. Infers vendors from model/manufacturer text, TLS certificates, Apple lockdownd port `62078`, and the connected WiFi AP's BSSID OUI.

This means Android vendor information can be less complete than desktop, where client MAC addresses are directly available for OUI lookup.

### Android permissions

- `INTERNET`, `ACCESS_WIFI_STATE`, `CHANGE_WIFI_STATE`
- `ACCESS_FINE_LOCATION` / `ACCESS_COARSE_LOCATION` and `NEARBY_WIFI_DEVICES` for WiFi scan results and BSSID access

### Building Android

```bash
npx tauri android build --apk
```

The universal release APK is produced at:

`src-tauri/gen/android/app/build/outputs/apk/universal/release/app-universal-release-unsigned.apk`

Sign it with `apksigner` (debug keystore for local installs) before `adb install`.

## Shared UI behavior

The UI detects Android via `src/utils/platform.ts` and adapts:

- Bottom navigation (max 4 tabs on phones: Dashboard, Devices, Security, More)
- Pull-to-refresh on data pages, with refresh buttons hidden on Android
- Custom bottom-sheet `AdaptiveSelect` instead of native selects
- Two-line device rows (hostname + masked IP subtitle with bold host number)
- Full-width Dashboard controls and responsive topology/traceroute layout
- Offline devices dimmed at row level instead of a status column

## Localization

All UI copy, insight copy and backend timeline details are localized across English, Simplified Chinese, Traditional Chinese, Japanese and Korean.

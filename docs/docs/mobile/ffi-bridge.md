---
sidebar_position: 2
title: Android JNI Bridge
description: How the Tauri Android build calls native Kotlin WifiManager APIs through JNI.
---

import Mermaid from '@site/src/components/Mermaid';


# Android JNI Bridge

OpenFing does not use Flutter or a separate mobile FFI crate. Both desktop and Android share the React frontend and Tauri commands. On Android, a small JNI bridge connects the Rust core's `network::wifi` module to the platform `WifiManager` through `WifiHelper.kt`.

## How It Works

<Mermaid chart={`sequenceDiagram
    participant UI as React UI
    participant CMD as Tauri Command
    participant Rust as openfing-core (Rust)
    participant JNI as JNI bridge
    participant KT as WifiHelper.kt
    participant WM as Android WifiManager

    UI->>CMD: invoke("scan_wifi")
    CMD->>Rust: network::wifi::scan_wifi()
    Rust->>JNI: attach current thread
    JNI->>KT: WifiHelper.scan(activity)
    KT->>WM: startScan() + SCAN_RESULTS_AVAILABLE_ACTION
    WM-->>KT: List<ScanResult>
    KT-->>JNI: JSON string
    JNI-->>Rust: parse Vec<WifiNetwork>
    Rust-->>CMD: WifiAnalysis / networks
    CMD-->>UI: JSON response`} />

For network scanning, the gateway vendor hint uses `connectedBssid`:

1. Rust calls `wifi::connected_ap_vendor()` during scan.
2. JNI calls `WifiHelper.connectedBssid(activity)` (no scan triggered; returns empty without location permission).
3. Rust extracts the BSSID's OUI and looks up the vendor in the full OUI database, filling the gateway device's vendor when unknown.

## Native Side (`WifiHelper.kt`)

Location: `src-tauri/gen/android/app/src/main/java/com/openfing/desktop/WifiHelper.kt`

| Java/Kotlin API | JNI signature call | Description |
|-----------------|--------------------|-------------|
| `registerNative(activity)` | `nativeInit(activity)` | Stores global refs to the class and Activity inside Rust so background threads can use the app class loader |
| `scan(context): String` | `(Landroid/content/Context;)Ljava/lang/String;` | Checks location permission, starts WiFi scan, waits for results broadcast (3s timeout), returns JSON `{networks:[...], error?}` |
| `connectedBssid(context): String` | `(Landroid/content/Context;)Ljava/lang/String;` | Reads `WifiManager.connectionInfo.bssid`; returns empty if unavailable or permission missing |

Scan result JSON fields: `ssid`, `bssid`, `signal_dbm`, `frequency_mhz`, `channel`, `encryption`, `is_connected`.

## Rust Side

### JavaVM capture

`src-tauri/src/lib.rs` exports `JNI_OnLoad`, which stores the `JavaVM` pointer via `openfing_core::network::wifi::set_android_java_vm(vm)`. Rust background threads attach using `JavaVM::attach_current_thread`.

### Global refs and JNI entry point

`WifiHelper.registerNative(activity)` calls the exported function:

```rust
#[no_mangle]
pub extern "system" fn Java_com_openfing_desktop_WifiHelper_nativeInit(
    mut env: jni::JNIEnv<'_>,
    class: jni::JClass<'_>,
    activity: jni::objects::JObject<'_>,
) { /* store GlobalRef(class), GlobalRef(activity) */ }
```

The JNI `scan` and `connectedBssid` calls use the stored class/activity refs instead of `FindClass` on a Rust-created thread, avoiding `ClassNotFoundException` due to Android class-loader differences.

### Public Rust helpers

- `network::wifi::scan_wifi(interface)` — on Android calls JNI `WifiHelper.scan`, caches the latest successful result, and returns `Vec<WifiNetwork>`.
- `network::wifi::connected_ap_bssid()` — on Android calls `connectedBssid`, falling back to a recent cached WiFi scan's connected network.
- `network::wifi::connected_ap_vendor()` — resolves BSSID OUI through `fingerprint::oui::lookup_vendor`.

## Release / R8 Requirements

The release Android build enables R8 minification. `src-tauri/gen/android/app/proguard-rules.pro` keeps the JNI-called classes and methods:

```proguard
-keep class com.openfing.desktop.WifiHelper { *; }
-keep class com.openfing.desktop.MainActivity { *; }
-keepclasseswithmembernames class * { native <methods>; }
```

Without these rules, JNI method lookup can fail in release builds (`NoSuchMethodError`).

## Permissions and Failure Modes

- Android 6+ requires location permission for WiFi scan results; Android 13+ also uses `NEARBY_WIFI_DEVICES`.
- `scan(context)` requests missing permissions through the Activity on the UI thread and returns a JSON error if still missing.
- `connectedBssid(context)` never prompts; it returns an empty string without permission.
- `WifiHelper.scan` uses `ContextCompat.registerReceiver(..., RECEIVER_NOT_EXPORTED)` for the scan-results broadcast and waits up to 3 seconds.

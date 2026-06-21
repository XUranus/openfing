---
sidebar_position: 4
title: Cross-Platform Strategy
description: How OpenFing shares a single Rust core across desktop (macOS, Windows, Linux) and mobile (iOS, Android).
---

import Mermaid from '@site/src/components/Mermaid';


# Cross-Platform Strategy

OpenFing runs on five operating systems (Linux, macOS, Windows, iOS, Android) while maintaining a single implementation of all scanning, analysis, and storage logic. The strategy is straightforward: **one Rust core, two UI shells, platform-specific code isolated to a single module**.

## Platform Abstraction Layers

<Mermaid chart={`graph TB
    subgraph "Application Layer"
        Desktop["Desktop App<br/>(Tauri v2)"]
        Mobile["Mobile App<br/>(Flutter 3)"]
    end

    subgraph "Integration Layer"
        TauriBridge["Tauri Commands<br/>invoke() → Rust functions"]
        FFIBridge["C-ABI FFI<br/>extern 'C' → JSON strings"]
    end

    subgraph "Rust Core (openfing-core)"
        Logic["Business Logic<br/>(scanner, fingerprint,<br/>network, storage)"]
        Platform["platform::mod.rs<br/>get_interfaces()"]
        PlatformLinux["platform::linux.rs<br/>/proc/net/route"]
        PlatformMacOS["platform::macos.rs<br/>netstat -nr"]
        PlatformWindows["platform::windows.rs<br/>ipconfig /all"]
    end

    subgraph "System Dependencies"
        Pnet["pnet<br/>(raw packets)"]
        SurgePing["surge-ping<br/>(ICMP)"]
        SQLite["rusqlite<br/>(bundled SQLite)"]
        SocketAPI["OS Socket API<br/>(libc)"]
    end

    Desktop --> TauriBridge
    Mobile --> FFIBridge
    TauriBridge --> Logic
    FFIBridge --> Logic
    Logic --> Platform
    Platform --> PlatformLinux
    Platform --> PlatformMacOS
    Platform --> PlatformWindows
    Logic --> Pnet
    Logic --> SurgePing
    Logic --> SQLite
    PlatformLinux --> SocketAPI
    PlatformMacOS --> SocketAPI
    PlatformWindows --> SocketAPI`} />

## How the Rust Core Is Shared

The `openfing-core` crate is designed to compile on every target without modification. It achieves this through two mechanisms:

### 1. Conditional compilation for platform-specific code

The `platform/` module uses `#[cfg(target_os = "...")]` to include only the relevant implementation:

```rust
// crates/openfing-core/src/platform/mod.rs

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;
```

The shared `get_interfaces()` function uses `pnet::datalink::interfaces()` (which works cross-platform) and then calls the platform-specific gateway detection:

```rust
pub fn get_interfaces() -> Result<Vec<NetworkInterface>> {
    // pnet works on all platforms
    for iface in pnet::datalink::interfaces() { ... }

    // Platform-specific gateway detection
    #[cfg(target_os = "linux")]
    { linux::get_gateways() }

    #[cfg(target_os = "macos")]
    { macos::get_gateways() }

    #[cfg(target_os = "windows")]
    { windows::get_default_gateway() }
}
```

### 2. Dependencies that abstract OS differences

| Dependency | What it abstracts | Linux | macOS | Windows |
|-----------|-------------------|-------|-------|---------|
| `pnet` | Raw packet I/O, interface enumeration | AF_PACKET | BPF | Npcap/WinPcap |
| `surge-ping` | ICMP echo | SOCK_RAW + IPPROTO_ICMP | SOCK_DGRAM + IPPROTO_ICMP | SOCK_RAW + IPPROTO_ICMP |
| `rusqlite` | SQLite (bundled) | Compiled from C source | Compiled from C source | Compiled from C source |
| `libc` | System calls | Linux syscalls | Darwin syscalls | Windows CRT |
| `trust-dns-resolver` | DNS resolution | /etc/resolv.conf | /etc/resolv.conf | Registry DNS settings |

## Platform-Specific Code

### Linux (`platform/linux.rs`)

- **Gateway detection**: Parses `/proc/net/route` to extract the default gateway IP for each interface.
- **Raw sockets**: Uses `AF_PACKET` sockets for ARP packet construction via `pnet`.
- **Permissions**: Requires `CAP_NET_RAW` capability or root. The desktop app detects this via `check_scan_permissions` and offers an elevation prompt.

### macOS (`platform/macos.rs`)

- **Gateway detection**: Runs `netstat -nr | grep default` and parses the output.
- **Raw sockets**: Uses BPF (Berkeley Packet Filter) for ARP via `pnet`. ICMP uses `SOCK_DGRAM` (not `SOCK_RAW`) since macOS allows unprivileged ICMP to localhost.
- **Permissions**: Requires root for ARP scans. The app uses `osascript` to prompt for admin credentials.

### Windows (`platform/windows.rs`)

- **Gateway detection**: Runs `ipconfig /all` and parses the "Default Gateway" line.
- **Raw sockets**: Requires Npcap (or WinPcap) installed for ARP packet capture via `pnet`.
- **Permissions**: Requires Administrator privileges. The app uses `ShellExecuteW` with `runas` verb for UAC elevation.

## Desktop: Tauri v2

Tauri provides the desktop shell for macOS, Windows, and Linux. It uses the operating system's native webview (WebKit on macOS, WebView2 on Windows, WebKitGTK on Linux) rather than bundling a browser engine.

<Mermaid chart={`graph LR
    subgraph "Tauri Architecture"
        Frontend["React + TypeScript<br/>(bundled as static assets)"]
        WebView["OS Native Webview<br/>(WebKit / WebView2 / WebKitGTK)"]
        Backend["Tauri Rust Backend<br/>(40+ commands)"]
    end

    Frontend -->|"__TAURI__.core.invoke()"| WebView
    WebView -->|"JSON IPC"| Backend
    Backend -->|"event.emit()"| WebView
    WebView -->|"event.listen()"| Frontend`} />

**How Tauri commands work:**

1. The frontend calls `invoke('command_name', { arg1: value1, ... })`.
2. Tauri serializes the arguments as JSON and passes them to the Rust handler.
3. The handler (annotated with `#[tauri::command]`) deserializes the arguments, calls into `openfing-core`, and returns a `Result<T, E>`.
4. Tauri serializes the result as JSON and sends it back to the frontend.

Example command registration from `main.rs`:

```rust
.invoke_handler(tauri::generate_handler![
    scanner::scan_network,
    scanner::scan_host,
    network::speed_test,
    network::traceroute,
    settings::get_settings,
    settings::save_settings,
    // ... 35+ more commands
])
```

**Background services started during `setup()`:**

- Background network monitor (tokio task)
- HTTP RPC server (dedicated thread + tokio runtime)
- System tray icon with context menu

## Mobile: Flutter 3

The Flutter app provides a native mobile experience on iOS and Android. It uses `dart:ffi` to call directly into the Rust core — no platform channels or method channels required.

### FFI Bridge Design

<Mermaid chart={`sequenceDiagram
    participant Dart as Dart<br/>(ScannerService)
    participant Bridge as NativeBridge<br/>(dart:ffi)
    participant FFI as openfing-ffi<br/>(Rust cdylib)
    participant Core as openfing-core<br/>(Rust library)

    Dart->>Bridge: scan(interfaceJson)
    Bridge->>Bridge: interfaceJson.toNativeUtf8()
    Bridge->>FFI: openfing_scan(c_char_ptr)
    FFI->>Core: Scanner::new(interface).full_scan()
    Core->>Core: ARP + ICMP + DNS + mDNS
    Core-->>FFI: Result<Vec<Device>>
    FFI->>FFI: serde_json::to_string(&devices)
    FFI->>FFI: CString::new(json).into_raw()
    FFI-->>Bridge: *mut c_char
    Bridge->>Bridge: ptr.toDartString()
    Bridge->>FFI: openfing_free_string(ptr)
    Bridge-->>Dart: jsonString
    Dart->>Dart: jsonDecode → List<Device>`} />

**The FFI surface is intentionally minimal.** Every function follows the same pattern:

```rust
// Rust side (openfing-ffi/src/lib.rs)
#[no_mangle]
pub extern "C" fn openfing_scan(interface_json: *const c_char) -> *mut c_char {
    // 1. Parse C string → Rust &str
    // 2. Deserialize JSON → Rust struct
    // 3. Call core function
    // 4. Serialize result → JSON
    // 5. Return as C string (caller must free)
}
```

```dart
// Dart side (bridge/native_bridge.dart)
String? scan(String interfaceJson) {
    final input = interfaceJson.toNativeUtf8();
    try {
        final ptr = _scan(input);       // Call Rust
        return _readAndFree(ptr);       // Read JSON + free
    } finally {
        calloc.free(input);             // Free input
    }
}
```

**Key design decisions:**

- **JSON over FFI**: Rather than marshalling complex structs across the FFI boundary, all data is serialized as JSON strings. This eliminates alignment issues, pointer management, and version skew between Rust and Dart struct layouts.
- **Background isolates**: Heavy operations (scan, speed test) are wrapped in `compute()` which runs them on a separate Dart isolate, preventing the main UI thread from blocking.
- **Singleton bridge**: `NativeBridge.instance` loads the dynamic library once and reuses it for all calls.
- **Memory management**: Rust allocates strings with `CString::into_raw()`, Dart reads them with `toDartString()`, then frees them with `openfing_free_string()`. This follows the standard C FFI ownership convention.

### Library Loading Per Platform

```dart
DynamicLibrary _loadLibrary() {
    if (Platform.isAndroid) return DynamicLibrary.open('libopenfing_ffi.so');
    if (Platform.isIOS) return DynamicLibrary.open('openfing_ffi.framework/openfing_ffi');
    if (Platform.isLinux) return DynamicLibrary.open('libopenfing_ffi.so');
    if (Platform.isMacOS) return DynamicLibrary.open('libopenfing_ffi.dylib');
    if (Platform.isWindows) return DynamicLibrary.open('openfing_ffi.dll');
    throw UnsupportedError('Platform ${Platform.operatingSystem} not supported');
}
```

| Platform | Library Format | Linking | Notes |
|----------|---------------|---------|-------|
| Android | `libopenfing_ffi.so` | Dynamic | Loaded from app's `jniLibs` directory |
| iOS | `openfing_ffi.framework` | Static | Framework embedded in the app bundle |
| Linux | `libopenfing_ffi.so` | Dynamic | Used during desktop development |
| macOS | `libopenfing_ffi.dylib` | Dynamic | Used during desktop development |
| Windows | `openfing_ffi.dll` | Dynamic | Used during desktop development |

### iOS-Specific Considerations

iOS requires static linking for Rust libraries. The `crate-type = ["staticlib"]` in `openfing-ffi/Cargo.toml` produces a `.a` archive that gets wrapped into a `.framework` by the Xcode build system. The `flutter_rust_bridge` codegen tool handles the framework packaging.

### Android-Specific Considerations

Android uses the NDK to compile `openfing-ffi` as a `.so` file for each target architecture (`arm64-v8a`, `armeabi-v7a`, `x86_64`). The resulting `.so` files are placed in `app/src/main/jniLibs/<abi>/` and loaded by Dart's `DynamicLibrary.open`.

## Raw Socket Differences Per OS

The scanner uses raw sockets for ARP discovery and ICMP probing. Each OS handles these differently:

| Operation | Linux | macOS | Windows |
|-----------|-------|-------|---------|
| **ARP send** | `AF_PACKET` + `SOCK_RAW` | BPF device (`/dev/bpfN`) | Npcap via `pnet` |
| **ARP receive** | `AF_PACKET` socket | BPF read | Npcap capture |
| **ICMP send** | `SOCK_RAW` + `IPPROTO_ICMP` | `SOCK_DGRAM` + `IPPROTO_ICMP` | `SOCK_RAW` + `IPPROTO_ICMP` |
| **ICMP receive** | `recvfrom()` on raw socket | `recvfrom()` on dgram socket | `recvfrom()` on raw socket |
| **Privilege needed** | `CAP_NET_RAW` or root | Root (ARP), unprivileged (ICMP to localhost) | Administrator or Npcap service |
| **Traceroute** | `SOCK_DGRAM` + `IPPROTO_UDP` with TTL | `SOCK_DGRAM` + `IPPROTO_UDP` with TTL | `SOCK_RAW` + `IPPROTO_ICMP` |

The `pnet` crate abstracts most of these differences for ARP operations. For ICMP, `surge-ping` handles the OS-specific socket setup. The `libc` crate is used directly only for traceroute raw socket operations where `setsockopt(IP_TTL)` is needed.

## Build Matrix

<Mermaid chart={`graph TB
    subgraph "Build Targets"
        direction LR
        Linux_x86["Linux x86_64<br/>cargo build"]
        Linux_arm["Linux aarch64<br/>cross build"]
        MacOS_arm["macOS aarch64<br/>cargo build"]
        MacOS_x86["macOS x86_64<br/>cargo build"]
        Windows_x86["Windows x86_64<br/>cargo build"]
        Android_arm64["Android arm64<br/>NDK cross-compile"]
        Android_arm32["Android armv7<br/>NDK cross-compile"]
        iOS_arm64["iOS arm64<br/>Xcode build"]
    end

    Core["openfing-core"] --> Linux_x86
    Core --> Linux_arm
    Core --> MacOS_arm
    Core --> MacOS_x86
    Core --> Windows_x86
    Core --> Android_arm64
    Core --> Android_arm32
    Core --> iOS_arm64

    FFI["openfing-ffi"] --> Android_arm64
    FFI --> Android_arm32
    FFI --> iOS_arm64

    Desktop["openfing-desktop"] --> Linux_x86
    Desktop --> Linux_arm
    Desktop --> MacOS_arm
    Desktop --> MacOS_x86
    Desktop --> Windows_x86`} />

**Desktop targets** compile `openfing-core` + `openfing-desktop` (Tauri backend). The React frontend is bundled as static assets during the Tauri build.

**Mobile targets** compile `openfing-core` + `openfing-ffi` into a shared library. The Flutter app bundles this library and loads it at runtime via `dart:ffi`.

---
sidebar_position: 2
title: FFI Bridge
description: How the Flutter app communicates with the Rust core via dart:ffi and the C-ABI exports from openfing-ffi.
---

import Mermaid from '@site/src/components/Mermaid';


# FFI Bridge

The OpenFing mobile app communicates with the Rust core library through a **hand-written FFI bridge** using `dart:ffi`. The `openfing-ffi` crate exports C-ABI functions, and the `NativeBridge` Dart class loads and calls them directly via `DynamicLibrary.lookupFunction`.

## How It Works

<Mermaid chart={`sequenceDiagram
    participant UI as Flutter UI
    participant SP as ScanProvider
    participant SS as ScannerService
    participant Compute as Background Isolate
    participant NB as NativeBridge
    participant Rust as openfing-ffi (Rust)

    UI->>SP: startScan()
    SP->>SS: scanNetwork()
    SS->>Compute: compute(_scanSync, json)
    Compute->>NB: NativeBridge.instance.scan(json)
    NB->>NB: toNativeUtf8(json)
    NB->>Rust: openfing_scan(ptr)
    Rust->>Rust: Scanner::new().full_scan()
    Rust-->>NB: *mut c_char (JSON)
    NB->>NB: toDartString() + free_string()
    NB-->>Compute: String? (JSON)
    Compute-->>SS: String?
    SS->>SS: jsonDecode -> List<Device>
    SS-->>SP: List<Device>
    SP->>UI: notifyListeners()`} />

## C-ABI Exports

The `openfing-ffi` crate (`crates/openfing-ffi/`) is compiled as both a `cdylib` (dynamic library) and `staticlib` (static library). It exports the following C functions:

| C Function | Parameters | Return | Description |
|------------|-----------|--------|-------------|
| `openfing_init` | none | `void` | Initializes the Rust logging/tracing subscriber. Call once at app startup. |
| `openfing_get_interfaces` | none | `*mut c_char` | Returns a JSON array of `NetworkInterface` objects. Returns null pointer on error. |
| `openfing_scan` | `interface_json: *const c_char` | `*mut c_char` | Runs a full ARP scan + port scan + fingerprinting on the given interface. Returns a JSON array of `Device` objects. |
| `openfing_scan_host` | `interface_json: *const c_char, ip: *const c_char` | `*mut c_char` | Scans a single host by IP address. Returns a JSON `Device` object. |
| `openfing_speed_test` | none | `*mut c_char` | Runs a download/upload speed test. Returns a JSON `SpeedTestResult` object. |
| `openfing_free_string` | `s: *mut c_char` | `void` | Frees a Rust-allocated string. Must be called for every non-null string returned by other functions. |
| `openfing_db_open` | `path: *const c_char` | `*mut Database` | Opens a SQLite database at the given path. Returns an opaque pointer. |
| `openfing_db_close` | `db: *mut Database` | `void` | Closes a database handle and frees its memory. |

### Rust Implementation

Each C function wraps the corresponding `openfing-core` functionality:

```rust
// crates/openfing-ffi/src/lib.rs (simplified)

static RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Runtime::new().expect("Failed to create tokio runtime")
});

#[no_mangle]
pub extern "C" fn openfing_scan(interface_json: *const c_char) -> *mut c_char {
    let json_str = unsafe { CStr::from_ptr(interface_json) }
        .to_str().unwrap_or("{}");
    let interface: NetworkInterface = serde_json::from_str(json_str).unwrap();

    let result = RUNTIME.block_on(async {
        let mut scanner = Scanner::new(interface);
        let mut devices = scanner.full_scan().await.unwrap_or_default();
        fingerprint::fingerprint_all(&mut devices);
        serde_json::to_string(&devices).unwrap()
    });

    CString::new(result).unwrap().into_raw()
}
```

Key points:

- A **global `tokio::runtime::Runtime`** is created lazily and reused for all async calls.
- `RUNTIME.block_on()` bridges synchronous FFI calls to the async Rust core.
- Complex types cross the boundary as **JSON strings** (`*mut c_char`).
- Error states return a **null pointer** (`ptr::null_mut()`).

## Dart-Side Bridge (NativeBridge)

The `NativeBridge` class in `apps/mobile/lib/bridge/native_bridge.dart` is a **singleton** that loads the shared library and binds each C function.

### Library Loading

```dart
DynamicLibrary _loadLibrary() {
  if (Platform.isAndroid || Platform.isLinux) {
    return DynamicLibrary.open('libopenfing_ffi.so');
  } else if (Platform.isIOS) {
    return DynamicLibrary.open('openfing_ffi.framework/openfing_ffi');
  } else if (Platform.isMacOS) {
    return DynamicLibrary.open('libopenfing_ffi.dylib');
  } else if (Platform.isWindows) {
    return DynamicLibrary.open('openfing_ffi.dll');
  }
  throw UnsupportedError('Platform not supported');
}
```

### Function Binding

Each C function is bound using `lookupFunction` with explicit Dart and C type signatures:

```dart
// Binding openfing_scan
typedef _ScanNative = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _ScanDart = Pointer<Utf8> Function(Pointer<Utf8>);
final _ScanDart _scan = _lib.lookupFunction<_ScanNative, _ScanDart>('openfing_scan');
```

### Dart Wrapper Methods

The `NativeBridge` exposes Dart-friendly methods that handle string allocation and deallocation:

```dart
String? scan(String interfaceJson) {
  final input = interfaceJson.toNativeUtf8();
  try {
    final result = _scan(input);
    return _readAndFree(result);
  } finally {
    calloc.free(input);
  }
}

String? _readAndFree(Pointer<Utf8> ptr) {
  if (ptr == nullptr) return null;
  final str = ptr.toDartString();
  _freeString(ptr); // Calls openfing_free_string
  return str;
}
```

### Memory Management

Memory across the FFI boundary follows strict ownership rules:

| Direction | Allocation | Deallocation |
|-----------|-----------|--------------|
| Dart to Rust | `calloc.alloc<Uint8>()` via `toNativeUtf8()` | `calloc.free()` in Dart `finally` block |
| Rust to Dart | `CString::into_raw()` in Rust | `openfing_free_string()` called from Dart |

Every input string is allocated in Dart and freed in a `finally` block to prevent leaks even on exceptions. Every output string is read into a Dart `String` and then freed by calling `openfing_free_string`.

## Type Mapping Between Rust and Dart

All complex types cross the FFI boundary as JSON strings. The Dart side is responsible for encoding inputs and decoding outputs.

| Rust Type | FFI Type | Dart Type | JSON Format |
|-----------|----------|-----------|-------------|
| `NetworkInterface` | `*const c_char` | `String` (JSON) | `{"name":"eth0","ip":"192.168.1.1",...}` |
| `Vec<Device>` | `*mut c_char` | `String?` (JSON array) | `[{"ip":"192.168.1.1","mac":"AA:BB:CC:DD:EE:FF",...}]` |
| `Device` | `*mut c_char` | `String?` (JSON object) | `{"ip":"192.168.1.1","hostname":"my-pc",...}` |
| `SpeedTestResult` | `*mut c_char` | `String?` (JSON object) | `{"download_mbps":95.2,"upload_mbps":42.1,...}` |
| `Vec<NetworkInterface>` | `*mut c_char` | `String?` (JSON array) | `[{"name":"eth0","ip":"192.168.1.1",...}]` |
| `Database` | `*mut Database` | `Pointer<Database>` | Opaque pointer (not serialized) |
| `null` / error | `nullptr` | `null` | No JSON |

### Dart Models

Dart models in `apps/mobile/lib/models/device.dart` have `fromJson` factories that parse the JSON returned by Rust:

```dart
class Device {
  final String ip;
  final String? mac;
  final String? hostname;
  final String? vendor;
  final String deviceType;
  final String? osGuess;
  final List<Port> openPorts;
  final List<Service> services;
  final String status;
  final double? rttMs;
  final bool isGateway;
  final bool isLocal;

  factory Device.fromJson(Map<String, dynamic> json) {
    return Device(
      ip: json['ip'] as String,
      mac: json['mac'] as String?,
      hostname: json['hostname'] as String?,
      vendor: json['vendor'] as String?,
      deviceType: json['device_type'] as String? ?? 'Unknown',
      // ... remaining fields
    );
  }
}
```

All models are **immutable** (final fields only, no `toJson`) since data only flows from Rust to Dart.

## Async Handling Across the FFI Boundary

The C-ABI functions exported by Rust are **synchronous** (they use `RUNTIME.block_on()` internally). Calling them directly from Dart's UI thread would block the entire app.

### Background Isolates via compute()

`ScannerService` wraps every FFI call in Flutter's `compute()` function, which runs the call on a **separate Dart isolate**:

```dart
class ScannerService {
  Future<List<Device>> scanNetwork({String? interfaceJson}) async {
    final json = await compute(_scanSync, interfaceJson ?? '{}');
    if (json == null) throw Exception('Scan failed or returned null');
    final List<dynamic> parsed = jsonDecode(json);
    return parsed.map((e) => Device.fromJson(e)).toList();
  }

  // Must be static or top-level for compute()
  static String? _scanSync(String interfaceJson) {
    return NativeBridge.instance.scan(interfaceJson);
  }
}
```

### Why compute() Instead of Isolates

- `compute()` is a one-shot convenience that spawns an isolate, runs the function, returns the result, and kills the isolate.
- It requires the worker function to be a **top-level or static function** (no closures or instance methods).
- For the current use case (infrequent, long-running scans), this is sufficient.

### Call Flow Summary

```
UI Thread                Background Isolate           Rust
─────────                ──────────────────           ────
ScanProvider.startScan()
  |
  v
ScannerService.scanNetwork()
  |
  v
compute(_scanSync, json) ──> _scanSync()
                               |
                               v
                             NativeBridge.scan()
                               |
                               v
                             _scan(input_ptr) ──────> openfing_scan()
                                                        |
                                                        v
                                                      Scanner::full_scan()
                                                        |
                                                      fingerprint_all()
                               <────────────────────── return JSON ptr
                               |
                               v
                             _readAndFree(ptr)
                               |
                               v
                             return String?
  <─────────────────────────── return String?
  |
  v
jsonDecode -> List<Device>
  |
  v
ScanProvider.devices = result
notifyListeners() -> UI rebuilds
```

## Error Handling

Errors are handled at multiple levels:

| Level | Handling |
|-------|----------|
| **Rust** | Core functions return `Result`. FFI wrappers catch errors and return `ptr::null_mut()`. |
| **NativeBridge** | Null pointer checks return `null` from Dart wrapper methods. |
| **ScannerService** | Null returns throw `Exception('Scan failed')`. JSON parse errors propagate as `FormatException`. |
| **ScanProvider** | Exceptions are caught and stored in `error` field. `isScanning` is set to `false` in `finally`. |
| **UI** | Error banner displayed when `scanProvider.error != null`. Retry actions clear the error. |

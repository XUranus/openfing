---
sidebar_position: 1
title: Mobile App Overview
description: Flutter-based mobile app architecture, state management, pages, and build instructions.
---

import Mermaid from '@site/src/components/Mermaid';


# Mobile App Overview

The OpenFing mobile app is a **Flutter 3** application that provides network scanning, device discovery, speed testing, and settings management on Android and iOS. It connects to the Rust core through a hand-written FFI bridge using `dart:ffi`.

## Architecture

<Mermaid chart={`graph TB
    subgraph "Flutter App"
        Pages["Pages Layer<br/>Dashboard, Devices, DeviceDetail,<br/>SpeedTest, Settings"]
        Providers["State Management<br/>ScanProvider, SettingsProvider<br/>(ChangeNotifier + Provider)"]
        Services["Service Layer<br/>ScannerService<br/>(async wrappers)"]
        Bridge["FFI Bridge<br/>NativeBridge (singleton)<br/>dart:ffi + DynamicLibrary"]
    end

    subgraph "Rust Core (openfing-ffi)"
        FFI["C-ABI Exports<br/>openfing_init<br/>openfing_scan<br/>openfing_scan_host<br/>openfing_speed_test<br/>openfing_get_interfaces<br/>openfing_free_string"]
        Core["openfing-core<br/>Scanner, Fingerprint,<br/>Network, Storage"]
    end

    Pages -->|Consumer/Read| Providers
    Providers -->|delegates to| Services
    Services -->|compute() isolate| Bridge
    Bridge -->|JSON over C strings| FFI
    FFI --> Core`} />

## Provider Pattern

The app uses the **ChangeNotifier + Provider** pattern. Two providers are registered at the root via `MultiProvider` in `main.dart`:

### ScanProvider

Owns all scan-related state:

| Field | Type | Description |
|-------|------|-------------|
| `devices` | `List<Device>` | Discovered devices from the last scan |
| `isScanning` | `bool` | Whether a scan is currently in progress |
| `error` | `String?` | Last error message, if any |
| `lastScanTime` | `DateTime?` | Timestamp of the most recent scan |
| `interfaces` | `List<NetworkInterface>` | Available network interfaces |
| `selectedInterface` | `NetworkInterface?` | Currently selected interface for scanning |

Computed getters:

- `onlineDevices` -- devices with `status == 'Online'`
- `unknownDevices` -- devices with `status == 'Unknown'`
- `gateways` -- devices where `isGateway == true`

### SettingsProvider

Persists user preferences via `SharedPreferences`. Loaded before `runApp()` so settings are available immediately.

| Setting | Type | Default | Description |
|---------|------|---------|-------------|
| `theme` | `String` | `'dark'` | Theme mode: `system`, `light`, or `dark` |
| `scanTimeoutMs` | `int` | `3000` | Scan timeout in milliseconds |
| `portConcurrency` | `int` | `200` | Concurrent port scan threads |
| `autoScanOnStart` | `bool` | `false` | Auto-scan when app launches |
| `notifyNewDevices` | `bool` | `true` | Notify when new devices appear |

### Consumer Pattern

Pages consume providers using two approaches:

```dart
// Rebuild on every notifyListeners() call (inside build method)
Consumer<ScanProvider>(
  builder: (context, scan, child) {
    return Text('${scan.devices.length} devices');
  },
)

// One-shot read (inside callbacks or initState)
final scan = context.read<ScanProvider>();
scan.startScan();
```

## Pages

The app has five pages organized in a bottom navigation bar.

### Dashboard

`dashboard_page.dart` -- The home screen showing:

- **4 stat cards**: Total Devices, Online, Unknown, Gateways
- **Interface dropdown** (appears when multiple interfaces are detected)
- **Scan button** with loading indicator
- **Device preview list** showing up to 10 devices with status badges and type icons
- Error banner when scan fails

### Devices

`devices_page.dart` -- Full device inventory:

- Search bar filtering by IP, hostname, or vendor
- Complete device list with `CircleAvatar` icons
- RTT (round-trip time) display for each device
- Tap to navigate to device detail

### Device Detail

`device_detail_page.dart` -- Detailed view for a single device (accessed via `/devices/:ip`):

- Network info card (IP, MAC, vendor)
- Device info card (type, OS guess, status, gateway/local flags)
- Open Ports card (port number, protocol, state, service)
- Services card (name, port, version)
- Re-scans the host for fresh data on page load

### Speed Test

`speed_test_page.dart` -- Internet speed measurement:

- Large circular "Start" button with animated shadow during test
- 2x2 grid result cards: Download, Upload, Ping, Jitter
- Server name display
- Results persist in the database for history tracking

### Settings

`settings_page.dart` -- Configuration screen with sections:

- **Appearance**: Theme dropdown (System, Light, Dark)
- **Scanning**: Auto-scan toggle, scan timeout slider (1-15s), port concurrency slider (50-500)
- **Notifications**: New device notification toggle
- **About**: App version and links

## Material Design 3 Theming

The app uses Material Design 3 with a dark-first color scheme:

```dart
MaterialApp.router(
  routerConfig: _router,
  useMaterial3: true,
  theme: ThemeData(
    colorSchemeSeed: const Color(0xFF6366F1), // Indigo
    brightness: Brightness.dark,
    scaffoldBackgroundColor: const Color(0xFF0F0F14), // Near-black
  ),
)
```

The `Color(0xFF6366F1)` seed generates a full Material 3 color scheme with indigo as the primary color. The dark theme provides a modern look with high contrast for network data visualization.

:::note
The `SettingsProvider` persists a `theme` property, but the current `app.dart` does not read this value -- the theme is hardcoded dark. Theme switching is a planned feature.
:::

## Routing

The app uses `go_router` with `MaterialApp.router`. Routes are defined in `app.dart`:

| Route | Page | Navigation |
|-------|------|------------|
| `/` | DashboardPage | Bottom nav: Home |
| `/devices` | DevicesPage | Bottom nav: Devices |
| `/devices/:ip` | DeviceDetailPage | Push from device list |
| `/speed` | SpeedTestPage | Bottom nav: Speed |
| `/settings` | SettingsPage | Bottom nav: Settings |

All routes except `/devices/:ip` are wrapped in a `ShellRoute` that provides the `MainScaffold` with a `NavigationBar` (4 destinations). The device detail page is pushed on top via `context.push()`.

## Connecting to Rust via FFI

The bridge layer (`NativeBridge`) is a singleton that loads the Rust shared library and binds 6 C functions via `dart:ffi`. All data crosses the FFI boundary as JSON strings.

`ScannerService` wraps each bridge call in `Flutter's compute()` function, which runs the blocking FFI call on a **background isolate** to keep the UI responsive:

```dart
Future<List<Device>> scanNetwork({String? interfaceJson}) async {
  final json = await compute(_scanSync, interfaceJson ?? '{}');
  if (json == null) throw Exception('Scan failed');
  final List<dynamic> parsed = jsonDecode(json);
  return parsed.map((e) => Device.fromJson(e)).toList();
}

// Must be a top-level or static function for compute()
static String? _scanSync(String interfaceJson) {
  return NativeBridge.instance.scan(interfaceJson);
}
```

For full details on the FFI bridge, see [FFI Bridge](./ffi-bridge.md).

## Build Instructions

### Prerequisites

- Flutter 3.2+ with Dart SDK >= 3.2.0
- Rust toolchain (for building the FFI library)
- Android Studio (for Android builds) or Xcode (for iOS builds)

### Dependencies

```yaml
dependencies:
  flutter_rust_bridge: ^2.0.0
  ffi: ^2.1.0
  provider: ^6.1.0
  go_router: ^14.0.0
  shared_preferences: ^2.2.0
```

### Building the Rust FFI Library

The Rust shared library must be compiled before running the Flutter app:

```bash
# Build for Android (requires Android NDK)
cd crates/openfing-ffi
cargo ndk -t arm64-v8a -o ../../apps/mobile/android/app/src/main/jniLibs build --release

# Build for iOS (requires Xcode)
cargo build --release --target aarch64-apple-ios
```

### Running the App

```bash
cd apps/mobile

# Install dependencies
flutter pub get

# Run on connected device or emulator
flutter run

# Build release APK
flutter build apk --release

# Build release iOS app
flutter build ios --release
```

### Platform-Specific Library Names

| Platform | Library File |
|----------|-------------|
| Android | `libopenfing_ffi.so` |
| iOS | `openfing_ffi.framework/openfing_ffi` |
| Linux | `libopenfing_ffi.so` |
| macOS | `libopenfing_ffi.dylib` |
| Windows | `openfing_ffi.dll` |

The `NativeBridge` loads the correct library based on the platform at runtime using `DynamicLibrary.open()`.

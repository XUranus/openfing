---
sidebar_position: 2
title: Tauri IPC Bridge
---

import Mermaid from '@site/src/components/Mermaid';


# Tauri IPC Bridge

The Tauri IPC (Inter-Process Communication) bridge is the communication layer between the React frontend and the Rust backend. Every scan, query, and configuration change flows through this bridge.

## How Tauri IPC Works

Tauri uses a command-based IPC model. The frontend calls `invoke()` with a command name and arguments. Tauri serializes the arguments as JSON, passes them to the registered Rust handler, and returns the serialized result.

<Mermaid chart={`sequenceDiagram
    participant UI as React Frontend
    participant IPC as Tauri IPC
    participant CMD as Rust Command
    participant STATE as ScannerState
    participant CORE as openfing-core

    UI->>IPC: invoke("scan_network", { interface })
    IPC->>CMD: deserialize args, call handler
    CMD->>STATE: lock last_results
    CMD->>CORE: full_scan(interface, config)
    CORE-->>CMD: Vec<Device>
    CMD->>CORE: fingerprint_all(devices)
    CORE-->>CMD: Vec<Device> (enriched)
    CMD->>STATE: store results, save to DB
    CMD-->>IPC: Ok(devices) serialized as JSON
    IPC-->>UI: Promise<Device[]>`} />

This is fundamentally different from Electron's model where the renderer process has direct access to Node.js. In Tauri, the frontend is sandboxed and can only access backend functionality through explicitly registered commands.

## Command Registration

All commands are registered in `main.rs` via Tauri's `invoke_handler` macro. The application registers 37 commands organized by module:

```rust
// src-tauri/src/main.rs
.invoke_handler(tauri::generate_handler![
    // scanner module (28 commands)
    commands::scanner::check_scan_permissions,
    commands::scanner::request_elevation,
    commands::scanner::get_interfaces,
    commands::scanner::scan_network,
    commands::scanner::scan_host,
    commands::scanner::scan_custom_ports,
    commands::scanner::get_security_findings,
    commands::scanner::get_router_vulns,
    commands::scanner::scan_udp_ports,
    commands::scanner::get_scan_history,
    commands::scanner::get_monitor_events,
    commands::scanner::get_scan_progress,
    commands::scanner::get_timeline,
    commands::scanner::get_camera_findings,
    commands::scanner::get_speed_history,
    commands::scanner::get_presence_history,
    commands::scanner::get_all_presence,
    commands::scanner::block_device,
    commands::scanner::unblock_device,
    commands::scanner::get_blocked_devices,
    commands::scanner::add_schedule_rule,
    commands::scanner::remove_schedule_rule,
    commands::scanner::get_schedule_rules,
    commands::scanner::run_isp_benchmark,
    commands::scanner::get_isp_history,
    commands::scanner::get_bandwidth_stats,
    commands::scanner::get_network_report,
    commands::scanner::get_network_insights,
    commands::scanner::get_networks,
    commands::scanner::scan_interface,
    // network module (7 commands)
    commands::network::speed_test,
    commands::network::get_network_info,
    commands::network::wake_on_lan,
    commands::network::dns_benchmark,
    commands::network::traceroute,
    commands::network::network_health_check,
    commands::network::send_test_notification,
    // settings module (2 commands)
    commands::settings::get_settings,
    commands::settings::save_settings,
])
```

Every `#[tauri::command]` function must be listed here. If a command is missing from this list, `invoke()` on the frontend will fail with a "command not found" error.

## ScannerState: Shared Application State

The `ScannerState` struct is the central state container shared across all Tauri commands. It is created once during app initialization and managed by Tauri's dependency injection system:

```rust
pub struct ScannerState {
    pub last_results:    Arc<Mutex<Vec<Device>>>,
    pub networks:        Arc<Mutex<HashMap<String, NetworkResult>>>,
    pub db:              Arc<Mutex<Option<Database>>>,
    pub monitor_events:  Arc<Mutex<Vec<MonitorEvent>>>,
    pub settings_dir:    Arc<Mutex<PathBuf>>,
    pub scan_progress:   Arc<Mutex<Option<ScanProgress>>>,
    pub blocker:         Arc<Mutex<Option<ArpBlocker>>>,
}
```

| Field | Type | Purpose |
|-------|------|---------|
| `last_results` | `Arc<Mutex<Vec<Device>>>` | Most recent scan results across all interfaces |
| `networks` | `Arc<Mutex<HashMap<String, NetworkResult>>>` | Per-interface scan results keyed by interface name |
| `db` | `Arc<Mutex<Option<Database>>>` | SQLite database connection (may be `None` if init failed) |
| `monitor_events` | `Arc<Mutex<Vec<MonitorEvent>>>` | Pending events from the background monitor (drained by frontend polling) |
| `settings_dir` | `Arc<Mutex<PathBuf>>` | Path to `~/.config/openfing/` directory |
| `scan_progress` | `Arc<Mutex<Option<ScanProgress>>>` | Current scan progress (phase, count, message) or `None` |
| `blocker` | `Arc<Mutex<Option<ArpBlocker>>>` | ARP spoofing engine for device blocking |

Commands access state via Tauri's `State` extractor:

```rust
#[tauri::command]
async fn scan_network(
    interface: NetworkInterface,
    state: State<'_, ScannerState>,   // injected by Tauri
) -> Result<Vec<Device>, String> {
    let devices = scan_network_inner(interface, &state).await?;
    Ok(devices)
}
```

### Thread Safety

All fields use `Arc<Mutex<...>>` because Tauri commands may execute concurrently on different threads. Commands that need data from multiple locks follow a strict discipline: they clone data from the first lock, release it, then acquire the second lock. This prevents deadlocks that could occur from holding two locks simultaneously.

## How the Frontend Calls Commands

The frontend imports `invoke` from `@tauri-apps/api/core` and calls it with the command name and a plain object of arguments:

```typescript
import { invoke } from '@tauri-apps/api/core';
import { Device, NetworkInterface } from '../types';

// Simple command with no arguments
const interfaces = await invoke<NetworkInterface[]>('get_interfaces');

// Command with arguments
const devices = await invoke<Device[]>('scan_network', {
  interface: selectedInterface,
});

// Command with optional arguments
const history = await invoke<ScanHistoryEntry[]>('get_scan_history', {
  limit: 50,
});
```

The `invoke` function returns a `Promise`. Tauri automatically deserializes the Rust return value into a JavaScript object with the same field names.

### The ScanContext Pattern

Rather than calling `invoke` from every component, the application centralizes IPC calls in `ScanContext`. This React Context provides a `useScan()` hook that exposes state and actions:

```typescript
// context/ScanContext.tsx (simplified)
interface ScanState {
  devices: Device[];
  interfaces: NetworkInterface[];
  selectedInterface: NetworkInterface | null;
  scanning: boolean;
  error: string | null;
  lastScanTime: Date | null;
  hasPermission: boolean;
  needsElevation: boolean;
  notifications: Notification[];
}

// Actions provided by the context
loadInterfaces()    // -> invoke("get_interfaces")
startScan()         // -> invoke("scan_network", ...) + progress polling
scanHost(ip)        // -> invoke("scan_host", ...)
checkPermissions()  // -> invoke("check_scan_permissions")
requestElevation()  // -> invoke("request_elevation")
```

The context also runs a 30-second polling loop that calls `invoke("get_monitor_events")` to pick up background monitor events (new devices, offline devices, latency spikes) and converts them into UI notifications.

## Error Handling

Tauri commands return `Result<T, String>` on the Rust side. When a command returns `Err(message)`, the `invoke()` Promise on the frontend rejects with that error string.

```rust
// Rust side
#[tauri::command]
async fn scan_network(...) -> Result<Vec<Device>, String> {
    if !has_raw_socket_permission() {
        return Err("Permission denied: raw socket access required".into());
    }
    // ...
    Ok(devices)
}
```

```typescript
// TypeScript side
try {
  const devices = await invoke<Device[]>('scan_network', {
    interface: selectedInterface,
  });
  setDevices(devices);
} catch (error) {
  // error is the String from Rust's Err(...)
  if (typeof error === 'string' && error.includes('Permission denied')) {
    setNeedsElevation(true);
  }
  setError(error as string);
}
```

The `ScanContext` handles errors uniformly: it sets the `error` state, which components display in a dismissible banner. Permission-related errors trigger the elevation prompt UI.

## Command Flow Example: Scan to Fingerprint

Here is the complete flow when a user clicks "Scan Network" on the Dashboard:

<Mermaid chart={`sequenceDiagram
    actor User
    participant Dash as Dashboard
    participant Ctx as ScanContext
    participant IPC as Tauri IPC
    participant Cmd as scan_network
    participant Engine as ScannerEngine
    participant FP as fingerprint_all
    participant DB as SQLite

    User->>Dash: Click "Scan Network"
    Dash->>Ctx: startScan()
    Ctx->>IPC: invoke("scan_network", { interface })

    Note over Ctx: Start 500ms progress polling
    loop Every 500ms
        Ctx->>IPC: invoke("get_scan_progress")
        IPC-->>Ctx: { phase, discovered, message }
        Ctx->>Dash: Update UI with progress
    end

    IPC->>Cmd: deserialize, inject state
    Cmd->>Engine: full_scan(interface, config)
    Note over Engine: ARP scan: send ARP requests<br/>to all IPs in subnet
    Engine-->>Cmd: Vec<Device> (raw)

    Cmd->>FP: fingerprint_all(devices)
    Note over FP: OUI MAC lookup, hostname resolution,<br/>device type detection, OS guess
    FP-->>Cmd: Vec<Device> (enriched)

    Cmd->>DB: save devices + scan record
    Cmd-->>IPC: Ok(devices)
    IPC-->>Ctx: devices

    Ctx->>Dash: setDevices(devices), setScanning(false)
    Dash->>User: Display discovered devices`} />

### Progress Tracking

During a scan, the `ScanProgress` struct is updated on the Rust side:

```rust
pub struct ScanProgress {
    pub phase: String,        // e.g., "scanning", "fingerprinting"
    pub discovered: usize,    // number of devices found so far
    pub message: String,      // human-readable status
}
```

The frontend polls this every 500ms via `invoke("get_scan_progress")` and displays it in the UI. The progress is cleared when the scan completes.

## Type Mapping Between Rust and TypeScript

Tauri serializes Rust structs to JSON using `serde`. Field names are preserved as-is. The TypeScript `types.ts` file defines matching interfaces:

```rust
// Rust (openfing-core)
#[derive(Serialize, Deserialize, Clone)]
pub struct Device {
    pub ip: IpAddr,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub device_type: Option<String>,
    pub os_guess: Option<String>,
    pub open_ports: Vec<Port>,
    pub services: Vec<Service>,
    pub status: String,
    pub rtt_ms: Option<f64>,
    pub is_gateway: bool,
    pub is_local: bool,
}
```

```typescript
// TypeScript (types.ts)
export interface Device {
  ip: string;
  mac: string | null;
  hostname: string | null;
  vendor: string | null;
  device_type: string | null;
  os_guess: string | null;
  open_ports: Port[];
  services: Service[];
  status: string;
  rtt_ms: number | null;
  is_gateway: boolean;
  is_local: boolean;
}
```

Key mapping rules:
- `IpAddr` maps to `string`
- `Option<T>` maps to `T | null`
- `Vec<T>` maps to `T[]`
- `HashMap<K, V>` maps to `Record<K, V>`
- `u64`, `i64`, `f64` all map to `number`

---
sidebar_position: 2
title: Tauri Commands
description: Reference for all Tauri IPC commands available from the desktop frontend.
---

# Tauri Commands

The OpenFing desktop app exposes **39 Tauri IPC commands** that the React frontend calls via `invoke()`. These commands are the primary interface between the frontend and the Rust backend when running as a Tauri desktop application.

## Calling Commands from the Frontend

Commands are invoked from TypeScript using Tauri's `invoke` function:

```typescript
import { invoke } from '@tauri-apps/api/core';

// Simple command with no parameters
const interfaces = await invoke<NetworkInterface[]>('get_interfaces');

// Command with parameters
const devices = await invoke<Device[]>('scan_network', {
  interface: selectedInterface
});

// Command with optional parameters
const history = await invoke<SpeedTestEntry[]>('get_speed_history', {
  limit: 10
});
```

### Parameter Passing

Parameters are passed as a flat object. Each key must match the Rust function parameter name exactly:

```typescript
// Rust: fn add_schedule_rule(state, device_ip, block_start_hour, block_end_hour, days_of_week)
await invoke('add_schedule_rule', {
  deviceIp: '192.168.1.50',
  blockStartHour: 22,
  blockEndHour: 7,
  daysOfWeek: 'Mon,Tue,Wed,Thu,Fri'
});
```

:::note
Tauri automatically converts between `snake_case` (Rust) and `camelCase` (JavaScript) for parameter names. Use `camelCase` in TypeScript.
:::

### Error Handling

All commands return `Result<T, String>` from Rust. On the frontend, errors are thrown as exceptions:

```typescript
try {
  const result = await invoke<SpeedTestResult>('speed_test');
  console.log(result.download_mbps);
} catch (error) {
  console.error('Speed test failed:', error);
}
```

## Command Categories

### Scanner Commands (30)

Located in `apps/desktop/src-tauri/src/commands/scanner.rs`.

#### Permissions

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `check_scan_permissions` | none | `PermissionStatus` | Checks if the app has raw socket permissions (CAP_NET_RAW on Linux). |
| `request_elevation` | none | `ElevationResult` | Requests elevated permissions via polkit. May require app restart. |
| `get_interfaces` | none | `NetworkInterface[]` | Returns all available network interfaces. |

```typescript
const perm = await invoke<PermissionStatus>('check_scan_permissions');
// { has_permission: true, needs_elevation: false }

const elev = await invoke<ElevationResult>('request_elevation');
// { success: true, needs_restart: false }

const interfaces = await invoke<NetworkInterface[]>('get_interfaces');
```

#### Scanning

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `scan_network` | `{ interface: NetworkInterface }` | `Device[]` | Full ARP scan + port scan + fingerprinting on the given interface. |
| `scan_host` | `{ interface: NetworkInterface, ip: string }` | `Device` | Scans a single host by IP. Applies fingerprinting. |
| `scan_custom_ports` | `{ interface: NetworkInterface, ip: string, ports: number[] }` | `Port[]` | Scans specific ports on a host. |
| `scan_udp_ports` | `{ ip: string }` | `Port[]` | Scans common UDP ports on a given IP. |
| `scan_interface` | `{ interface: NetworkInterface }` | `Device[]` | Scans a specific interface and adds it to monitored networks. |
| `get_scan_progress` | none | `ScanProgress?` | Returns current scan progress, or null if no scan is running. |
| `get_scan_history` | `{ limit?: number }` | `ScanHistoryEntry[]` | Returns scan history from the database. Default limit: 50. |
| `get_monitor_events` | none | `MonitorEvent[]` | Returns and drains accumulated monitor events (new/offline/online). |

```typescript
// Full network scan
const devices = await invoke<Device[]>('scan_network', {
  interface: { name: 'eth0', ip: '192.168.1.100', netmask: '255.255.255.0', ... }
});

// Scan a single host
const device = await invoke<Device>('scan_host', {
  interface: selectedInterface,
  ip: '192.168.1.42'
});

// Scan specific ports
const ports = await invoke<Port[]>('scan_custom_ports', {
  interface: selectedInterface,
  ip: '192.168.1.42',
  ports: [22, 80, 443, 8080]
});

// Poll scan progress
const progress = await invoke<ScanProgress | null>('get_scan_progress');
if (progress) {
  console.log(`${progress.phase}: ${progress.discovered} devices found`);
}
```

#### Security & Analysis

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `get_security_findings` | none | `[IpAddr, SecurityFinding[]][]` | Analyzes last scan results for security issues. |
| `get_router_vulns` | none | `[IpAddr, RouterVulnFinding[]][]` | Analyzes last scan for router vulnerabilities. |
| `get_camera_findings` | none | `CameraFinding[]` | Detects potential hidden cameras from last scan. |
| `get_network_insights` | none | `Insight[]` | Generates personalized network insights. |
| `get_network_report` | none | `JSON` | Comprehensive report: devices, security, speed, blocked devices. |
| `get_networks` | none | `NetworkResult[]` | Returns all monitored networks and their devices. |
| `get_bandwidth_stats` | none | `BandwidthSample[]` | Returns per-interface bandwidth statistics. |

```typescript
// Get security findings
const findings = await invoke<[string, SecurityFinding[]][]>('get_security_findings');
for (const [ip, issues] of findings) {
  console.log(`${ip} has ${issues.length} security issues`);
}

// Get comprehensive network report
const report = await invoke('get_network_report');

// Get network insights
const insights = await invoke<Insight[]>('get_network_insights');
```

#### Presence & Timeline

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `get_timeline` | `{ limit?: number, offset?: number }` | `TimelineEvent[]` | Paginated timeline events. Default limit: 50. |
| `get_presence_history` | `{ ip: string, limit?: number }` | `PresenceEvent[]` | Online/offline history for a specific device. Default limit: 50. |
| `get_all_presence` | none | `PresenceStatusEntry[]` | Current presence status for all known devices. |

```typescript
// Get paginated timeline
const events = await invoke<TimelineEvent[]>('get_timeline', {
  limit: 20,
  offset: 0
});

// Get presence history for a device
const history = await invoke<PresenceEvent[]>('get_presence_history', {
  ip: '192.168.1.42',
  limit: 100
});

// Get all device presence statuses
const statuses = await invoke<PresenceStatusEntry[]>('get_all_presence');
```

#### Device Blocking & Parental Controls

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `block_device` | `{ ip: string, mac?: string }` | `void` | Blocks a device via ARP spoofing. Saves to DB. |
| `unblock_device` | `{ ip: string }` | `void` | Unblocks a device. Removes from DB. |
| `get_blocked_devices` | none | `BlockedDevice[]` | Returns all blocked devices. |
| `add_schedule_rule` | `{ deviceIp: string, blockStartHour: number, blockEndHour: number, daysOfWeek: string }` | `number` | Adds a parental control schedule rule. Returns rule ID. |
| `remove_schedule_rule` | `{ id: number }` | `void` | Removes a schedule rule by ID. |
| `get_schedule_rules` | none | `ScheduleRule[]` | Returns all parental control schedule rules. |

```typescript
// Block a device
await invoke('block_device', { ip: '192.168.1.42', mac: 'AA:BB:CC:DD:EE:FF' });

// Unblock
await invoke('unblock_device', { ip: '192.168.1.42' });

// Add schedule: block 22:00-07:00 on weekdays
const ruleId = await invoke<number>('add_schedule_rule', {
  deviceIp: '192.168.1.50',
  blockStartHour: 22,
  blockEndHour: 7,
  daysOfWeek: 'Mon,Tue,Wed,Thu,Fri'
});

// Remove schedule rule
await invoke('remove_schedule_rule', { id: ruleId });
```

#### ISP Benchmark

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `run_isp_benchmark` | none | `IspRecord` | Runs ISP benchmark (download/upload/ping/jitter). Auto-saves to DB. |
| `get_isp_history` | `{ limit?: number }` | `IspRecord[]` | Returns ISP benchmark history. Default limit: 30. |
| `get_speed_history` | `{ limit?: number }` | `SpeedTestEntry[]` | Returns speed test history. Default limit: 30. |

```typescript
// Run ISP benchmark
const result = await invoke<IspRecord>('run_isp_benchmark');
console.log(`${result.download_mbps} Mbps down, ${result.upload_mbps} Mbps up`);

// Get ISP history
const history = await invoke<IspRecord[]>('get_isp_history', { limit: 10 });
```

### Network Commands (7)

Located in `apps/desktop/src-tauri/src/commands/network.rs`.

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `speed_test` | none | `SpeedTestResult` | Runs download/upload speed test. Auto-saves to DB. |
| `get_network_info` | none | `NetworkInfo` | Returns interfaces, public IP, DNS servers, and WiFi SSID. |
| `network_health_check` | none | `NetworkHealthReport` | Comprehensive health check: DNS, latency, packet loss, MTU. |
| `send_test_notification` | none | `void` | Sends a test notification via configured channels. |
| `wake_on_lan` | `{ mac: string }` | `void` | Sends a Wake-on-LAN magic packet. |
| `dns_benchmark` | `{ domain?: string }` | `DnsBenchmarkReport` | Benchmarks multiple DNS servers. |
| `traceroute` | `{ target: string, maxHops?: number }` | `TracerouteResult` | Runs traceroute to a target IP. |

```typescript
// Run speed test
const speed = await invoke<SpeedTestResult>('speed_test');
console.log(`Download: ${speed.download_mbps} Mbps`);

// Get network info
const info = await invoke<NetworkInfo>('get_network_info');
console.log(`Public IP: ${info.public_ip}`);
console.log(`SSID: ${info.ssid}`);

// Network health check
const health = await invoke<NetworkHealthReport>('network_health_check');
console.log(`Score: ${health.overall_score}/100`);

// DNS benchmark
const dns = await invoke<DnsBenchmarkReport>('dns_benchmark', { domain: 'google.com' });
console.log(`Fastest: ${dns.fastest}`);

// Traceroute
const trace = await invoke<TracerouteResult>('traceroute', {
  target: '8.8.8.8',
  maxHops: 20
});

// Wake-on-LAN
await invoke('wake_on_lan', { mac: 'AA:BB:CC:DD:EE:FF' });

// Test notification
await invoke('send_test_notification');
```

### Settings Commands (2)

Located in `apps/desktop/src-tauri/src/commands/settings.rs`.

| Command | Parameters | Return Type | Description |
|---------|-----------|-------------|-------------|
| `get_settings` | none | `AppSettings` | Reads settings from `settings.json`. Returns defaults if file does not exist. |
| `save_settings` | `AppSettings` | `void` | Writes settings to `settings.json`. |

```typescript
// Load settings
const settings = await invoke<AppSettings>('get_settings');
console.log(`Theme: ${settings.theme}`);

// Save settings
await invoke('save_settings', {
  theme: 'dark',
  scanTimeoutMs: 5000,
  portScanConcurrency: 200,
  autoScanOnStart: true,
  notifyNewDevices: true,
  dbPath: '~/.config/openfing/openfing.db',
  useExtendedPorts: false,
  autoScanIntervalSecs: 60,
  autoBlockUnknown: false,
  emailEnabled: false,
  smtpServer: '',
  smtpPort: 587,
  smtpUsername: '',
  smtpPassword: '',
  emailFrom: '',
  emailTo: '',
  webhookEnabled: false,
  webhookUrl: '',
  dailyTimeLimitMins: 0
});
```

## Complete Command List

All 39 commands organized by source file:

### scanner.rs (30 commands)

1. `check_scan_permissions`
2. `request_elevation`
3. `get_interfaces`
4. `scan_network`
5. `scan_host`
6. `scan_custom_ports`
7. `get_security_findings`
8. `get_router_vulns`
9. `scan_udp_ports`
10. `get_scan_history`
11. `get_monitor_events`
12. `get_scan_progress`
13. `get_timeline`
14. `get_camera_findings`
15. `get_speed_history`
16. `get_presence_history`
17. `get_all_presence`
18. `block_device`
19. `unblock_device`
20. `get_blocked_devices`
21. `add_schedule_rule`
22. `remove_schedule_rule`
23. `get_schedule_rules`
24. `run_isp_benchmark`
25. `get_isp_history`
26. `get_network_report`
27. `get_network_insights`
28. `get_networks`
29. `scan_interface`
30. `get_bandwidth_stats`

### network.rs (7 commands)

31. `speed_test`
32. `get_network_info`
33. `network_health_check`
34. `send_test_notification`
35. `wake_on_lan`
36. `dns_benchmark`
37. `traceroute`

### settings.rs (2 commands)

38. `get_settings`
39. `save_settings`

## Shared State

All commands share a `ScannerState` instance managed by Tauri:

```rust
pub struct ScannerState {
    pub last_results: Arc<Mutex<Vec<Device>>>,
    pub networks: Arc<Mutex<HashMap<String, NetworkResult>>>,
    pub db: Arc<Mutex<Option<Database>>>,
    pub monitor_events: Arc<Mutex<Vec<MonitorEvent>>>,
    pub settings_dir: Arc<Mutex<PathBuf>>,
    pub scan_progress: Arc<Mutex<Option<ScanProgress>>>,
    pub blocker: Arc<Mutex<Option<ArpBlocker>>>,
}
```

This state is shared between Tauri IPC commands, the Axum RPC server, and the background monitor thread. Access is synchronized via `Arc<Mutex<T>>` guards with short lock durations.

## Background Monitor

A background network monitor runs alongside the commands, performing periodic scans (configurable interval, default 60 seconds). It:

- Detects new devices joining the network
- Detects devices going online/offline
- Generates `MonitorEvent` entries (accessible via `get_monitor_events`)
- Persists events to the SQLite database
- Enforces parental control schedule rules
- Auto-blocks unknown devices when `auto_block_unknown` is enabled

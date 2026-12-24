---
sidebar_position: 1
title: Tauri Commands
description: Reference for all Tauri IPC commands available from the shared frontend.
---

# Tauri Commands

The Tauri backend exposes **54 commands** across 7 modules. The same commands are available on desktop and Android. Commands are registered in `src-tauri/src/lib.rs` and called from TypeScript with `invoke()`.

## Calling Commands

```typescript
import { invoke } from "@tauri-apps/api/core";

const interfaces = await invoke<NetworkInterface[]>("get_interfaces");
const devices = await invoke<Device[]>("scan_network", { interface: selectedInterface });
```

- Arguments are passed as a flat object; Rust `snake_case` params are sent as `camelCase`.
- All commands return `Result<T, String>`; errors become rejected promises.

## Command Modules

### `scan.rs` (12)

| Command | Parameters | Description |
|---------|-----------|-------------|
| `check_scan_permissions` | — | Check raw-socket permissions (`PermissionStatus`) |
| `get_interfaces` | — | List non-loopback interfaces |
| `get_devices` | — | Return cached devices from `ScannerState` |
| `scan_network` | `interface` | Full scan: discovery, probes, ports, fingerprinting, persistence |
| `scan_host` | `interface`, `ip` | Single-host scan |
| `cancel_scan` | — | Cooperative scan cancellation |
| `get_scan_progress` | — | Current `ScanProgress \| null` |
| `get_monitor_events` | — | Drain accumulated monitor events |
| `scan_custom_ports` | `ip`, `ports: number[]` | Scan requested TCP ports |
| `scan_udp_ports` | `ip` | Scan common UDP ports |
| `discover_dhcp_leases` | — | Read local DHCP lease files |

### `scanner.rs` (1)

| Command | Parameters | Description |
|---------|-----------|-------------|
| `request_elevation` | — | Linux: `pkexec setcap` on current binary, then auto-restart to apply capabilities; macOS/Windows elevation; no-op on Android |

### `network.rs` (15)

| Command | Parameters | Description |
|---------|-----------|-------------|
| `speed_test` | — | Cloudflare-based speed test (cancellable) |
| `cancel_speed_test` | — | Cancel running speed test |
| `dns_benchmark` | `domain?` | Benchmark public DNS resolvers |
| `traceroute` | `target`, `maxHops?` | ICMP traceroute |
| `get_network_quality_score` | — | Cached network quality score (5-minute cache) |
| `network_health_check` | — | DNS/latency/jitter/loss/gateway/MTU health report |
| `run_isp_benchmark` | — | ISP speed benchmark |
| `wake_on_lan` | `mac` | Send magic packet |
| `get_network_insights` | — | Generate localized-code insights from devices + history |
| `scan_wifi` | `interface?` | WiFi scan (`iw`/`nmcli` on Linux; `WifiManager` via JNI on Android) |
| `get_wifi_channels` | `interface?` | WiFi channel congestion analysis |
| `get_bandwidth_history` | `ip?`, `limit?` | Stored bandwidth samples |
| `get_device_bandwidth` | `ip?` | Current per-device bandwidth stats |
| `lookup_mac_vendor` | `mac` | OUI vendor lookup |
| `get_outage_history` | `limit?` | Internet outage history |

### `security.rs` (5)

| Command | Description |
|---------|-------------|
| `get_security_findings` | Per-device security findings from last scan |
| `get_router_vulns` | Router vulnerability findings |
| `get_camera_findings` | Hidden IP camera detection |
| `get_privacy_findings` | WiFi/privacy findings (uses cached WiFi scan; non-blocking) |
| `get_router_security_scores` | Router security score summary |

### `database.rs` (13)

| Command | Parameters | Description |
|---------|-----------|-------------|
| `get_speed_history` | `limit?` | Speed test history |
| `get_scan_history` | `limit?` | Scan history |
| `get_timeline` | `limit?`, `offset?` | Paginated timeline events |
| `get_isp_history` | `limit?` | ISP benchmark history |
| `get_all_presence` | — | Latest presence status per device |
| `get_presence_history` | `ip`, `limit?` | Presence events for a device |
| `block_device` | `ip`, `mac?` | Block via ARP blocker and persist |
| `unblock_device` | `ip` | Remove block and restore ARP replies |
| `get_blocked_devices` | — | List blocked devices |
| `update_device_custom_fields` | `ip`, `customName`, `notes` | Save user custom name/notes |
| `get_schedule_rules` | — | Parental schedule rules |
| `add_schedule_rule` | `deviceIp`, `blockStartHour`, `blockEndHour`, `daysOfWeek` | Validate and add schedule |
| `remove_schedule_rule` | `id` | Remove schedule rule |

### `settings.rs` (3)

| Command | Description |
|---------|-------------|
| `get_settings` | Load and sanitize `AppSettings` |
| `save_settings` | Sanitize, atomically save, apply log level, restart REST API if configured |
| `set_log_level` | Update tracing filter dynamically |

### `automation.rs` (5)

| Command | Parameters | Description |
|---------|-----------|-------------|
| `get_automation_rules` | — | List automation rules |
| `add_automation_rule` | `rule` | Add rule |
| `update_automation_rule` | `id`, `rule` | Update rule |
| `toggle_automation_rule` | `id`, `enabled` | Enable/disable rule |
| `remove_automation_rule` | `id` | Delete rule |

## Shared State

`AppState` wraps `ScannerState` (`last_results`, `db`, `monitor_events`, `scan_progress`, `scan_lock`, `scan_cancel`, `blocker`, `networks`, settings dir) plus background task handles (`api_task`, `monitor_task`) and `speed_cancel`. Tauri commands, the optional REST API and the background monitor share this state via `Arc<Mutex<...>>`.

## Background Monitor

Spawned during app setup. Enforces `auto_scan_interval_secs` (0 disables periodic scans), emits events, persists devices/history/events, sends notifications, runs automation rules, auto-blocks qualifying new devices, enforces parental schedules and daily time limits, and runs scheduled auto speed tests.

## REST API

An optional localhost REST API is available when `api_enabled` is true in settings; see [REST Endpoints](./rpc-endpoints.md).

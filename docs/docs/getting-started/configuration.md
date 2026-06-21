---
slug: /getting-started/configuration
sidebar_position: 3
title: Configuration
description: Configure scanning behavior, notifications, parental controls, and more in OpenFing.
---

import Mermaid from '@site/src/components/Mermaid';


# Configuration

OpenFing stores all settings in a JSON file and exposes them through the **Settings** page in the desktop app. This guide walks through every configuration option, explains what each field controls, and shows how settings map to the underlying `AppSettings` struct.

## Accessing Settings

Open the Settings page from the sidebar. Changes take effect immediately when you click **Save** -- no restart required. Settings are persisted to disk and survive app restarts.

### Where Settings Are Stored

| Platform | Path |
|----------|------|
| **Linux** | `~/.config/openfing/settings.json` |
| **macOS** | `~/Library/Application Support/com.openfing.desktop/settings.json` |
| **Windows** | `C:\Users\<user>\AppData\Roaming\com.openfing.desktop\settings.json` |

The database file (`openfing.db`) lives alongside the settings file by default.

## Settings Page Walkthrough

The Settings page is organized into six sections:

<Mermaid chart={`graph LR
    subgraph Settings
        A["Appearance"]
        B["Scanning"]
        C["Security"]
        D["Notifications"]
        E["Parental Controls"]
        F["Storage"]
    end

    A --> A1["Theme"]
    B --> B1["Timeout"]
    B --> B2["Concurrency"]
    B --> B3["Auto-scan"]
    B --> B4["Extended ports"]
    C --> C1["Auto-block unknown"]
    D --> D1["New device alerts"]
    D --> D2["Email / SMTP"]
    D --> D3["Webhook"]
    E --> E1["Daily time limit"]
    F --> F1["Database path"]

    style A fill:#e1f5fe,stroke:#0288d1
    style B fill:#e8f5e9,stroke:#388e3c
    style C fill:#fff3e0,stroke:#f57c00
    style D fill:#f3e5f5,stroke:#7b1fa2
    style E fill:#fce4ec,stroke:#c62828
    style F fill:#e0e0e0,stroke:#616161`} />

## Appearance

### Theme

| Field | Type | Default | Values |
|-------|------|---------|--------|
| `theme` | string | `"system"` | `"system"`, `"light"`, `"dark"` |

Controls the app color scheme. The `"system"` option follows your operating system's preference. Changes apply in real-time without saving.

## Scanning

These settings control how OpenFing discovers and probes devices on your network.

### Scan Timeout

| Field | Type | Default | Range |
|-------|------|---------|-------|
| `scan_timeout_ms` | u64 | `5000` | 1000 - 30000 |

The maximum time in milliseconds to wait for a response from a single host during ICMP ping or port scanning. Lower values produce faster scans but may miss slow devices. Higher values are more thorough but slower.

:::tip
On networks with high latency (satellite links, VPN tunnels), increase this to 10000-15000ms to avoid false "offline" results.
:::

### Port Scan Concurrency

| Field | Type | Default | Range |
|-------|------|---------|-------|
| `port_scan_concurrency` | usize | `200` | 10 - 1000 |

The maximum number of ports to scan in parallel across all hosts. A semaphore limits concurrent probes to avoid overwhelming the network or hitting OS socket limits.

- **Low (10-50):** Gentle on the network, slower scans. Good for IoT-heavy networks.
- **Medium (100-200):** Balanced for most home and office networks.
- **High (500-1000):** Fast scans but may cause packet loss on constrained hardware.

### Auto-Scan on Start

| Field | Type | Default |
|-------|------|---------|
| `auto_scan_on_start` | bool | `false` |

When enabled, OpenFing automatically runs a full network scan as soon as the app launches. Useful for always-on monitoring stations.

### Extended Ports

| Field | Type | Default |
|-------|------|---------|
| `use_extended_ports` | bool | `false` |

When disabled, OpenFing scans **24 common ports** per host:

> 21, 22, 23, 25, 53, 80, 110, 111, 135, 139, 143, 443, 445, 993, 995, 1723, 3306, 3389, 5432, 5900, 8080, 8443, 8888, 9090

When enabled, OpenFing scans **72 ports**, adding:

> 465, 513, 514, 587, 631, 636, 1080, 1433, 3000, 6379, 8000, 9000, 9200, 11211, 27017, and more

Extended mode significantly improves device fingerprinting accuracy (more services to identify) but takes longer per host.

:::info
Extended port scanning is recommended if you have many "Unknown" device types. The additional port data helps the fingerprinting engine classify devices more accurately.
:::

### Auto-Scan Interval

| Field | Type | Default | Range |
|-------|------|---------|-------|
| `auto_scan_interval_secs` | u64 | `0` (disabled) | 0, 30 - 86400 |

When set to a non-zero value, OpenFing runs periodic background scans at this interval. The background monitor:

1. Runs a full scan (ARP + ICMP + DNS + mDNS)
2. Fingerprints all discovered devices
3. Detects network events (new device, device offline, latency spike, internet down/up)
4. Persists results and events to the database
5. If auto-block is enabled, blocks unknown devices
6. Enforces parental control schedule rules

<Mermaid chart={`sequenceDiagram
    participant App as OpenFing
    participant Net as Network
    participant DB as SQLite DB

    loop Every auto_scan_interval_secs
        App->>Net: ARP + ICMP + DNS + mDNS scan
        Net-->>App: Device list
        App->>App: Fingerprint devices
        App->>App: Detect events (online/offline/new)
        App->>DB: Save devices, events, presence
        alt auto_block_unknown enabled
            App->>Net: ARP-spoof unknown devices
        end
        App->>App: Enforce schedule rules
        App->>App: Sleep until next interval
    end`} />

Common intervals:
- **60 seconds:** Real-time monitoring, higher CPU and network usage
- **300 seconds (5 min):** Good balance for most users
- **3600 seconds (1 hour):** Light monitoring, catches long-term trends

## Security

### Auto-Block Unknown Devices

| Field | Type | Default |
|-------|------|---------|
| `auto_block_unknown` | bool | `false` |

When enabled with auto-scan active, OpenFing automatically blocks any device not previously seen by sending ARP spoofing packets. Blocked devices lose network connectivity until you manually unblock them from the Devices page.

:::warning
Use auto-blocking with caution. Legitimate new devices (guests' phones, new IoT gadgets) will be blocked immediately. Always review the blocked devices list after enabling this feature. This feature requires raw socket capabilities on Linux.
:::

## Notifications

### New Device Alerts

| Field | Type | Default |
|-------|------|---------|
| `notify_new_devices` | bool | `true` |

When enabled, OpenFing shows an in-app notification whenever a new, previously unseen device joins the network. The notification displays the device's IP, MAC, vendor, and classified type.

### Email Notifications (SMTP)

Configure email alerts for network events.

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `email_enabled` | bool | `false` | Master toggle for email notifications |
| `smtp_server` | string | `""` | SMTP server hostname (e.g., `smtp.gmail.com`) |
| `smtp_port` | u16 | `587` | SMTP port (587 for STARTTLS, 465 for SSL) |
| `smtp_username` | string | `""` | SMTP login username |
| `smtp_password` | string | `""` | SMTP login password |
| `email_from` | string | `""` | Sender address |
| `email_to` | string | `""` | Recipient address |

**Example configuration for Gmail:**

| Field | Value |
|-------|-------|
| SMTP Server | `smtp.gmail.com` |
| SMTP Port | `587` |
| Username | `your-email@gmail.com` |
| Password | An [App Password](https://support.google.com/accounts/answer/185833) (not your regular password) |
| From | `your-email@gmail.com` |
| To | `recipient@example.com` |

:::info
Gmail requires an App Password (not your regular password) when using SMTP. Generate one at Google Account > Security > 2-Step Verification > App Passwords.
:::

### Webhook Notifications

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `webhook_enabled` | bool | `false` | Master toggle for webhook notifications |
| `webhook_url` | string | `""` | URL to POST event payloads to |

When enabled, OpenFing sends HTTP POST requests to the configured URL whenever a network event occurs (new device, device offline, security finding, etc.). The payload is a JSON object containing the event type, timestamp, and relevant device data.

This integrates with services like Discord webhooks, Slack incoming webhooks, Home Assistant automations, or custom monitoring pipelines.

## Parental Controls

### Daily Time Limit

| Field | Type | Default | Description |
|-------|------|---------|-------------|
| `daily_time_limit_mins` | u32 | `0` (unlimited) | Maximum minutes per day a device can be online |

When set to a non-zero value, devices with active schedule rules are blocked after they exceed this daily limit. Set to `0` for no daily limit (unlimited usage).

Parental controls work in conjunction with **Schedule Rules**, which are configured per-device from the **Parental Controls** page (not the Settings page). Schedule rules define time windows during which a device is blocked, on specific days of the week.

Example use cases:
- Block a child's tablet from 9 PM to 7 AM on school nights (Mon-Thu)
- Limit gaming console to 2 hours per day
- Block all IoT devices during sleeping hours for security

:::tip
Schedule rules and daily limits are enforced by the background monitor, so make sure `auto_scan_interval_secs` is set to a reasonable value (e.g., 60 seconds) for timely enforcement.
:::

## Storage

### Database Path

| Field | Type | Default |
|-------|------|---------|
| `db_path` | string | `"openfing.db"` |

The path to the SQLite database file. By default, this is a relative path resolved within the app's config directory, resulting in:

| Platform | Full Path |
|----------|-----------|
| **Linux** | `~/.config/openfing/openfing.db` |
| **macOS** | `~/Library/Application Support/com.openfing.desktop/openfing.db` |
| **Windows** | `C:\Users\<user>\AppData\Roaming\com.openfing.desktop\openfing.db` |

The database contains the following tables:

| Table | Purpose |
|-------|---------|
| `devices` | All discovered devices (IP, MAC, hostname, vendor, type, OS guess, status, timestamps) |
| `ports` | Open ports per device (number, protocol, state, service, banner) |
| `scan_history` | Log of each scan (timestamp, device count, duration) |
| `events` | Timeline events (new device, offline, latency spike, internet change) |
| `speed_tests` | Speed test results (download, upload, ping, jitter) |
| `presence_events` | Device join/leave events for presence tracking |
| `blocked_devices` | Currently blocked devices (IP, MAC, block time, reason) |
| `schedule_rules` | Parental control time windows per device |
| `isp_records` | ISP benchmark history |

:::warning
Changing the database path requires restarting the app. The old database is not automatically migrated. If you want to move your data, copy the `.db` file to the new location before changing the setting.
:::

## RPC Server

OpenFing runs a local HTTP API server on `127.0.0.1:9877` (configurable via the `OPENFING_RPC_PORT` environment variable). This server exposes the same functionality as the Tauri commands, making it accessible to external tools, scripts, or the mobile app.

### Checking the Server

```bash
curl http://localhost:9877/api/health
# {"status": "ok"}
```

### Making Requests

All endpoints (except health check) use POST with JSON bodies and return a standard response format:

```json
// Success
{"ok": true, "data": { ... }}

// Error
{"error": "message"}
```

### Example: Trigger a Scan

```bash
curl -X POST http://localhost:9877/api/scan_network \
  -H "Content-Type: application/json" \
  -d '{}'
```

### Example: Get All Devices

```bash
curl -X POST http://localhost:9877/api/get_all_devices \
  -H "Content-Type: application/json" \
  -d '{}'
```

### Example: Get Settings

```bash
curl -X POST http://localhost:9877/api/get_settings \
  -H "Content-Type: application/json" \
  -d '{}'
```

### Available Endpoints

| Category | Endpoints |
|----------|-----------|
| **Health** | `GET /api/health` |
| **Scanner** | `scan_network`, `scan_host`, `get_scan_progress`, `get_scan_history`, `get_interfaces`, `check_scan_permissions`, `request_elevation` |
| **Security** | `get_security_findings`, `get_router_vulns`, `scan_udp_ports`, `get_camera_findings` |
| **Network** | `get_network_info`, `speed_test`, `dns_benchmark`, `traceroute`, `network_health_check`, `network_insights`, `wake_on_lan`, `get_networks`, `scan_interface` |
| **Monitoring** | `get_timeline`, `get_presence_history`, `get_all_presence`, `get_speed_history`, `get_isp_history`, `get_bandwidth_stats` |
| **Blocking** | `block_device`, `unblock_device`, `get_blocked_devices` |
| **Schedules** | `add_schedule_rule`, `remove_schedule_rule`, `get_schedule_rules` |
| **Benchmarks** | `run_isp_benchmark` |
| **Settings** | `get_settings`, `save_settings` |

:::info
The RPC server is restricted to localhost origins via CORS. It cannot be accessed from external machines by default. This is a security measure -- the API has no authentication.
:::

## AppSettings Struct Reference

For developers and advanced users, here is the complete `AppSettings` struct showing all 19 fields, their Rust types, and default values:

```rust
pub struct AppSettings {
    // Appearance
    pub theme: String,                    // "system"

    // Scanning
    pub scan_timeout_ms: u64,             // 5000
    pub port_scan_concurrency: usize,     // 200
    pub auto_scan_on_start: bool,         // false
    pub use_extended_ports: bool,         // false
    pub auto_scan_interval_secs: u64,     // 0 (disabled)

    // Security
    pub auto_block_unknown: bool,         // false

    // Notifications
    pub notify_new_devices: bool,         // true
    pub email_enabled: bool,              // false
    pub smtp_server: String,              // ""
    pub smtp_port: u16,                   // 587
    pub smtp_username: String,            // ""
    pub smtp_password: String,            // ""
    pub email_from: String,               // ""
    pub email_to: String,                 // ""
    pub webhook_enabled: bool,            // false
    pub webhook_url: String,              // ""

    // Parental Controls
    pub daily_time_limit_mins: u32,       // 0 (unlimited)

    // Storage
    pub db_path: String,                  // "openfing.db"
}
```

The TypeScript mirror in the frontend is an identical interface:

```typescript
interface AppSettings {
  theme: string;
  scan_timeout_ms: number;
  port_scan_concurrency: number;
  auto_scan_on_start: boolean;
  notify_new_devices: boolean;
  db_path: string;
  use_extended_ports: boolean;
  auto_scan_interval_secs: number;
  auto_block_unknown: boolean;
  email_enabled: boolean;
  smtp_server: string;
  smtp_port: number;
  smtp_username: string;
  smtp_password: string;
  email_from: string;
  email_to: string;
  webhook_enabled: boolean;
  webhook_url: string;
  daily_time_limit_mins: number;
}
```

## Next Steps

- Return to [Quick Start](./quick-start.md) for a refresher on running scans
- Check the [project README](https://github.com/xuranus/openfing) for the latest updates
- File issues or feature requests on the [GitHub issue tracker](https://github.com/xuranus/openfing/issues)

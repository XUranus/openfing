---
sidebar_position: 1
title: RPC Endpoints
description: HTTP JSON-RPC API reference for the OpenFing localhost server on port 9821.
---

import Mermaid from '@site/src/components/Mermaid';


# RPC Endpoints

The OpenFing desktop app exposes an **HTTP JSON-RPC server** on `http://127.0.0.1:9821` (localhost only). This allows external tools, scripts, and automation to control OpenFing without the Tauri IPC layer.

## Server Configuration

| Property | Value |
|----------|-------|
| **Framework** | Axum 0.7 |
| **Default port** | `9821` |
| **Override port** | Set `OPENFING_RPC_PORT` environment variable |
| **Bind address** | `127.0.0.1` (localhost only) |
| **CORS origins** | `http://localhost`, `http://127.0.0.1` (plus the configured port) |
| **Content-Type** | `application/json` |

The server starts automatically when the Tauri app launches and shuts down gracefully when the app closes.

## Response Format

All endpoints return a JSON envelope:

### Success

```json
{
  "ok": true,
  "data": { ... }
}
```

### Error

```json
{
  "error": "Description of what went wrong"
}
```

| HTTP Status | Meaning |
|-------------|---------|
| `200` | Success |
| `400` | Bad request -- missing or invalid parameters |
| `500` | Internal error -- lock contention, database failure, or unexpected error |

## Endpoint Reference

### Health

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/api/health` | Health check. Returns `{"status": "ok"}`. |

```bash
curl http://127.0.0.1:9821/api/health
```

### Permissions

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/check_scan_permissions` | none | `PermissionStatus` |
| `POST` | `/api/request_elevation` | none | `ElevationResult` |

```bash
# Check if raw socket permissions are available
curl -X POST http://127.0.0.1:9821/api/check_scan_permissions

# Request elevated permissions (Linux polkit)
curl -X POST http://127.0.0.1:9821/api/request_elevation
```

### Scanner

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/get_interfaces` | none | `NetworkInterface[]` |
| `POST` | `/api/scan_network` | `{"interface": NetworkInterface}` | `Device[]` |
| `POST` | `/api/scan_host` | `{"interface": NetworkInterface, "ip": string}` | `Device` |
| `POST` | `/api/scan_udp_ports` | `{"ip": string}` | `Port[]` |
| `POST` | `/api/get_scan_progress` | none | `ScanProgress?` |
| `POST` | `/api/get_scan_history` | `{"limit": int}` (optional, default 50) | `ScanHistoryEntry[]` |
| `POST` | `/api/get_interfaces` | none | `NetworkInterface[]` |

```bash
# List network interfaces
curl -X POST http://127.0.0.1:9821/api/get_interfaces

# Full network scan
curl -X POST http://127.0.0.1:9821/api/scan_network \
  -H 'Content-Type: application/json' \
  -d '{"interface": {"name": "eth0", "ip": "192.168.1.100", "netmask": "255.255.255.0", "gateway": "192.168.1.1", "mac": null, "is_up": true, "is_loopback": false}}'

# Scan a single host
curl -X POST http://127.0.0.1:9821/api/scan_host \
  -H 'Content-Type: application/json' \
  -d '{"interface": {"name": "eth0", "ip": "192.168.1.100", "netmask": "255.255.255.0", "gateway": "192.168.1.1", "mac": null, "is_up": true, "is_loopback": false}, "ip": "192.168.1.42"}'

# Scan specific UDP ports
curl -X POST http://127.0.0.1:9821/api/scan_udp_ports \
  -H 'Content-Type: application/json' \
  -d '{"ip": "192.168.1.1"}'

# Get scan progress (returns null if no scan running)
curl -X POST http://127.0.0.1:9821/api/get_scan_progress

# Get scan history (last 10)
curl -X POST http://127.0.0.1:9821/api/get_scan_history \
  -H 'Content-Type: application/json' \
  -d '{"limit": 10}'
```

#### Full Scan Response Example

```json
{
  "ok": true,
  "data": [
    {
      "ip": "192.168.1.1",
      "mac": "AA:BB:CC:11:22:33",
      "hostname": "router.local",
      "vendor": "Netgear",
      "device_type": "Router",
      "os_guess": "Linux",
      "open_ports": [
        {
          "number": 80,
          "protocol": "TCP",
          "state": "Open",
          "service": "HTTP",
          "banner": "nginx/1.18"
        }
      ],
      "services": [
        {
          "name": "HTTP",
          "port": 80,
          "protocol": "TCP",
          "version": "nginx/1.18",
          "extra_info": null
        }
      ],
      "status": "Online",
      "rtt_ms": 1.23,
      "is_gateway": true,
      "is_local": false
    }
  ]
}
```

### Security & Analysis

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/get_security_findings` | none | `[IpAddr, SecurityFinding[]][]` |
| `POST` | `/api/get_router_vulns` | none | `[IpAddr, RouterVulnFinding[]][]` |
| `POST` | `/api/get_camera_findings` | none | `CameraFinding[]` |
| `POST` | `/api/get_network_insights` | none | `Insight[]` |
| `POST` | `/api/get_network_report` | none | `JSON object` (comprehensive report) |
| `POST` | `/api/get_networks` | none | `NetworkResult[]` |
| `POST` | `/api/scan_interface` | `{"interface": NetworkInterface}` | `Device[]` |
| `POST` | `/api/get_bandwidth_stats` | none | `BandwidthSample[]` |

```bash
# Get security findings from last scan
curl -X POST http://127.0.0.1:9821/api/get_security_findings

# Get router vulnerability analysis
curl -X POST http://127.0.0.1:9821/api/get_router_vulns

# Get camera detection findings
curl -X POST http://127.0.0.1:9821/api/get_camera_findings

# Get personalized network insights
curl -X POST http://127.0.0.1:9821/api/get_network_insights

# Get comprehensive network report
curl -X POST http://127.0.0.1:9821/api/get_network_report

# Get bandwidth statistics
curl -X POST http://127.0.0.1:9821/api/get_bandwidth_stats
```

### Speed & Diagnostics

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/speed_test` | none | `SpeedTestResult` |
| `POST` | `/api/dns_benchmark` | `{"domain": string}` (optional) | `DnsBenchmarkReport` |
| `POST` | `/api/traceroute` | `{"target": string, "max_hops": int}` (hops optional) | `TracerouteResult` |
| `POST` | `/api/network_health_check` | none | `NetworkHealthReport` |
| `POST` | `/api/run_isp_benchmark` | none | `IspRecord` |
| `POST` | `/api/get_isp_history` | `{"limit": int}` (optional, default 30) | `IspRecord[]` |
| `POST` | `/api/get_speed_history` | `{"limit": int}` (optional, default 30) | `SpeedTestEntry[]` |

```bash
# Run speed test
curl -X POST http://127.0.0.1:9821/api/speed_test

# Run DNS benchmark (default domain)
curl -X POST http://127.0.0.1:9821/api/dns_benchmark \
  -H 'Content-Type: application/json' \
  -d '{"domain": "google.com"}'

# Traceroute to a target
curl -X POST http://127.0.0.1:9821/api/traceroute \
  -H 'Content-Type: application/json' \
  -d '{"target": "8.8.8.8", "max_hops": 20}'

# Run network health check
curl -X POST http://127.0.0.1:9821/api/network_health_check

# Run ISP benchmark
curl -X POST http://127.0.0.1:9821/api/run_isp_benchmark

# Get speed test history
curl -X POST http://127.0.0.1:9821/api/get_speed_history \
  -H 'Content-Type: application/json' \
  -d '{"limit": 5}'
```

#### Speed Test Response Example

```json
{
  "ok": true,
  "data": {
    "download_mbps": 94.56,
    "upload_mbps": 42.31,
    "ping_ms": 12.5,
    "jitter_ms": 2.1,
    "server": "speed.cloudflare.com"
  }
}
```

#### Network Health Report Response Example

```json
{
  "ok": true,
  "data": {
    "overall_score": 87,
    "dns_leak_detected": false,
    "dns_latency_ms": 15.2,
    "mtu_bytes": 1500,
    "packet_loss_pct": 0.0,
    "internet_latency_ms": 12.5,
    "internet_jitter_ms": 2.1,
    "gateway_reachable": true,
    "gateway_latency_ms": 1.2,
    "recommendations": []
  }
}
```

### Device Presence & Monitoring

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/get_timeline` | `{"limit": int, "offset": int}` (both optional) | `TimelineEvent[]` |
| `POST` | `/api/get_presence_history` | `{"ip": string, "limit": int}` (limit optional) | `PresenceEvent[]` |
| `POST` | `/api/get_all_presence` | none | `PresenceStatusEntry[]` |

```bash
# Get timeline events
curl -X POST http://127.0.0.1:9821/api/get_timeline \
  -H 'Content-Type: application/json' \
  -d '{"limit": 20, "offset": 0}'

# Get presence history for a specific device
curl -X POST http://127.0.0.1:9821/api/get_presence_history \
  -H 'Content-Type: application/json' \
  -d '{"ip": "192.168.1.42", "limit": 50}'

# Get current presence status for all devices
curl -X POST http://127.0.0.1:9821/api/get_all_presence
```

### Device Blocking & Parental Controls

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/block_device` | `{"ip": string, "mac": string}` (mac optional) | `{"blocked": true}` |
| `POST` | `/api/unblock_device` | `{"ip": string}` | `{"unblocked": true}` |
| `POST` | `/api/get_blocked_devices` | none | `BlockedDevice[]` |
| `POST` | `/api/add_schedule_rule` | `{"device_ip": string, "block_start_hour": int, "block_end_hour": int, "days_of_week": string}` | `{"id": int}` |
| `POST` | `/api/remove_schedule_rule` | `{"id": int}` | `{"removed": true}` |
| `POST` | `/api/get_schedule_rules` | none | `ScheduleRule[]` |

```bash
# Block a device
curl -X POST http://127.0.0.1:9821/api/block_device \
  -H 'Content-Type: application/json' \
  -d '{"ip": "192.168.1.42", "mac": "AA:BB:CC:DD:EE:FF"}'

# Unblock a device
curl -X POST http://127.0.0.1:9821/api/unblock_device \
  -H 'Content-Type: application/json' \
  -d '{"ip": "192.168.1.42"}'

# List blocked devices
curl -X POST http://127.0.0.1:9821/api/get_blocked_devices

# Add a parental control schedule (block from 22:00 to 07:00 on weekdays)
curl -X POST http://127.0.0.1:9821/api/add_schedule_rule \
  -H 'Content-Type: application/json' \
  -d '{"device_ip": "192.168.1.50", "block_start_hour": 22, "block_end_hour": 7, "days_of_week": "Mon,Tue,Wed,Thu,Fri"}'

# Remove a schedule rule
curl -X POST http://127.0.0.1:9821/api/remove_schedule_rule \
  -H 'Content-Type: application/json' \
  -d '{"id": 1}'

# List all schedule rules
curl -X POST http://127.0.0.1:9821/api/get_schedule_rules
```

### Wake-on-LAN & Notifications

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/wake_on_lan` | `{"mac": string}` | `{"sent": true, "mac": string}` |
| `POST` | `/api/send_test_notification` | none | `{"sent": true}` |

```bash
# Send Wake-on-LAN magic packet
curl -X POST http://127.0.0.1:9821/api/wake_on_lan \
  -H 'Content-Type: application/json' \
  -d '{"mac": "AA:BB:CC:DD:EE:FF"}'

# Send test notification (email/webhook)
curl -X POST http://127.0.0.1:9821/api/send_test_notification
```

### Settings

| Method | Path | Body | Response `data` |
|--------|------|------|-----------------|
| `POST` | `/api/get_settings` | none | `AppSettings` |
| `POST` | `/api/save_settings` | `AppSettings` (full object) | `{"saved": true}` |

```bash
# Get current settings
curl -X POST http://127.0.0.1:9821/api/get_settings

# Save settings
curl -X POST http://127.0.0.1:9821/api/save_settings \
  -H 'Content-Type: application/json' \
  -d '{
    "theme": "dark",
    "scan_timeout_ms": 5000,
    "port_scan_concurrency": 200,
    "auto_scan_on_start": true,
    "notify_new_devices": true,
    "db_path": "~/.config/openfing/openfing.db",
    "use_extended_ports": false,
    "auto_scan_interval_secs": 60,
    "auto_block_unknown": false,
    "email_enabled": false,
    "smtp_server": "",
    "smtp_port": 587,
    "smtp_username": "",
    "smtp_password": "",
    "email_from": "",
    "email_to": "",
    "webhook_enabled": false,
    "webhook_url": "",
    "daily_time_limit_mins": 0
  }'
```

## CORS Configuration

The RPC server enables CORS for localhost origins only:

```rust
CorsLayer::new()
    .allow_origin("http://localhost".parse::<HeaderValue>().unwrap())
    .allow_origin("http://127.0.0.1".parse::<HeaderValue>().unwrap())
    .allow_methods([Method::GET, Method::POST])
    .allow_headers(Any)
```

This permits requests from browser-based tools running on `localhost` (e.g., the Tauri frontend or a local development server). Requests from remote origins are blocked.

## Dual-Interface Architecture

The RPC server shares the same business logic as the Tauri IPC commands. Both call `_inner()` functions that contain the actual implementation:

<Mermaid chart={`graph LR
    Client["HTTP Client<br/>(curl, scripts, automation)"]
    Frontend["Desktop Frontend<br/>(React + TypeScript)"]

    RPC["Axum RPC Server<br/>POST /api/*"]
    Tauri["Tauri IPC<br/>invoke()"]
    Inner["Shared _inner() Functions<br/>(scanner, network, settings)"]
    State["ScannerState<br/>Arc&lt;Mutex&lt;...&gt;&gt;"]
    Core["openfing-core"]

    Client -->|HTTP POST| RPC
    Frontend -->|invoke| Tauri
    RPC --> Inner
    Tauri --> Inner
    Inner --> State
    Inner --> Core`} />

This means the HTTP API and the desktop UI always produce identical results for the same input, and new features only need to be implemented once in the `_inner()` functions.

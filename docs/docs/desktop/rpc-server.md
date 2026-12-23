---
sidebar_position: 4
title: RPC Server
---

import Mermaid from '@site/src/components/Mermaid';


# RPC Server

OpenFing exposes an HTTP RPC server on `localhost:9821` that mirrors all Tauri commands as REST endpoints. This allows external tools, scripts, and automation systems to control OpenFing without going through the Tauri IPC bridge.

## Why an RPC Server?

The Tauri IPC bridge only works inside the app's webview. The RPC server exists to enable:

- **Automation scripts** -- Bash or Python scripts that trigger scans, collect data, or manage devices
- **Integration with home automation** -- Home Assistant, Node-RED, or custom dashboards can query device status
- **CLI tools** -- Command-line utilities that interact with a running OpenFing instance
- **Remote monitoring** -- Monitoring systems can poll the health check or device list endpoints
- **Development and debugging** -- Test backend functionality directly with `curl` without launching the UI

## Architecture

The RPC server is built with Axum and runs on a dedicated thread with its own tokio runtime. It shares the same `ScannerState` as Tauri commands, so all data is consistent regardless of whether you use the UI or the API.

<Mermaid chart={`graph LR
    subgraph "External Clients"
        Curl["curl / scripts"]
        HA["Home Automation"]
        CLI["CLI tools"]
    end

    subgraph "RPC Server (Axum)"
        Router["Axum Router"]
        CORS["CORS Middleware"]
        Handlers["37 Route Handlers"]
    end

    subgraph "Shared State"
        State["ScannerState"]
        DB["SQLite"]
        Core["openfing-core"]
    end

    Curl -->|"HTTP :9821"| CORS
    HA -->|"HTTP :9821"| CORS
    CLI -->|"HTTP :9821"| CORS
    CORS --> Router
    Router --> Handlers
    Handlers --> State
    State --> DB
    State --> Core`} />

### Server Lifecycle

The server starts when the app launches and shuts down gracefully when the app exits:

```rust
// Started in main.rs
let rpc_handle = rpc::start_rpc_server(state.clone());

// Graceful shutdown on app exit (RpcHandle::Drop)
// Sends a shutdown signal via Arc<Notify>
// Axum's tokio::select! loop exits cleanly
```

The `RpcHandle` is leaked via `Box::leak` to ensure it lives for the entire application lifetime. When the Tauri app exits, the process terminates and the server stops.

### Port Configuration

The default port is **9821**. You can override it with the `OPENFING_RPC_PORT` environment variable:

```bash
OPENFING_RPC_PORT=8080 openfing
```

## Request and Response Format

All endpoints (except `/api/health`) use the `POST` method with JSON request and response bodies.

### Success Response

```json
{
  "ok": true,
  "data": { ... }
}
```

### Error Response

```json
{
  "error": "Permission denied: raw socket access required"
}
```

HTTP status codes:
- `200` -- Success
- `400` -- Bad request (invalid parameters)
- `500` -- Internal server error

## Endpoint Reference

### Health Check

```
GET /api/health
```

Returns `{"status": "ok"}` if the server is running. Useful for monitoring whether OpenFing is active.

### Scanning

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/get_interfaces` | -- | List available network interfaces |
| `POST /api/scan_network` | `{ interface: NetworkInterface }` | Full subnet scan on the given interface |
| `POST /api/scan_host` | `{ interface: NetworkInterface, ip: string }` | Scan a single host |
| `POST /api/scan_interface` | `{ interface: NetworkInterface }` | Scan a specific interface (multi-network mode) |
| `POST /api/get_scan_progress` | -- | Get current scan progress |
| `POST /api/check_scan_permissions` | -- | Check if raw socket access is available |
| `POST /api/request_elevation` | -- | Request privilege escalation (Linux only) |

### Device Information

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/get_networks` | -- | Get all monitored networks and their devices |
| `POST /api/get_scan_history` | `{ limit?: number }` | Past scan records |
| `POST /api/get_timeline` | `{ limit?: number, offset?: number }` | Chronological event feed |
| `POST /api/get_all_presence` | -- | Current online/offline status for all devices |
| `POST /api/get_presence_history` | `{ ip: string, limit?: number }` | Presence history for a specific device |
| `POST /api/get_monitor_events` | -- | Pending monitor events (drains the queue) |

### Security Analysis

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/get_security_findings` | -- | Security issues from latest scan |
| `POST /api/get_router_vulns` | -- | Router vulnerability findings |
| `POST /api/get_camera_findings` | -- | Hidden camera detection results |
| `POST /api/get_network_insights` | -- | AI-style network insights and recommendations |

### Device Management

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/block_device` | `{ ip: string, mac?: string }` | Block a device via ARP spoofing |
| `POST /api/unblock_device` | `{ ip: string }` | Unblock a device |
| `POST /api/get_blocked_devices` | -- | List all blocked devices |
| `POST /api/wake_on_lan` | `{ mac: string }` | Send a WOL magic packet |

### Parental Controls

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/get_schedule_rules` | -- | List all schedule rules |
| `POST /api/add_schedule_rule` | `{ device_ip, block_start_hour, block_end_hour, days_of_week }` | Add a time-based blocking rule |
| `POST /api/remove_schedule_rule` | `{ id: number }` | Delete a schedule rule |

### Network Diagnostics

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/speed_test` | -- | Run internet speed test |
| `POST /api/get_speed_history` | `{ limit?: number }` | Past speed test results |
| `POST /api/get_network_info` | -- | Network info (interfaces, public IP, DNS, SSID) |
| `POST /api/dns_benchmark` | `{ domain?: string }` | Benchmark DNS server latencies |
| `POST /api/traceroute` | `{ target: string, max_hops?: number }` | Run traceroute to a target |
| `POST /api/network_health_check` | -- | Comprehensive health score and recommendations |
| `POST /api/run_isp_benchmark` | -- | ISP speed test with ISP detection |
| `POST /api/get_isp_history` | `{ limit?: number }` | Past ISP benchmark records |
| `POST /api/get_bandwidth_stats` | -- | Bandwidth stats for all interfaces |
| `POST /api/get_network_report` | -- | Full JSON report of the network |

### Port Scanning

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/scan_udp_ports` | `{ ip: string }` | Scan common UDP ports |

### Settings and Notifications

| Endpoint | Body | Description |
|----------|------|-------------|
| `POST /api/get_settings` | -- | Read application settings |
| `POST /api/save_settings` | `AppSettings` (full JSON body) | Save application settings |
| `POST /api/send_test_notification` | -- | Send a test email/webhook notification |

## Example Usage

### Check if OpenFing is running

```bash
curl -s http://localhost:9821/api/health
```

```json
{"status": "ok"}
```

### List network interfaces

```bash
curl -s -X POST http://localhost:9821/api/get_interfaces \
  -H "Content-Type: application/json" | jq .
```

```json
{
  "ok": true,
  "data": [
    {
      "name": "eth0",
      "ip": "192.168.1.100",
      "netmask": "255.255.255.0",
      "gateway": "192.168.1.1",
      "mac": "aa:bb:cc:dd:ee:ff",
      "is_up": true,
      "is_loopback": false
    }
  ]
}
```

### Start a network scan

```bash
curl -s -X POST http://localhost:9821/api/scan_network \
  -H "Content-Type: application/json" \
  -d '{
    "interface": {
      "name": "eth0",
      "ip": "192.168.1.100",
      "netmask": "255.255.255.0",
      "gateway": "192.168.1.1",
      "mac": "aa:bb:cc:dd:ee:ff",
      "is_up": true,
      "is_loopback": false
    }
  }' | jq '.data | length'
```

```json
12
```

### Get all devices with presence status

```bash
curl -s -X POST http://localhost:9821/api/get_all_presence \
  -H "Content-Type: application/json" | jq '.data[] | {ip, hostname, is_online}'
```

```json
{"ip": "192.168.1.1", "hostname": "router.local", "is_online": true}
{"ip": "192.168.1.42", "hostname": "john-laptop", "is_online": true}
{"ip": "192.168.1.88", "hostname": null, "is_online": false}
```

### Block a device

```bash
curl -s -X POST http://localhost:9821/api/block_device \
  -H "Content-Type: application/json" \
  -d '{"ip": "192.168.1.88", "mac": "11:22:33:44:55:66"}'
```

```json
{"ok": true, "data": null}
```

### Run a health check

```bash
curl -s -X POST http://localhost:9821/api/network_health_check \
  -H "Content-Type: application/json" | jq '.data'
```

```json
{
  "overall_score": 82,
  "dns_leak_detected": false,
  "dns_latency_ms": 12.5,
  "mtu_ok": true,
  "packet_loss_pct": 0.0,
  "internet_latency_ms": 18.3,
  "internet_jitter_ms": 2.1,
  "gateway_reachable": true,
  "recommendations": []
}
```

### Get settings

```bash
curl -s -X POST http://localhost:9821/api/get_settings \
  -H "Content-Type: application/json" | jq '.data.theme'
```

```json
"dark"
```

## Security

The RPC server implements several security measures:

### CORS Restriction

CORS is restricted to `localhost` and `127.0.0.1` origins only. Remote machines cannot make cross-origin requests to the server. This is implemented via `tower-http`'s `CorsLayer`:

```rust
CorsLayer::new()
    .allow_origin(["http://localhost".parse().unwrap(),
                   "http://127.0.0.1".parse().unwrap()])
    .allow_methods([Method::GET, Method::POST])
    .allow_headers(Any)
```

### Localhost Binding

The server binds to `127.0.0.1:9821` (not `0.0.0.0`), so it is only accessible from the local machine. Remote access is not possible without a reverse proxy.

### No Authentication

The server does not implement authentication. This is acceptable because:
- It only listens on localhost
- It is intended for local tooling and automation
- The Tauri app itself controls access through its UI

If you expose the port externally via a reverse proxy, you should add your own authentication layer.

## Automation Examples

### Bash: Monitor for new devices

```bash
#!/bin/bash
# Poll for new devices every 5 minutes
while true; do
  events=$(curl -s -X POST http://localhost:9821/api/get_monitor_events \
    -H "Content-Type: application/json")

  new_devices=$(echo "$events" | jq '[.data[] | select(.type == "NewDevice")]')

  if [ "$(echo "$new_devices" | jq 'length')" -gt 0 ]; then
    echo "New devices detected:"
    echo "$new_devices" | jq '.[].ip'
    # Send alert via your preferred method
  fi

  sleep 300
done
```

### Python: Export network report

```python
import requests
import json

API = "http://localhost:9821/api"

# Get the full network report
report = requests.post(f"{API}/get_network_report").json()["data"]

with open("network_report.json", "w") as f:
    json.dump(report, f, indent=2)

print(f"Report saved. {report['device_summary']['total']} devices found.")
```

### Python: Schedule-based device blocking

```python
import requests

API = "http://localhost:9821/api"

# Block a device on weekdays from 10 PM to 6 AM
requests.post(f"{API}/add_schedule_rule", json={
    "device_ip": "192.168.1.50",
    "block_start_hour": 22,
    "block_end_hour": 6,
    "days_of_week": "Mon,Tue,Wed,Thu,Fri"
})
```

### Node.js: Health check integration

```javascript
const response = await fetch("http://localhost:9821/api/network_health_check", {
  method: "POST",
  headers: { "Content-Type": "application/json" },
});

const { data } = await response.json();
console.log(`Network health score: ${data.overall_score}/100`);

if (data.overall_score < 50) {
  // Alert: network health is poor
  for (const rec of data.recommendations) {
    console.log(`  Recommendation: ${rec}`);
  }
}
```

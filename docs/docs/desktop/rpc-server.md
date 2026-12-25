---
sidebar_position: 4
title: REST API Server
---

# REST API Server

OpenFing can expose a small local HTTP API for scripts and external tooling. It is **disabled by default** and binds only to `127.0.0.1`.

## Configuration

Configured in Settings (`AppSettings`):

| Field | Default | Description |
|-------|---------|-------------|
| `api_enabled` | `false` | Start/stop the server |
| `api_port` | `9821` | TCP port on `127.0.0.1` |
| `api_key` | `""` | Optional `X-API-Key` header value; empty disables auth |

Saving settings aborts the old server task and starts a new one if enabled. The server is implemented in `crates/openfing-core/src/api/mod.rs`.

## Security

- Binds to `127.0.0.1` only; remote access requires an explicit proxy with TLS/auth.
- Optional API key checked via constant-time comparison on every request (including health). Mismatch returns `401 Unauthorized`.
- No CORS headers are enabled; intended for local scripts and tools.

## Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/api/v1/health` | `{"status":"ok"}` |
| GET | `/api/v1/info` | Agent version/id, uptime, scan interval, progress, DB state |
| GET | `/api/v1/interfaces` | Available network interfaces |
| GET | `/api/v1/progress` | Current scan progress (`null` when idle) |
| GET | `/api/v1/devices` | `{"devices":[...],"count":N}` from latest scan state |
| GET | `/api/v1/devices/:ip` | `{"device":{...}}` or `404` |
| GET | `/api/v1/events?since=<epoch>&limit=<n>` | Events from SQLite (`since` overrides `limit`) |
| GET | `/api/v1/stats` | `{"total_devices":N,"online_devices":N,"offline_devices":N}` |
| POST | `/api/v1/scan` | Triggers a background scan on first non-loopback interface; returns `{"status":"scan_started"}` |

## Examples

```bash
# Health
curl http://127.0.0.1:9821/api/v1/health

# With API key
curl -H "X-API-Key: my-secret" http://127.0.0.1:9821/api/v1/devices

# Stats
curl -H "X-API-Key: my-secret" http://127.0.0.1:9821/api/v1/stats

# Trigger scan
curl -X POST -H "X-API-Key: my-secret" http://127.0.0.1:9821/api/v1/scan

# Events
curl -H "X-API-Key: my-secret" "http://127.0.0.1:9821/api/v1/events?limit=20"
```

```python
import requests

API = "http://127.0.0.1:9821/api/v1"
HEADERS = {"X-API-Key": "my-secret"}

stats = requests.get(f"{API}/stats", headers=HEADERS, timeout=5).json()
devices = requests.get(f"{API}/devices", headers=HEADERS, timeout=5).json()["devices"]
```

:::note
The old `/api/*` endpoint scheme (mirroring every Tauri command) has been replaced by the `/api/v1/*` endpoints above. Use Tauri commands for full functionality from inside the app. The HTML dashboard served at `/` (and `/status`) is public; API requests remain protected by `X-API-Key` when configured.
:::

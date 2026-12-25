---
sidebar_position: 3
title: REST Endpoints
description: HTTP JSON API exposed by the optional localhost REST server.
---

# REST Endpoints

When `api_enabled` is enabled in Settings, OpenFing runs an Axum HTTP server on `http://127.0.0.1:<api_port>` (default `9821`). It provides read access to scan state/history and a scan trigger.

## Basics

- **Bind address:** `127.0.0.1` only
- **Default port:** `9821` (`api_port`, restart on save)
- **Auth:** if `api_key` is non-empty, send `X-API-Key: <api_key>` on every request; otherwise requests are unauthenticated
- **Content type:** JSON responses
- **CORS:** none (local integrations only)

## Health

```http
GET /api/v1/health
```

Response: `{"status":"ok"}`. Also requires `X-API-Key` when an API key is configured.

## Info, Interfaces and Progress

```http
GET /api/v1/info
GET /api/v1/interfaces
GET /api/v1/progress
```

`/info` returns name/version/agent_id, bind/port, uptime, scan interval/timeout/concurrency, device count, DB state and current scan progress. `/interfaces` lists usable interfaces. `/progress` returns `{"progress": ScanProgress | null}`.

The embedded HTML dashboard is served at `/` and `/status` (public shell; its requests still need the API key).

## Devices

```http
GET /api/v1/devices
```

Response:

```json
{
  "devices": [ /* Device objects */ ],
  "count": 12
}
```

```http
GET /api/v1/devices/192.168.1.10
```

Returns `{"device": {...}}` or `404 Not Found`.

Device objects include IP, MAC, hostname, vendor, device type, OS guess, status, open ports/services, RTT, gateway/local flags, NetBIOS/SNMP/UPnP/HTTP fields and `device_model`.

## Metrics

```http
GET /api/v1/stats
```

Response:

```json
{
  "total_devices": 12,
  "online_devices": 8,
  "offline_devices": 4
}
```

## Events

```http
GET /api/v1/events?since=1700000000&limit=100
```

- `since` (optional epoch seconds) returns events after that timestamp; otherwise `limit` (default 100) returns latest events.
- Returns `{"events":[...],"count":N}`.

## Trigger Scan

```http
POST /api/v1/scan
```

Spawns a background scan on the first non-loopback, up interface and returns:

```json
{"status": "scan_started"}
```

Scan progress and full diagnostics are available through the Tauri commands/UI (`get_scan_progress`, security findings, speed/DNS/traceroute commands, etc.), not through this lightweight REST API.

## curl Examples

```bash
KEY="my-secret"
BASE="http://127.0.0.1:9821/api/v1"

curl -H "X-API-Key: $KEY" "$BASE/health"
curl -H "X-API-Key: $KEY" "$BASE/devices"
curl -H "X-API-Key: $KEY" "$BASE/stats"
curl -X POST -H "X-API-Key: $KEY" "$BASE/scan"
curl -H "X-API-Key: $KEY" "$BASE/events?limit=20"
```

---
sidebar_position: 2
title: Hub and Remote Control
description: Self-hosted OpenFing Hub for agent enrollment, multi-site aggregation and remote commands.
---

import Mermaid from '@site/src/components/Mermaid';


# OpenFing Hub

The OpenFing Hub is a self-hosted control server for OpenFing Agents. It adds the Phase 2 capabilities on top of the local agent:

- One-time pairing codes and agent enrollment with per-agent bearer tokens
- Periodic agent sync: heartbeat, device snapshot, timeline events and progress
- Multi-agent / multi-site aggregation in a browser dashboard
- Remote commands queued for an agent: trigger scan, block or unblock a device
- Command delivery and acknowledgement audit trail
- Optional built-in HTTPS (`--tls-cert` / `--tls-key`) or deployment behind a TLS reverse proxy

<Mermaid chart={`graph TB
    subgraph "Sites"
        A1[openfing-agent<br/>home / Raspberry Pi]
        A2[openfing-agent<br/>office / NAS]
    end

    subgraph "OpenFing Hub"
        API[Axum REST API]
        DB[(SQLite<br/>agents, devices, events, commands)]
        UI[Browser dashboard]
    end

    A1 -->|enroll / Bearer token sync| API
    A2 -->|enroll / Bearer token sync| API
    UI -->|admin token| API
    API --> DB
    API -->|queued commands| A1
    API -->|queued commands| A2`} />

## Quick Start

### 1. Start the Hub

```bash
cargo build --release -p openfing-hub
./target/release/openfing-hub --config-dir ./openfing-hub-data --port 8787
```

On first run it creates `hub.json` (mode `0600`) with a generated 64-character admin token. Open `http://127.0.0.1:8787/` and sign in with that token, or fetch it:

```bash
jq -r .admin_token ./openfing-hub-data/hub.json
```

Set a stable token explicitly with `--admin-token` / `OPENFING_HUB_ADMIN_TOKEN`.

### 2. Create a pairing code

In the Hub dashboard, enter a site name and click **Generate**, or via API:

```bash
TOKEN="$(jq -r .admin_token ./openfing-hub-data/hub.json)"
curl -s -X POST http://127.0.0.1:8787/api/v1/admin/pairing-codes \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"site":"home"}'
```

Response: `{"code":"ABCD2345","site":"home","expires_at":...}`. Codes are single-use, expire after 15 minutes by default (`pairing_ttl_secs` in `hub.json`, clamped 60–86400s).

### 3. Enroll an Agent

On the agent host:

```bash
openfing-agent \
  --config-dir /var/lib/openfing-agent \
  --hub-url http://HUB_HOST:8787 \
  --pairing-code ABCD2345
```

or with environment variables:

```bash
export OPENFING_AGENT_HUB_URL=http://HUB_HOST:8787
export OPENFING_AGENT_PAIRING_CODE=ABCD2345
openfing-agent --config-dir /var/lib/openfing-agent
```

The agent exchanges the code at `POST /api/v1/agents/enroll`, stores the returned token in `<config-dir>/hub-token` (mode `0600`), deletes no code client-side (the code is single-use on the Hub), and starts syncing every 15 seconds (`--hub-sync-secs`, env `OPENFING_AGENT_HUB_SYNC_SECS`). `hub_url` is persisted in `agent.json`; subsequent starts only need the token file.

### 4. Monitor and control remotely

The Hub dashboard shows:

- Agents with online/offline state, site, device counts, last seen and version
- Per-agent device table and recent events
- **Scan now**, **Block** (IP + optional MAC; MAC resolved from last scan if omitted) and **Unblock**
- Command history with `pending → delivered → done/failed` and result text

## Hub CLI

| Option | Env | Default | Description |
|--------|-----|---------|-------------|
| `--config-dir <DIR>` | `OPENFING_HUB_CONFIG_DIR` | `$XDG_CONFIG_HOME/openfing-hub` or `~/.config/openfing-hub` | Config/state dir |
| `--bind <ADDR>` | `OPENFING_HUB_BIND` | `127.0.0.1` | Listen address |
| `--port <PORT>` | `OPENFING_HUB_PORT` | `8787` | Listen port |
| `--admin-token <TOKEN>` | `OPENFING_HUB_ADMIN_TOKEN` | generated on first run | Admin API/dashboard token |
| `--db <PATH>` | `OPENFING_HUB_DB` | `openfing-hub.db` in config dir | SQLite database |
| `--tls-cert <PEM>` | `OPENFING_HUB_TLS_CERT` | — | Certificate chain (enables HTTPS with key) |
| `--tls-key <PEM>` | `OPENFING_HUB_TLS_KEY` | — | Private key |
| `--webhook-url <URL>` | `OPENFING_HUB_WEBHOOK_URL` | — | POST alerts for new events and agent online/offline |
| `--offline-after-secs <N>` | `OPENFING_HUB_OFFLINE_AFTER_SECS` | `120` | Mark agent offline after N seconds without sync |
| `--print-config` | — | — | Print effective config (token redacted) |

Effective values are persisted to `hub.json`.

## Hub API

### Public / agent endpoints

| Method | Path | Auth | Description |
|--------|------|------|-------------|
| GET | `/` or `/status` | none | Hub dashboard shell |
| GET | `/api/v1/health` | none | `{"status":"ok","name":"OpenFing Hub","version":"..."}` |
| POST | `/api/v1/agents/enroll` | pairing code in body | Exchange a one-time code for an agent token |
| POST | `/api/v1/agents/sync` | `Bearer <agent-token>` | Heartbeat + device/event snapshot; returns queued commands |
| POST | `/api/v1/agents/commands/:id/ack` | `Bearer <agent-token>` | Acknowledge command `{success, result}` |

### Admin endpoints (`Authorization: Bearer <admin-token>` or `X-API-Key`)

| Method | Path | Description |
|--------|------|-------------|
| GET/POST | `/api/v1/admin/pairing-codes` | List / create pairing codes (`site`, `expires_secs`) |
| GET | `/api/v1/admin/agents` | List agents with counts and pending commands |
| GET | `/api/v1/admin/agents/:id/devices` | Latest device snapshot |
| GET | `/api/v1/admin/agents/:id/events?limit=` | Synced timeline events |
| GET | `/api/v1/admin/agents/:id/commands?limit=` | Command history |
| POST | `/api/v1/admin/agents/:id/commands` | Queue `{action, payload}` where action is `scan`, `block`, `unblock` or `update_settings` |

Example remote block:

```bash
curl -s -X POST "http://127.0.0.1:8787/api/v1/admin/agents/AGENT_ID/commands" \
  -H "Authorization: Bearer $TOKEN" \
  -H 'Content-Type: application/json' \
  -d '{"action":"block","payload":{"ip":"192.168.1.42"}}'
```

Sync request example (simplified):

```json
{
  "agent_id": "bdad7631d8336161",
  "name": "Tardis",
  "version": "0.1.0",
  "platform": "linux-x86_64",
  "interface": "eth0",
  "scan_interval_secs": 60,
  "api_port": 9821,
  "devices": [ /* Device JSON from openfing-core */ ],
  "events": [ { "id": 12, "timestamp": 1700000000, "event_type": "new_device", "ip": "192.168.1.42", "detail": "..." } ],
  "progress": null
}
```

## Remote Agent Configuration

`update_settings` commands update the agent's persisted `settings.json` (`0600`). Supported keys:

| Key | Type / range | Effect |
|-----|--------------|--------|
| `scan_interval_secs` | 10–86400 | Periodic scan interval |
| `scan_timeout_ms` | 100–60000 | Probe timeout |
| `port_scan_concurrency` | 1–2000 | Concurrent port probes |
| `use_extended_ports` | bool | 72-port scan |
| `auto_block_unknown` | bool | Auto-block unknown new devices |
| `notify_new_devices`, `notify_device_offline`, `notify_device_online`, `notify_internet_down` | bool | Agent notification toggles |
| `auto_speed_test_enabled` | bool | Scheduled speed test |
| `auto_speed_test_interval_hours` | 1–168 | Speed test interval |
| `webhook_enabled`, `webhook_url` | bool, string | Agent outbound webhook |
| `email_enabled` | bool | SMTP notifications (credentials remain local) |
| `daily_time_limit_mins` | 0–1440 | Parental daily usage limit |
| `log_level` | trace/debug/info/warn/error | Log filter |

The Hub dashboard's **Agent config** row sends interval, extended ports and auto-block fields. The command is acknowledged with `done` and the applied keys (or `failed` with a validation error). The agent monitor reads `settings.json` again on its next cycle, so scan-interval changes apply after the current sleep cycle.

## Hub Alerts (Webhook)

Set `--webhook-url` / `OPENFING_HUB_WEBHOOK_URL` (or edit `hub.json`) to receive HTTP POST JSON alerts for:

- `agent_online` — an agent synced after being offline
- `agent_offline` — an agent missed syncs longer than `offline_after_secs` (default 120s, checked every 20s)
- `new_device`, `device_offline`, `device_online`, `latency_spike`, `internet_down`, `internet_up` — newly synced events (deduplicated by `(agent_id, local_event_id)`)

Payload shape:

```json
{
  "source": "openfing-hub",
  "type": "new_device",
  "timestamp": 1700000000,
  "message": "New device: LivingRoom-TV (192.168.1.42) [AA:BB:CC:DD:EE:FF]",
  "agent": {
    "id": "bdad7631d8336161",
    "name": "RaspberryPi",
    "site": "home",
    "hostname": "raspberrypi",
    "interface": "eth0",
    "version": "0.1.0",
    "status": "online"
  },
  "event": {
    "timestamp": 1700000000,
    "event_type": "new_device",
    "ip": "192.168.1.42",
    "detail": "New device: LivingRoom-TV (192.168.1.42) [AA:BB:CC:DD:EE:FF]"
  }
}
```

Deliveries are best-effort with a 10s timeout; failures are logged but do not block sync.

## Security Model

- **Admin token**: the only credential for admin API/dashboard; generated with OS randomness (`OsRng`, 32 bytes), stored hashed for comparisons in memory and persisted only in `hub.json` with `0600`. Rotate by editing `hub.json` or `--admin-token`.
- **Agent tokens**: 32-byte random tokens; only SHA-256 hashes are stored in Hub SQLite. Tokens are sent as `Authorization: Bearer`.
- **Pairing codes**: 8 chars from an unambiguous alphabet, single-use, short TTL (default 15 min).
- **Command audit**: every command records creation/delivery/completion timestamps and agent result. Agent sync only receives commands addressed to its authenticated agent id.
- **TLS**: enable built-in HTTPS with `--tls-cert`/`--tls-key`, or terminate TLS at a reverse proxy (Caddy/Nginx/Traefik). Do not expose plain HTTP to untrusted networks.
- **Blocking**: remote `block` requires `CAP_NET_RAW`/`CAP_NET_ADMIN` (or root) on the agent host and a known MAC; failure is reported back as `failed` with a reason.
- **Payload bounds**: sync rejects >10,000 devices or >5,000 events; events are deduplicated by `(agent_id, local_event_id)`.

## Deployment

### Docker Compose

```bash
docker compose -f docker-compose.hub.yml up -d --build
```

Mount `./openfing-hub-data` for persistence; read `hub.json` for the generated admin token or set `OPENFING_HUB_ADMIN_TOKEN`. The multi-arch image (`linux/amd64`, `linux/arm64`, `linux/arm/v7`) is built by `.github/workflows/hub-image.yml` and pushed to `ghcr.io/<owner>/openfing-hub`.

### systemd

```bash
sudo install -m 0755 target/release/openfing-hub /usr/local/bin/openfing-hub
sudo install -m 0644 packaging/openfing-hub.service /etc/systemd/system/openfing-hub.service
sudo systemctl daemon-reload
sudo systemctl enable --now openfing-hub
journalctl -u openfing-hub -f
```

The unit runs with `DynamicUser=yes` and state under `/var/lib/openfing-hub`.

## Multi-Site

Every agent has a `site` from its pairing code. The dashboard aggregates all agents/sites. For each site, run one or more agents and one shared Hub; agents only need outbound HTTPS to the Hub and can be activated remotely with a code generated in the dashboard (the agent host does not need to be reachable from the Hub).

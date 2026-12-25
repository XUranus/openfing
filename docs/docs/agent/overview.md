---
sidebar_position: 1
title: Headless Agent
description: Run OpenFing as a 24/7 headless monitoring daemon on Linux, Raspberry Pi, NAS, or Docker.
---

import Mermaid from '@site/src/components/Mermaid';


# Headless Agent (`openfing-agent`)

`openfing-agent` is OpenFing's always-on monitoring daemon — the local-first counterpart to Fing Agent. It reuses `openfing-core` scanning, fingerprinting, SQLite storage, monitoring, notifications and automation, plus a built-in REST API and browser dashboard. No desktop or mobile UI is required.

<Mermaid chart={`graph TB
    subgraph "openfing-agent (headless)"
        MON[Background Monitor<br/>periodic scans + events]
        API[REST API + Dashboard<br/>0.0.0.0:9821]
        CFG[settings.json / agent.json]
    end

    subgraph "openfing-core"
        SCAN[Scanner + fingerprint]
        DB[(SQLite)]
        AUTO[Automation + notifications<br/>schedules + auto-block]
    end

    MON --> SCAN
    MON --> DB
    MON --> AUTO
    API --> SCAN
    API --> DB
    CFG --> MON
    CFG --> API`} />

## Features

- **24/7 periodic scans** with configurable interface and interval (default 60 seconds)
- **Persistent history** in SQLite (devices, ports, events, presence, speed tests, bandwidth, outages)
- **Vendor and model recognition** using the full OUI database, mDNS/SSDP/UPnP, HTTP/TLS certificate probes, SNMP/NetBIOS and connected-AP hints
- **Event monitoring**: new devices, online/offline, latency spikes, internet down/up
- **Notifications & automation**: SMTP email, webhooks, automation rules, auto-block, parental schedules and daily limits
- **Built-in REST API + web dashboard** (embedded HTML, no external assets)
- **Single static-style Rust binary** (`openfing-agent`), no Node/Python runtime required
- **Deployment ready**: systemd unit, Dockerfile, multi-arch container workflow, Docker Compose example
- **Optional Hub sync**: enroll with an OpenFing Hub for multi-site aggregation and remote scan/block/unblock commands — see [Hub and Remote Control](./hub.md)
- **LAN discovery & assisted scanning**: mDNS advertisement and public identity let OpenFing desktop/Android recognize agent hosts and merge their raw ARP/OUI observations into rootless scans

## Install

### Build from source

```bash
cargo build --release -p openfing-agent
sudo install -m 0755 target/release/openfing-agent /usr/local/bin/openfing-agent
```

### First run

```bash
# Run in the foreground with defaults (config dir ~/.config/openfing-agent)
openfing-agent
```

On first run the agent creates its config directory with:

- `settings.json` — `AppSettings` (scan interval, API settings, notifications, automation, etc.)
- `agent.json` — agent-specific settings (`interface`, `api_bind`)
- `agent-id` — stable agent identifier exposed by the API
- `openfing.db` — SQLite database (default `db_path = "openfing.db"`)

Default dashboard: `http://127.0.0.1:9821/`

### One-shot scan

Useful for cron jobs, scripts and diagnostics:

```bash
openfing-agent --config-dir /var/lib/openfing-agent --interface eth0 --once
openfing-agent --config-dir /var/lib/openfing-agent --interface eth0 --once --json
```

### CLI options

| Option | Env | Default | Description |
|--------|-----|---------|-------------|
| `--config-dir <DIR>` | `OPENFING_AGENT_CONFIG_DIR` | `$XDG_CONFIG_HOME/openfing-agent` or `~/.config/openfing-agent` | Config/state directory |
| `--interface <NAME\|IP>` | `OPENFING_AGENT_INTERFACE` | first active non-loopback | Interface to scan |
| `--interval <SECS>` | `OPENFING_AGENT_INTERVAL` | `60` | Scan interval (clamped to 10–86400) |
| `--db <PATH>` | `OPENFING_AGENT_DB` | `openfing.db` in config dir | SQLite path; relative paths resolve under config dir |
| `--api-bind <ADDR>` | `OPENFING_AGENT_API_BIND` | `127.0.0.1` | REST/dashboard bind address |
| `--api-port <PORT>` | `OPENFING_AGENT_API_PORT` | `9821` | REST/dashboard port |
| `--api-key <KEY>` | `OPENFING_AGENT_API_KEY` | empty | Optional `X-API-Key` authentication |
| `--no-api` | `OPENFING_AGENT_NO_API` | false | Disable REST API/dashboard |
| `--hub-url <URL>` | `OPENFING_AGENT_HUB_URL` | empty | OpenFing Hub base URL for sync/remote control |
| `--pairing-code <CODE>` | `OPENFING_AGENT_PAIRING_CODE` | empty | One-time pairing code for first hub enrollment |
| `--hub-sync-secs <SECS>` | `OPENFING_AGENT_HUB_SYNC_SECS` | `15` | Hub sync interval (clamped 5–3600s) |
| `--log-level <LEVEL>` | `OPENFING_AGENT_LOG_LEVEL` | `info` | trace/debug/info/warn/error (also `RUST_LOG`) |
| `--once` | — | false | Run one scan, persist and print results |
| `--json` | — | false | With `--once`, print devices JSON |
| `--print-config` | — | false | Print effective configuration JSON and exit |

`agent.json` is written on first run and accepts `interface`, `api_bind`, `hub_url` and `hub_sync_secs`. The remaining settings live in `settings.json` and are shared with the core monitor. After enrollment the hub token is stored in `<config-dir>/hub-token` (`0600`).

## REST API and Dashboard

The embedded dashboard is served at `/` (and `/status`). API routes live under `/api/v1`:

| Method | Path | Description |
|--------|------|-------------|
| GET | `/.well-known/openfing-agent` | Public agent identity document (no auth) |
| GET | `/api/v1/health` | `{"status":"ok"}` |
| GET | `/api/v1/info` | Agent id, version, uptime, scan interval, progress, DB status |
| GET | `/api/v1/interfaces` | Available network interfaces |
| GET | `/api/v1/progress` | Current scan progress |
| GET | `/api/v1/devices` | Latest devices and count |
| GET | `/api/v1/devices/:ip` | One device |
| GET | `/api/v1/events?since=&limit=` | stored events from SQLite |
| GET | `/api/v1/stats` | total/online/offline counts |
| POST | `/api/v1/scan` | Trigger a background scan |

If `api_key` is configured, every `/api/v1/*` request must include `X-API-Key`. The HTML shell is public so a browser can prompt for the key; no network data is embedded in it.

:::warning
Binding the API to `0.0.0.0` exposes network data and scan triggering to anyone who can reach the port. Set `api_key` (`--api-key` / `OPENFING_AGENT_API_KEY`) and firewall the port when running on LAN or Docker.
:::

## Discovery and Agent-Assisted Scanning

The agent advertises itself on the LAN and exposes a minimal public identity document so OpenFing clients (including the Android app) can recognize and cooperate with it:

- **mDNS**: service type `_openfing-agent._tcp.local.` with TXT records `agent_id`, `version`, `name`, `platform`, `interface`, `api_port`, `path`.
- **HTTP identity**: `GET /.well-known/openfing-agent` (public, no API key) returns:

```json
{
  "app": "openfing-agent",
  "name": "OpenFing Agent",
  "version": "0.1.0",
  "agent_id": "e896277f95f36e1c",
  "platform": "linux-aarch64",
  "interface": "wlan1",
  "api_port": 9821,
  "api_key_required": false
}
```

Scanners probe port `9821` (including the rootless TCP discovery probe list) plus mDNS-advertised endpoints. Matching devices are persisted with `is_openfing_agent = true`, `agent_id`, and `agent_version`, and shown with an **OpenFing Agent** badge in device lists and device details.

When the agent's REST API is readable (bind reachable and no `api_key`, or the client is otherwise authorized), scanners also fetch `GET /api/v1/devices` and merge the agent's raw-ARP/OUI observations into their scan result:

- Real (non-randomized) MAC address, vendor and hostname
- Device type, model, mDNS/UPnP/HTTP/TLS metadata
- Open ports/services union
- Additional online devices in the same subnet that a rootless scan may have missed

This is especially useful on Android, where rootless scans cannot read the ARP table. Run the agent on a trusted LAN host with the API bound to `0.0.0.0` to let Android benefit from enrichment:

```bash
openfing-agent --config-dir /var/lib/openfing-agent --interface eth0 \
  --api-bind 0.0.0.0 --api-port 9821
```

If `api_key` is set, the identity endpoint still works (so the host is marked), but `/api/v1/devices` requires `X-API-Key`; scanners skip the enrichment gracefully. The public identity document contains no device data, credentials or scan results.

## Docker

Build and run locally:

```bash
docker build -f Dockerfile.agent -t openfing-agent .
docker run -d --name openfing-agent --restart unless-stopped \
  --network host --cap-add NET_RAW --cap-add NET_ADMIN \
  -v openfing-agent-data:/var/lib/openfing-agent \
  -e OPENFING_AGENT_API_BIND=0.0.0.0 \
  -e OPENFING_AGENT_API_KEY=change-me \
  openfing-agent
```

Or use the Compose example:

```bash
docker compose -f docker-compose.agent.yml up -d --build
```

Details:
- `--network host` is used so the container sees the real LAN and `/proc/net/arp`; default bridge networking only sees the container subnet.
- `NET_RAW` / `NET_ADMIN` allow raw ARP/ICMP and ARP-based blocking. Without them the agent falls back to rootless scanning.
- The multi-arch image is built for `linux/amd64`, `linux/arm64` and `linux/arm/v7` by `.github/workflows/agent-image.yml` and pushed to `ghcr.io/<owner>/openfing-agent`.

## systemd

Install the binary and unit file:

```bash
sudo install -m 0755 target/release/openfing-agent /usr/local/bin/openfing-agent
sudo install -m 0644 packaging/openfing-agent.service /etc/systemd/system/openfing-agent.service
sudo systemctl daemon-reload
sudo systemctl enable --now openfing-agent
journalctl -u openfing-agent -f
```

The supplied unit runs as root with raw-socket capabilities, stores state under `/var/lib/openfing-agent`, and restarts automatically.

## Security and Network Permissions

- Raw ARP/ICMP and ARP blocking require `CAP_NET_RAW`/`CAP_NET_ADMIN` or root. Rootless mode still scans using ARP cache reads, UDP/TCP probes, ICMP DGRAM and mDNS/UPnP/TLS probes.
- Run the agent on a trusted LAN host (Raspberry Pi, NAS, Linux server).
- Bind the API to `127.0.0.1` when not needed remotely, or protect it with `api_key`.
- SMTP credentials in `settings.json` are stored with `0600` permissions.

## Hub Sync and Remote Control

Phase 2 adds a self-hosted Hub (`crates/openfing-hub`) with pairing codes, multi-agent aggregation and remote commands. Configure an agent with:

```bash
openfing-agent --config-dir /var/lib/openfing-agent \
  --hub-url http://HUB_HOST:8787 --pairing-code ABCD2345
```

The first enrollment saves a token to `<config-dir>/hub-token` and subsequent syncs use the persistent token. See [Hub and Remote Control](./hub.md) for the Hub API, dashboard, TLS and security model.

## What is not included yet

- Hosted cloud account service / managed multi-tenant portal (the Hub is self-hosted)
- Push notifications from Hub to mobile apps (agents and Hub currently expose APIs/webhooks)
- Relay mode where an agent is only reachable inbound (current agents make outbound sync requests, which works behind NAT)

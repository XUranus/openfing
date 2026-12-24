---
sidebar_position: 3
title: Pages
---

import Mermaid from '@site/src/components/Mermaid';


# Pages

The shared frontend has **21 pages**. Desktop shows them in a persistent sidebar; Android shows Dashboard, Devices and Security in a 4-tab bottom navigation (with More for the rest).

## Routing

`HashRouter` from react-router-dom is used (e.g., `/#/devices`), which works with Tauri's custom protocol on desktop and Android.

<Mermaid chart={`graph LR
    Nav["Sidebar / Bottom Nav"]
    subgraph "Routes"
        R1["/ → Dashboard"]
        R2["/devices → Devices"]
        R3["/devices/:ip → DeviceDetail"]
        R4["/devices/:ip/history → DeviceHistory"]
        R5["/topology → Topology"]
        R6["/presence → Presence"]
        R7["/timeline → Timeline"]
        R8["/speed → SpeedTest"]
        R9["/security → Security"]
        R10["/insights → Insights"]
        R11["/history → ScanHistory"]
        R12["/dns → DnsBenchmark"]
        R13["/traceroute → TraceroutePage"]
        R14["/health → HealthCheck"]
        R15["/outages → Outages"]
        R16["/parental → ParentalControls"]
        R17["/isp → IspBenchmark"]
        R18["/wifi → WifiAnalysis"]
        R19["/bandwidth → Bandwidth"]
        R20["/automation → Automation"]
        R21["/settings → Settings"]
    end
    Nav --> R1
    Nav --> R2
    Nav --> R9
    Nav --> R21`} />

## Dashboard (`/`)

Overview and scan controls.

- Interface selector (`AdaptiveSelect` on Android; full-width on phones) and Scan / Cancel controls
- Permission banner on Linux when elevation is needed (shared with Devices)
- Scan progress message polled via `get_scan_progress`
- KPI cards: total devices, online, unknown vendor, interfaces
- Recent devices table using the same columns/style as Devices (hostname/IP, vendor logo, offline rows dimmed)
- Pull-to-refresh triggers a scan on Android

**Commands:** `get_interfaces`, `scan_network`, `cancel_scan`, `get_scan_progress`, `get_devices`, `check_scan_permissions`, `request_elevation`

## Devices (`/devices`)

Full device inventory.

- Desktop columns: type icon, hostname/model (falls back to non-bold MAC when no name), IP (host number bolded by subnet mask), MAC, vendor logo + name, OS icon + name; offline rows dimmed; no status column
- Android columns: type icon, two-line title (hostname/model) + IP subtitle (host number bolded), vendor logo column (blank when no logo); offline rows dimmed
- Search by IP/hostname/vendor/model; type filter; CSV/JSON export
- Clicking a row opens DeviceDetail

**Commands:** `get_devices`, `scan_network`, `update_device_custom_fields`

## DeviceDetail (`/devices/:ip`)

- Network card: IP (host number bolded), MAC, hostname, status, latency, first/last seen
- Device card: vendor (larger logo), model, HTTP title/server, UPnP fields, NetBIOS, SNMP sysDescr, localized type, OS guess, gateway yes/no
- Open ports, services, custom TCP/UDP port scans, Wake-on-LAN, notes and custom name editing
- Device history link (`/devices/:ip/history`)
- On Android, refresh button is hidden and pull-to-refresh rescans the host

**Commands:** `scan_host`, `scan_custom_ports`, `scan_udp_ports`, `wake_on_lan`, `update_device_custom_fields`, history/presence queries

## Topology (`/topology`)

SVG gateway/device graph with device type icons and clickable nodes. On Android uses a responsive ResizeObserver layout with larger 34px-radius nodes and 40px icons (3 columns on phones).

## Presence (`/presence`)

Current online/offline status, durations, and presence event history. Pull-to-refresh on Android.

**Commands:** `get_all_presence`, `get_presence_history`

## Timeline (`/timeline`)

Paginated network event timeline with localized event details (device online/offline, new device, latency spike, internet changes, auto-block, daily limit, auto speed test). Pull-to-refresh on Android.

**Commands:** `get_timeline`

## SpeedTest (`/speed`)

Download/upload/ping/jitter measurement with cancellable test and history.

**Commands:** `speed_test`, `cancel_speed_test`, `get_speed_history`

## Security (`/security`)

Aggregated security, router vulnerability, camera and privacy findings. On Android uses cached WiFi results to avoid blocking on a multi-second scan; loads quickly. Pull-to-refresh on Android.

**Commands:** `get_security_findings`, `get_router_vulns`, `get_camera_findings`, `get_privacy_findings`, `get_router_security_scores`

## Insights (`/insights`)

Rule-based insights (security, performance, reliability, optimization) with severity/category filters. Backend returns stable `code` + `params`; all title/description/recommendation and category labels are localized across 5 locales.

**Commands:** `get_network_insights`

## History (`/history`)

Scan history table/chart. **Commands:** `get_scan_history`

## DnsBenchmark (`/dns`)

Benchmarks public DNS resolvers. **Commands:** `dns_benchmark`

## TraceroutePage (`/traceroute`)

ICMP traceroute with per-hop latency. Android layout stacks input and Trace button full-width.

**Commands:** `traceroute`

## HealthCheck (`/health`)

0–100 health score with DNS, latency, jitter, packet loss, gateway and path MTU checks (MTU uses DF probing on Linux/Android).

**Commands:** `network_health_check`

## Outages (`/outages`)

Internet outage history. **Commands:** `get_outage_history`

## ParentalControls (`/parental`)

Per-device schedule rules (start/end hour, days) plus daily usage limits enforced by the monitor. Android uses `AdaptiveSelect` pickers and pull-to-refresh.

**Commands:** `get_schedule_rules`, `add_schedule_rule`, `remove_schedule_rule`

## IspBenchmark (`/isp`)

ISP benchmark and historical baselines. **Commands:** `run_isp_benchmark`, `get_isp_history`

## WifiAnalysis (`/wifi`)

WiFi channel/network analysis (Linux `iw`/`nmcli`; Android `WifiManager` via JNI). **Commands:** `scan_wifi`, `get_wifi_channels`

## Bandwidth (`/bandwidth`)

Per-device bandwidth samples/history. **Commands:** `get_device_bandwidth`, `get_bandwidth_history`

## Automation (`/automation`)

Create/toggle/remove automation rules (device events/metrics → actions).

**Commands:** `get_automation_rules`, `add_automation_rule`, `update_automation_rule`, `toggle_automation_rule`, `remove_automation_rule`

## Settings (`/settings`)

Theme, scan timeout/concurrency, extended ports, auto-scan interval, auto-block, notification toggles, SMTP/webhook, daily time limit, auto speed test, API server settings, log level, database path. Android uses `AdaptiveSelect` for all selects.

**Commands:** `get_settings`, `save_settings`, `set_log_level`

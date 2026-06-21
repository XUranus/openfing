---
sidebar_position: 3
title: Pages
---

import Mermaid from '@site/src/components/Mermaid';


# Pages

The OpenFing desktop app has 16 pages, accessible through a persistent sidebar. Each page focuses on a specific aspect of network monitoring and management.

## Routing

The app uses `HashRouter` from react-router-dom, meaning all routes are hash-based (e.g., `/#/devices`). This is the standard approach for Tauri apps since the webview loads from a custom protocol.

<Mermaid chart={`graph LR
    Sidebar["Sidebar Navigation"]
    subgraph "Routes"
        R1["/ → Dashboard"]
        R2["/devices → Devices"]
        R3["/devices/:ip → DeviceDetail"]
        R4["/topology → Topology"]
        R5["/presence → Presence"]
        R6["/timeline → Timeline"]
        R7["/speed → SpeedTest"]
        R8["/security → Security"]
        R9["/insights → Insights"]
        R10["/history → ScanHistory"]
        R11["/dns → DnsBenchmark"]
        R12["/traceroute → TraceroutePage"]
        R13["/health → HealthCheck"]
        R14["/parental → ParentalControls"]
        R15["/isp → IspBenchmark"]
        R16["/settings → Settings"]
    end
    Sidebar --> R1
    Sidebar --> R2
    Sidebar --> R4
    Sidebar --> R5
    Sidebar --> R6
    Sidebar --> R7
    Sidebar --> R8
    Sidebar --> R9
    Sidebar --> R10
    Sidebar --> R11
    Sidebar --> R12
    Sidebar --> R13
    Sidebar --> R14
    Sidebar --> R15
    Sidebar --> R16`} />

`DeviceDetail` (`/devices/:ip`) is the only page with a dynamic route parameter. It is not shown in the sidebar; users navigate to it by clicking a device in the Devices or Topology page.

---

## Dashboard (`/`)

The main landing page. It provides an at-a-glance overview of the network and controls to start scanning.

**UI elements:**
- **Interface selector** -- A dropdown listing all detected network interfaces (e.g., `eth0`, `wlan0`). Selecting an interface updates the scan target.
- **Scan button** -- Starts a network scan on the selected interface. Disabled while a scan is in progress.
- **Permission banner** -- Shown when the app lacks raw socket permissions (Linux only). Includes a "Grant Permission" button that triggers `pkexec` elevation.
- **Progress display** -- Shows the current scan phase, number of devices discovered, and a status message. Updates every 500ms during a scan.
- **Summary stats** -- Total devices found, online device count, gateway info.
- **Recent devices** -- A grid of recently discovered devices with type icons.
- **Quick actions** -- Links to Speed Test, Health Check, and other commonly used features.

**Tauri commands:** `get_interfaces`, `scan_network`, `get_scan_progress`, `check_scan_permissions`, `request_elevation`

---

## Devices (`/devices`)

A comprehensive view of all discovered devices on the network.

**UI elements:**
- **Search bar** -- Filters the device list by IP, hostname, MAC address, or vendor name.
- **Device table** -- Lists all devices with columns for IP, hostname, MAC, vendor, device type, status (online/offline), and response time. Each row is clickable to navigate to DeviceDetail.
- **Device type icons** -- Visual icons per device type: Router, Desktop, Smartphone, TV, Printer, Camera, Gamepad, Server, Storage.
- **Block/Unblock buttons** -- Inline action to block or unblock a device via ARP spoofing.
- **Export buttons** -- Export the device list as CSV or JSON. The CSV export handles escaping for values containing commas or quotes.

**Tauri commands:** `get_blocked_devices`

---

## DeviceDetail (`/devices/:ip`)

A detailed view of a single device, accessed by clicking a device in the Devices or Topology page.

**UI elements:**
- **Device info card** -- IP address, MAC address, hostname, vendor, device type, OS guess, online status, and round-trip time.
- **Open ports table** -- Lists all discovered open ports with protocol, state, service name, and banner information.
- **Services list** -- Detected services with version and extra info.
- **Deep scan button** -- Re-scans just this host to update its data.
- **Wake-on-LAN** -- Sends a WOL magic packet to wake the device. Shows success/failure feedback.
- **Custom port scan** -- Input field to specify comma-separated ports (e.g., `80,443,8080`) for targeted scanning.
- **Back button** -- Returns to the previous page.

**Tauri commands:** `wake_on_lan`, `scan_host` (via ScanContext)

---

## Topology (`/topology`)

An SVG-based network topology diagram showing how devices are connected.

**UI elements:**
- **Gateway node** -- The router/gateway device is displayed prominently at the top of the diagram.
- **Device grid** -- Other devices are arranged in a grid below the gateway, connected by lines.
- **Device type icons** -- Each node uses a color-coded icon based on its device type (Router, Desktop, Smartphone, etc.).
- **Clickable nodes** -- Clicking any device node navigates to its DeviceDetail page.
- **Type legend** -- A legend showing the discovered device types and their icon colors.

**Tauri commands:** None directly (consumes device data from ScanContext).

---

## Presence (`/presence`)

Tracks which devices are currently connected to the network (home) and which have left (away).

**UI elements:**
- **Device presence list** -- Shows all known devices with their current status (online/offline), last seen timestamp, and duration since last state change.
- **Status indicators** -- Green "Home" badge for online devices, red "Away" badge for offline devices.
- **Presence history** -- Clicking a device reveals its presence event history (online/offline transitions with timestamps).
- **Duration display** -- Shows how long a device has been in its current state (e.g., "Online for 3 hours").

**Tauri commands:** `get_all_presence`, `get_presence_history`

---

## Timeline (`/timeline`)

A chronological event feed showing what has happened on the network.

**UI elements:**
- **Event list** -- Scrollable list of events sorted by timestamp (newest first).
- **Event type icons** -- Each event has a colored icon: Wifi (online), WifiOff (offline), UserPlus (new device), AlertTriangle (latency spike), Globe (internet up/down).
- **Event badges** -- Color-coded labels: Online, Offline, New Device, Latency, Internet Down, Internet Up.
- **Timestamp formatting** -- Human-readable timestamps (e.g., "2 minutes ago", "Jan 15 at 3:42 PM").
- **Load more** -- Pagination button to fetch older events (50 events per page).

**Tauri commands:** `get_timeline`

---

## SpeedTest (`/speed`)

Measures internet download and upload speeds.

**UI elements:**
- **Start Test button** -- Initiates a speed test with a spinning indicator during the test.
- **Result display** -- Download speed (Mbps), upload speed (Mbps), ping (ms), and jitter (ms).
- **Server info** -- The speed test server used for the measurement.
- **History bar chart** -- A visual bar chart of past speed test results, showing download/upload speeds over time.
- **Aggregate stats** -- Average download, average upload, and best ping computed from history.

**Tauri commands:** `speed_test`, `get_speed_history`

---

## Security (`/security`)

Aggregates all security-related findings from the latest scan.

**UI elements:**
- **Summary badges** -- Total finding count with breakdown by severity: Critical (red), High (orange), Medium (yellow), Low (blue).
- **Security findings** -- Per-device security issues such as open risky ports, default credentials, and insecure services.
- **Router vulnerabilities** -- Router-specific findings like open admin panels, UPnP exposure, and known CVEs.
- **Camera findings** -- Detection of potential hidden cameras based on network indicators (vendor patterns, open video stream ports).
- **Finding cards** -- Each finding shows severity, title, description, and a recommendation for remediation.

**Tauri commands:** `get_security_findings`, `get_router_vulns`, `get_camera_findings` (all called in parallel via `Promise.all`)

---

## Insights (`/insights`)

Provides actionable network insights and recommendations, categorized by domain.

**UI elements:**
- **Insight cards** -- Each insight shows a category icon, severity badge, title, description, and recommendation.
- **Category icons** -- Shield (Security), Activity (Performance), Wifi (Reliability), Zap (Optimization).
- **Severity badges** -- Critical (red), Warning (orange), Suggestion (blue), Info (gray).
- **Filterable list** -- Insights can be filtered by category or severity.

**Tauri commands:** `get_network_insights`

---

## History (`/history`)

A log of all past network scans.

**UI elements:**
- **Scan history table** -- Lists past scans with timestamp, number of devices found, and scan duration.
- **Bar chart** -- A visual representation where each bar's height is proportional to the device count relative to the maximum.
- **Empty state** -- A message shown when no scan history exists yet.

**Tauri commands:** `get_scan_history`

---

## DnsBenchmark (`/dns`)

Benchmarks the latency of well-known DNS servers to find the fastest one for your network.

**UI elements:**
- **Domain input** -- A text field to specify the domain to query (defaults to `google.com`).
- **Run Benchmark button** -- Starts the benchmark with a loading spinner.
- **Results table** -- Shows each DNS server's average, minimum, and maximum latency in milliseconds, plus success rate.
- **Fastest server highlight** -- The DNS server with the lowest average latency is highlighted.

**Tauri commands:** `dns_benchmark`

---

## TraceroutePage (`/traceroute`)

Runs a traceroute to a target and visualizes the network hops.

**UI elements:**
- **Target input** -- A text field accepting an IP address or hostname. Supports Enter key to start.
- **Trace button** -- Starts the traceroute with a loading state.
- **Hop list** -- Each hop shows its hop number, IP address, hostname (if resolved), and round-trip time.
- **Total time** -- The total traceroute duration.

**Tauri commands:** `traceroute`

---

## HealthCheck (`/health`)

Runs a comprehensive network health assessment and displays a score with recommendations.

**UI elements:**
- **Score gauge** -- An SVG circular gauge showing the overall health score (0-100). Color-coded: Good (green, 80+), Fair (yellow, 50-79), Poor (red, below 50).
- **Category breakdown** -- Individual checks for DNS leak, DNS latency, MTU, packet loss, internet latency, internet jitter, and gateway reachability.
- **Recommendations** -- A list of actionable recommendations to improve network health.

**Tauri commands:** `network_health_check`

---

## ParentalControls (`/parental`)

Manages time-based access control rules for devices on the network.

**UI elements:**
- **Rule form** -- Select a device IP from the discovered devices, set block start hour (0-23), block end hour (0-23), and check the days of the week (Mon-Sun).
- **Add rule button** -- Creates the schedule rule and adds it to the list.
- **Rule list** -- Shows all existing rules with device IP, time range, days, and a delete button.
- **Enforcement** -- The background monitor automatically enforces these rules by ARP-blocking devices during their scheduled block windows.

**Tauri commands:** `get_schedule_rules`, `add_schedule_rule`, `remove_schedule_rule`

---

## IspBenchmark (`/isp`)

Measures ISP performance and tracks it over time.

**UI elements:**
- **Run Benchmark button** -- Starts a comprehensive ISP benchmark (download, upload, ping, jitter).
- **Current results** -- Download speed, upload speed, ping, and jitter for the latest test.
- **History list** -- Past benchmark records with timestamps.
- **Aggregate stats** -- Average download, average upload, and best ping from historical data.
- **ISP detection** -- Identifies the ISP name and public IP from the benchmark server.

**Tauri commands:** `run_isp_benchmark`, `get_isp_history`

---

## Settings (`/settings`)

Configures all application settings.

**UI elements:**
- **Theme selector** -- Choose between System, Light, or Dark theme. Changes apply immediately.
- **Scan configuration** -- Scan timeout (ms), port scan concurrency, extended port scanning toggle.
- **Auto-scan** -- Enable/disable automatic background scanning and set the interval (seconds).
- **Notifications** -- Toggle notifications for new devices.
- **Auto-block** -- Enable automatic blocking of unknown/new devices.
- **Email notifications** -- SMTP server, port, username, password, from/to addresses.
- **Webhook notifications** -- Webhook URL for HTTP-based alerts.
- **Database path** -- Custom path for the SQLite database file.
- **Parental controls** -- Daily time limit per device (minutes, 0 = unlimited).
- **Save button** -- Persists all settings to `~/.config/openfing/settings.json`.

**Tauri commands:** `get_settings`, `save_settings`

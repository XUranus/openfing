---
slug: /getting-started/quick-start
sidebar_position: 2
title: Quick Start
description: Run your first network scan with OpenFing and explore discovered devices.
---

import Mermaid from '@site/src/components/Mermaid';


# Quick Start

This guide walks you through launching OpenFing, running your first network scan, and understanding the results. By the end, you will know how to discover devices on your network, inspect their details, and use the key features.

## Launch the Desktop App

After completing the [Installation](./installation.md) guide, start the app:

```bash
# run from repository root
npm run dev
```

The Tauri window opens showing the **Dashboard** -- your central hub for network monitoring.

> **What you see:** The Dashboard displays a summary card area at the top (total devices, online count, network health) and a "Scan" button. If this is your first launch, the device list is empty.

## Run Your First Scan

### Via the Dashboard

1. Click the **Scan** button in the Dashboard header.
2. The app checks for raw socket permissions (on Linux, a polkit dialog may appear on first run -- approve it).
3. A progress indicator shows the scan phase (ARP discovery, ICMP sweep, DNS lookup, mDNS enrichment).
4. Within a few seconds, discovered devices appear in the list.

### What Happens During a Scan

<Mermaid chart={`flowchart TD
    START["Click Scan"] --> PERM{"Permissions OK?"}
    PERM -- No --> ELEVATE["Polkit Elevation Prompt"]
    ELEVATE --> PERM
    PERM -- Yes --> ARP["ARP Scan<br/>Discover hosts via raw ARP packets"]
    ARP --> ICMP["ICMP Ping Sweep<br/>Measure RTT, OS guess from TTL"]
    ICMP --> DNS["Reverse DNS<br/>Resolve hostnames"]
    DNS --> MDNS["mDNS Discovery<br/>Find AirPlay, Chromecast, etc."]
    MDNS --> GATEWAY["Mark Gateway Device"]
    GATEWAY --> FINGER["Fingerprinting<br/>Classify by MAC vendor, ports, banners"]
    FINGER --> PORTS["Port Scan<br/>Probe open ports on each host"]
    PORTS --> STORE["Persist to SQLite<br/>Update device list"]

    style START fill:#e8f5e9,stroke:#388e3c
    style FINGER fill:#fff3e0,stroke:#f57c00
    style STORE fill:#e1f5fe,stroke:#0288d1`} />

The scanner performs these steps in sequence:

1. **ARP Scan** -- Broadcasts ARP requests across your subnet to discover active hosts. This is the fastest and most reliable local discovery method.
2. **ICMP Ping Sweep** -- Pings every IP in the subnet to catch devices missed by ARP. Measures round-trip time and guesses the operating system from the TTL value.
3. **Reverse DNS** -- Queries your DNS server for hostnames of discovered IPs.
4. **mDNS Discovery** -- Listens for multicast DNS announcements (Apple AirPlay, Google Chromecast, printer services, etc.).
5. **Gateway Marking** -- Identifies and flags your router/gateway device.
6. **Fingerprinting** -- Classifies each device by its MAC vendor (OUI lookup), open ports, and service banners.
7. **Port Scanning** -- Probes common ports (24 by default, or 72 in extended mode) on each host to identify running services.
8. **Persistence** -- Saves all results to the SQLite database at `~/.config/openfing/openfing.db`.

## Understanding the Device List

After a scan, the device list shows every discovered host. Each row contains:

| Column | Description |
|--------|-------------|
| **IP Address** | The device's IPv4 address on your local network (e.g., `192.168.1.42`) |
| **MAC Address** | The hardware address, used for vendor lookup (e.g., `AA:BB:CC:DD:EE:FF`) |
| **Hostname** | The device name from DNS, mDNS, or NetBIOS (e.g., `LivingRoom-TV`) |
| **Vendor** | The manufacturer identified from the MAC OUI database (e.g., `Apple`, `Samsung`) |
| **Device Type** | Auto-classified type: Router, Desktop, Laptop, Smartphone, Tablet, SmartTV, Printer, IoT, Camera, GameConsole, Server, NetworkDevice, or Unknown |
| **Status** | Online (green), Offline (gray), or Unknown |
| **RTT** | Round-trip latency in milliseconds |

:::tip
Devices are classified automatically through a three-stage fingerprinting pipeline: MAC vendor lookup, port-based classification, and banner analysis. If a device shows as "Unknown," it may help to run an extended port scan for better identification.
:::

## Viewing Device Details

Click any device in the list to open the **Device Detail** page. This view shows:

### Ports and Services

A table of all open ports discovered on the device:

| Port | Protocol | State | Service | Banner |
|------|----------|-------|---------|--------|
| 22 | TCP | Open | SSH | OpenSSH 8.9 |
| 80 | TCP | Open | HTTP | nginx 1.24 |
| 443 | TCP | Open | HTTPS | -- |

Common port-to-service mappings include:
- **21** -- FTP
- **22** -- SSH
- **23** -- Telnet
- **25** -- SMTP
- **53** -- DNS
- **80** -- HTTP
- **443** -- HTTPS
- **445** -- SMB
- **3389** -- RDP
- **5900** -- VNC
- **8080** -- HTTP Proxy

### OS Guess

The operating system estimate derived from the ICMP TTL value and, when available, service banners. For example, a TTL of 64 suggests Linux, while 128 suggests Windows.

### Device Metadata

- **First seen / Last seen** timestamps
- **Whether the device is the gateway**
- **Whether it is the local machine** (your computer)

## Running a Speed Test

Navigate to the **Speed Test** page from the sidebar. Click **Start Test** to measure:

- **Download speed** (Mbps) -- how fast you can pull data from the internet
- **Upload speed** (Mbps) -- how fast you can push data
- **Ping** (ms) -- round-trip latency to the test server
- **Jitter** (ms) -- variation in ping, important for video calls and gaming

The speed test uses Cloudflare's servers (`speed.cloudflare.com`). Results are saved to the database so you can track performance over time.

> **What you see:** A large animated gauge showing real-time download/upload progress, followed by a results card with all four metrics.

## Security Scan Overview

The **Security** page scans your network for potential vulnerabilities:

- **Open port analysis** -- Flags devices with risky open ports (Telnet on 23, unencrypted FTP on 21, exposed databases, etc.)
- **Router vulnerability check** -- Tests your gateway for common router exploits
- **Camera detection** -- Identifies IP cameras and checks for default credentials
- **Severity ratings** -- Each finding is tagged as Low, Medium, High, or Critical with a recommended action

:::warning
Security findings are informational. Always verify and apply fixes carefully. OpenFing does not automatically patch or alter device configurations.
:::

## Network Topology View

The **Topology** page renders an interactive map of your network:

- Your **gateway/router** is displayed at the center
- All discovered **devices** branch out from the gateway
- Lines indicate connectivity, and device icons reflect the classified type
- Hover over any node to see IP, MAC, vendor, and status

> **What you see:** A graph visualization with your router in the middle, connected devices arranged around it, and color-coded status indicators (green for online, gray for offline).

## Other Key Pages

### Dashboard

The main overview showing device counts, network health, and recent events. This is your home base.

### Devices

The full device inventory with filtering and search. Filter by device type, status, or vendor.

### Presence

Tracks when devices join and leave your network over time. Useful for monitoring who is home.

### Timeline

A chronological feed of network events: new devices appearing, devices going offline, latency spikes, and internet connectivity changes.

### Insights

AI-powered analysis of your network health, unusual patterns, and optimization suggestions.

### History

View past scan results and track how your network has changed over days and weeks.

## Next Steps

Now that you have scanned your network and explored the results, learn how to customize OpenFing in the [Configuration](./configuration.md) guide -- including auto-scan intervals, notifications, parental controls, and more.

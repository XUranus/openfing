---
sidebar_position: 1
title: Architecture Overview
description: High-level architecture of OpenFing — a cross-platform network scanner built in Rust.
---

import Mermaid from '@site/src/components/Mermaid';


# Architecture Overview

OpenFing is an open-source, cross-platform network scanner and security tool. All business logic lives in a platform-agnostic Rust core (`crates/openfing-core`), while the desktop and Android apps share one React/TypeScript UI running inside Tauri v2.

## 3-Tier Architecture

<Mermaid chart={`graph TB
    subgraph "Tier 1 — UI"
        UI["Shared React + TypeScript UI<br/>(src/ — Desktop & Android)"]
        RPCClients["External Clients<br/>(optional HTTP API, 127.0.0.1:9821)"]
    end

    subgraph "Tier 2 — Command / Bridge Layer"
        TauriCmds["Tauri Commands<br/>(54 invoke handlers)"]
        RPCServer["Axum REST API<br/>(optional, localhost only)"]
        AndroidJNI["Android JNI Bridge<br/>(WifiHelper.kt via WifiManager)"]
    end

    subgraph "Tier 3 — Core Library (openfing-core)"
        Scanner["scanner<br/>ARP + ICMP + mDNS + UPnP/SSDP<br/>port scanning + TLS probe"]
        Fingerprint["fingerprint<br/>OUI DB + vendor inference<br/>ports + banners + models"]
        Network["network<br/>speed, traceroute, DNS, health<br/>wifi, blocker, insights, monitor"]
        Storage["storage<br/>SQLite via rusqlite"]
        Model["model<br/>Device, NetworkInterface<br/>DeviceType, Port, Insight"]
        Platform["platform<br/>interfaces + gateway detection"]
    end

    UI -->|tauri::invoke| TauriCmds
    RPCClients -->|HTTP /api/v1/*| RPCServer
    TauriCmds --> AndroidJNI

    TauriCmds --> Scanner
    TauriCmds --> Network
    TauriCmds --> Storage
    RPCServer --> Scanner
    RPCServer --> Storage
    AndroidJNI --> Network

    Scanner --> Model
    Scanner --> Platform
    Fingerprint --> Model
    Network --> Model
    Storage --> Model`} />

## Component Diagram

<Mermaid chart={`graph LR
    subgraph "openfing-core"
        direction TB
        model["model<br/>───────<br/>Device<br/>NetworkInterface<br/>DeviceType<br/>Port<br/>DeviceStatus"]

        scanner["scanner<br/>───────<br/>Scanner (orchestrator)<br/>arp / icmp / port<br/>mdns / ssdp / upnp / dhcp<br/>netbios / snmp / http_probe / tls_probe<br/>dns / security / router_vuln / camera_detect / privacy"]

        fingerprint["fingerprint<br/>───────<br/>oui::lookup_vendor (40k+ prefixes)<br/>infer_vendor_from_text<br/>enrich_vendors<br/>ports/banner/model classification"]

        network["network<br/>───────<br/>monitor, speed, latency, dns_bench<br/>traceroute, health, wifi, blocker<br/>bandwidth, quality, insights, notify, wol<br/>isp_bench"]

        storage["storage<br/>───────<br/>Database (SQLite)<br/>devices, ports, scan_history, events,<br/>speed_tests, presence_events, blocked_devices,<br/>schedule_rules, isp_records, automation_rules,<br/>daily_usage, bandwidth_samples"]

        platform["platform<br/>───────<br/>get_interfaces<br/>gateway detection<br/>Linux / macOS / Windows / Android"]
    end

    subgraph "openfing-desktop (src-tauri)"
        tauri_backend["Tauri Backend<br/>───────<br/>commands::scan (12)<br/>commands::scanner (1)<br/>commands::network (15)<br/>commands::security (5)<br/>commands::database (13)<br/>commands::settings (3)<br/>commands::automation (5)<br/>Monitor + optional Axum API"]
    end

    scanner --> model
    scanner --> fingerprint
    scanner --> platform
    network --> model
    storage --> model
    tauri_backend --> scanner
    tauri_backend --> network
    tauri_backend --> storage`} />

## Technology Choices

| Layer | Technology | Rationale |
|-------|-----------|-----------|
| **Core logic** | Rust | Memory safety without GC, parallel port scans/ICMP sweeps, single implementation shared by desktop and Android |
| **Async runtime** | Tokio | Concurrent discovery, probing, port scanning, background monitor and API server |
| **Desktop shell** | Tauri v2 | Native system webview, small binaries, direct Rust integration |
| **Android shell** | Tauri v2 mobile | Reuses the same React UI and Tauri commands; native Kotlin only for `WifiManager` via JNI |
| **Frontend** | React 18 + TypeScript + Vite | Shared UI, typography/i18n, responsive desktop + touch-friendly Android layout |
| **Database** | SQLite via rusqlite | Embedded, zero-config, bundled SQLite |
| **REST API** | Axum | Optional localhost-only integration API (disabled by default) |
| **Serialization** | Serde + JSON | All IPC, REST and SQLite data exchange |

## Design Principles

### 1. Core library is platform-agnostic

`openfing-core` contains no UI code. The `platform/` module abstracts interface enumeration and gateway detection; scanner probes feature-gate platform-specific behavior (raw sockets vs. rootless fallback, Android WiFi bridge).

### 2. UI is a thin shell

Both desktop and Android render the same `src/` React app. Every operation — scanning, fingerprinting, diagnostics, blocking, automation — is delegated to `openfing-core` via Tauri commands.

### 3. All logic lives in Rust

Port scanning, ARP/ICMP discovery, TLS certificate inspection, fingerprinting, monitoring, speed/DNS/traceroute diagnostics, ARP blocking and schedule enforcement are implemented in Rust.

### 4. Graceful degradation per platform

- **Desktop** uses raw sockets for ARP/ICMP when capabilities are available, with a rootless fallback.
- **Android** has no raw-socket access; it uses UDP/TCP/ICMP probing and runtime heuristics, and reads `WifiManager` via JNI for WiFi scans and connected-AP BSSID vendor hints.
- **Android vendor inference** compensates for unavailable client MACs using mDNS/UPnP/SSDP/HTTP/SNMP/TLS certificate and model heuristics.

### 5. Shared state via `Arc<Mutex<T>>`

`ScannerState` holds the latest results, database connection, monitor events, scan progress, settings directory, optional ARP blocker and scan lock/cancel flag. Tauri commands, the REST API and the background monitor share this state.

## Concurrency Model

<Mermaid chart={`graph TB
    subgraph "Tauri Process"
        MainThread["Main Thread<br/>(Tauri event loop)"]
        BackgroundMonitor["Background Monitor<br/>(tauri::async_runtime::spawn)"]
        APITask["Optional REST API Task<br/>(spawned on Tauri runtime)"]
        TauriCmds["Tauri Command Handlers<br/>(async)"]
    end

    SharedState["SharedState<br/>Arc&lt;Mutex&lt;...&gt;&gt;<br/>───────<br/>last_results: Vec&lt;Device&gt;<br/>db: Option&lt;Database&gt;<br/>monitor_events: Vec&lt;MonitorEvent&gt;<br/>scan_lock / scan_cancel<br/>blocker: Option&lt;ArpBlocker&gt;<br/>networks: HashMap&lt;String, NetworkResult&gt;"]

    MainThread --> SharedState
    BackgroundMonitor --> SharedState
    APITask --> SharedState
    TauriCmds --> SharedState`} />

- **Tauri commands** run as async tasks on Tauri's Tokio runtime.
- **Background monitor** is spawned during `setup()` and runs periodic scans when enabled, with event detection, persistence, automation and parental-control enforcement.
- **REST API** is optional (`api_enabled` in settings, default `false`); it binds to `127.0.0.1` only and restarts when settings change.
- **Scan mutual exclusion** uses a scan lock plus cooperative cancellation (`cancel_scan` / `cancel_speed_test`).

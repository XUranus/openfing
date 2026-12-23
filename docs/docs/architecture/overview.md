---
sidebar_position: 1
title: Architecture Overview
description: High-level architecture of OpenFing — a cross-platform network scanner built in Rust.
---

import Mermaid from '@site/src/components/Mermaid';


# Architecture Overview

OpenFing is an open-source, cross-platform network scanner and security tool. Its architecture follows a strict **3-tier design** where all business logic lives in a platform-agnostic Rust core, and UI layers are thin shells that delegate every operation to the core.

## 3-Tier Architecture

<Mermaid chart={`graph TB
    subgraph "Tier 1 — UI"
        DesktopUI["Desktop Frontend<br/>(React + TypeScript + Vite)"]
        MobileUI["Mobile Frontend<br/>(Flutter + Dart)"]
        RPCClients["External Clients<br/>(HTTP localhost:9821)"]
    end

    subgraph "Tier 2 — Command / Bridge Layer"
        TauriCmds["Tauri Commands<br/>(40+ invoke handlers)"]
        RPCServer["Axum HTTP RPC Server<br/>(REST on localhost:9821)"]
        FFIBridge["FFI Bridge<br/>(C-ABI from openfing-ffi)"]
    end

    subgraph "Tier 3 — Core Library (openfing-core)"
        Scanner["scanner<br/>ARP + ICMP + mDNS<br/>port scanning"]
        Fingerprint["fingerprint<br/>OUI + ports + banners"]
        Network["network<br/>speed, traceroute, DNS<br/>blocker, monitor"]
        Storage["storage<br/>SQLite via rusqlite"]
        Model["model<br/>Device, NetworkInterface<br/>DeviceType, Port"]
        Platform["platform<br/>linux.rs / macos.rs<br/>windows.rs"]
    end

    DesktopUI -->|tauri::invoke| TauriCmds
    MobileUI -->|dart:ffi| FFIBridge
    RPCClients -->|HTTP POST /api/*| RPCServer

    TauriCmds --> Scanner
    TauriCmds --> Network
    TauriCmds --> Storage
    RPCServer --> Scanner
    RPCServer --> Network
    RPCServer --> Storage
    FFIBridge --> Scanner
    FFIBridge --> Network
    FFIBridge --> Storage

    Scanner --> Model
    Scanner --> Platform
    Fingerprint --> Model
    Network --> Model
    Storage --> Model`} />

## Component Diagram

The following diagram shows every major subsystem and how they relate.

<Mermaid chart={`graph LR
    subgraph "openfing-core"
        direction TB
        model["model<br/>───────<br/>Device<br/>NetworkInterface<br/>DeviceType<br/>Port<br/>DeviceStatus"]

        scanner["scanner<br/>───────<br/>Scanner (orchestrator)<br/>arp::scan_subnet<br/>icmp::ping_sweep<br/>port::scan_common_ports<br/>mdns::discover_services<br/>dns::reverse_lookup<br/>security::analyze_all<br/>router_vuln::analyze_all_routers<br/>camera_detect::detect_cameras"]

        fingerprint["fingerprint<br/>───────<br/>oui::lookup_vendor<br/>ports::classify_by_ports<br/>banner::classify_by_banner<br/>identify_device"]

        network["network<br/>───────<br/>monitor::NetworkMonitor<br/>speed::run_speed_test<br/>latency::measure_latency<br/>dns_bench::run_dns_benchmark<br/>traceroute::traceroute<br/>blocker::ArpBlocker<br/>isp_bench::run_isp_benchmark<br/>bandwidth::read_all_interface_stats<br/>health::run_health_check<br/>notify::send_email<br/>insights::generate_insights<br/>wol::send_wol"]

        storage["storage<br/>───────<br/>Database (SQLite)<br/>8 tables: devices, ports,<br/>scan_history, events,<br/>speed_tests, presence_events,<br/>blocked_devices, schedule_rules,<br/>isp_records"]

        platform["platform<br/>───────<br/>linux::get_gateways<br/>macos::get_gateways<br/>windows::get_default_gateway<br/>get_interfaces (shared)"]
    end

    subgraph "openfing-ffi"
        ffi["FFI Layer<br/>───────<br/>openfing_init<br/>openfing_scan<br/>openfing_scan_host<br/>openfing_speed_test<br/>openfing_get_interfaces<br/>openfing_free_string<br/>openfing_db_open / close"]
    end

    subgraph "openfing-desktop (Tauri)"
        tauri_backend["Tauri Backend<br/>───────<br/>commands::scanner (25+ handlers)<br/>commands::network (7 handlers)<br/>commands::settings (2 handlers)<br/>commands::rpc (Axum HTTP server)<br/>Background Monitor (tokio loop)"]
    end

    scanner --> model
    scanner --> fingerprint
    scanner --> platform
    network --> model
    storage --> model
    ffi --> scanner
    ffi --> network
    ffi --> storage
    tauri_backend --> scanner
    tauri_backend --> network
    tauri_backend --> storage`} />

## Technology Choices

| Layer | Technology | Rationale |
|-------|-----------|-----------|
| **Core logic** | Rust | Memory safety without GC, zero-cost abstractions, fearless concurrency for parallel port scans and ICMP sweeps. The `pnet` crate provides cross-platform raw packet access. |
| **Async runtime** | Tokio | Industry-standard async runtime for Rust. Powers concurrent ARP scans, ping sweeps, port scans, and the background monitor loop. |
| **Desktop shell** | Tauri v2 | Native webview (not bundled Chromium like Electron). Small binary size (~5 MB vs ~150 MB). Rust backend integrates directly with the workspace crate. |
| **Desktop frontend** | React + TypeScript + Vite | Fast HMR during development, strong type safety, rich ecosystem of chart/graph libraries for network visualization. |
| **Mobile shell** | Flutter 3 | Single codebase for iOS and Android. Material Design widgets out of the box. Dart FFI allows direct calls into Rust's C-ABI exports. |
| **Database** | SQLite via rusqlite | Embedded, zero-config, single-file database. `bundled` feature compiles SQLite from source — no system dependency. Sufficient for local scan history and device records. |
| **HTTP server** | Axum | Tower-based, async-native HTTP framework for the localhost RPC server. Allows external tools (scripts, automation) to control OpenFing over HTTP. |
| **Serialization** | Serde + JSON | Universal interchange format. All cross-boundary data (Tauri commands, FFI, RPC, DB storage) is serialized as JSON. |

## Design Principles

### 1. Core library is platform-agnostic

`openfing-core` contains zero platform-specific UI code. The `platform/` module abstracts OS differences (gateway detection, raw socket access) behind a uniform `get_interfaces()` function. The core compiles on Linux, macOS, Windows, Android, and iOS.

### 2. UI is a thin shell

The desktop frontend and mobile app contain no scanning logic. Every operation — from network scanning to speed testing to parental control enforcement — is delegated to the Rust core. The UI is responsible only for rendering state and forwarding user actions as invocations or FFI calls.

### 3. All logic lives in Rust

Port scanning, ARP discovery, ICMP probing, device fingerprinting, event monitoring, speed testing, DNS benchmarking, traceroute, ARP blocking, schedule enforcement — all implemented in Rust. This ensures consistent behavior across platforms and eliminates bugs from duplicated logic in TypeScript/Dart.

### 4. JSON is the universal data format

Every boundary — Tauri invoke, FFI (C strings containing JSON), HTTP RPC, SQLite storage — uses JSON serialization via Serde. This simplifies debugging (all traffic is human-readable) and avoids complex FFI struct marshalling.

### 5. Shared state via `Arc<Mutex<T>>`

The Tauri backend and RPC server share a `ScannerState` containing `Arc<Mutex<...>>` handles to the latest scan results, database connection, monitor events, and ARP blocker. Both the Tauri command handlers and the Axum RPC handlers read from and write to the same state.

## Concurrency Model

<Mermaid chart={`graph TB
    subgraph "Tauri Process"
        MainThread["Main Thread<br/>(Tauri event loop)"]
        BackgroundMonitor["Background Monitor<br/>(tokio::spawn, periodic scan)"]
        RPCThread["RPC Server Thread<br/>(dedicated tokio runtime)"]
        TauriCmds["Tauri Command Handlers<br/>(async, run on Tauri runtime)"]
    end

    SharedState["SharedState<br/>Arc&lt;Mutex&lt;ScannerState&gt;&gt;<br/>───────<br/>last_results: Vec&lt;Device&gt;<br/>db: Option&lt;Database&gt;<br/>monitor_events: Vec&lt;MonitorEvent&gt;<br/>blocker: Option&lt;ArpBlocker&gt;<br/>networks: HashMap&lt;NetworkResult&gt;"]

    MainThread --> SharedState
    BackgroundMonitor --> SharedState
    RPCThread --> SharedState
    TauriCmds --> SharedState`} />

- **Tauri commands** execute as async tasks on Tauri's built-in Tokio runtime.
- **Background monitor** is spawned once during `setup()` via `tauri::async_runtime::spawn` and loops indefinitely with a configurable sleep interval (default 60 seconds).
- **RPC server** runs on its own thread with a dedicated `tokio::runtime::Runtime`, since Tauri's `setup` hook is synchronous and no reactor is available at that point.
- All three access the same `ScannerState` through `Arc<Mutex<T>>` guards, with locks held only for the duration of the operation (R6: release DB lock as soon as done).

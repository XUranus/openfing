// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::{scanner, network, settings, rpc};
use chrono::Timelike;
use openfing_core::{fingerprint, network::NetworkMonitor, platform, scanner::Scanner as ScannerEngine};
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::TrayIconBuilder;
use tauri::Manager;
use tracing_subscriber;

/// Start a background task that periodically scans the network and emits events.
/// Runs on Tauri's tokio runtime (no extra Runtime needed).
fn start_background_monitor(state: scanner::ScannerState) {
    tauri::async_runtime::spawn(async move {
        let mut monitor = NetworkMonitor::new();

        loop {
            // Read ALL settings once per cycle (R12: avoid multiple disk reads)
            let app_settings = {
                let settings_dir = state.settings_dir.lock()
                    .map(|g| g.clone())
                    .unwrap_or_else(|_| std::path::PathBuf::from("."));
                let settings_path = settings_dir.join("settings.json");
                if settings_path.exists() {
                    std::fs::read_to_string(&settings_path)
                        .ok()
                        .and_then(|s| serde_json::from_str::<settings::AppSettings>(&s).ok())
                } else {
                    None
                }
            };

            let interval_secs = app_settings.as_ref().map(|s| s.auto_scan_interval_secs).unwrap_or(60);
            let effective_interval = if interval_secs == 0 { 60 } else { interval_secs };
            tokio::time::sleep(tokio::time::Duration::from_secs(effective_interval)).await;

            // Get the first available interface
            let interfaces = match platform::get_interfaces() {
                Ok(ifaces) => ifaces,
                Err(e) => {
                    tracing::warn!("Monitor: failed to get interfaces: {}", e);
                    continue;
                }
            };

            let iface = match interfaces.into_iter().find(|i| !i.is_loopback) {
                Some(i) => i,
                None => continue,
            };

            // Scan
            let config = scanner::build_scan_config(&state);
            let scanner_inst = ScannerEngine::with_config(iface, config);
            let mut devices = match scanner_inst.full_scan().await {
                Ok(d) => d,
                Err(e) => {
                    tracing::warn!("Monitor: scan failed: {}", e);
                    continue;
                }
            };

            // Fingerprint
            fingerprint::fingerprint_all(&mut devices);

            // Detect events
            let events = monitor.update(devices.clone());

            // Always update last_results with fresh scan data
            let mut last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
            *last = devices.clone();
            drop(last);

            // Push events to shared state
            if !events.is_empty() {
                let mut evts = state.monitor_events.lock().unwrap_or_else(|e| e.into_inner());
                evts.extend(events.clone());
                if evts.len() > 1000 {
                    let drain_count = evts.len() - 1000;
                    evts.drain(..drain_count);
                }
            }

            // Persist to DB — release lock as soon as done (R6)
            {
                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(ref db) = *db_guard {
                    if let Err(e) = db.save_devices(&devices) {
                        tracing::warn!("Monitor: failed to save devices: {}", e);
                    }
                    for event in &events {
                        let ip_str = event.ip().map(|ip| ip.to_string());
                        let detail = Some(event.description());
                        let _ = db.record_event(event.event_type(), ip_str.as_deref(), detail.as_deref());
                    }
                    for event in &events {
                        match event {
                            openfing_core::network::MonitorEvent::DeviceOnline { ip, hostname, .. } => {
                                let mac_str = devices.iter().find(|d| d.ip == *ip)
                                    .and_then(|d| d.mac.as_ref().map(|m| m.to_string()));
                                let _ = db.record_presence(&ip.to_string(), mac_str.as_deref(), hostname.as_deref(), "online");
                            }
                            openfing_core::network::MonitorEvent::DeviceOffline { ip, hostname, .. } => {
                                let _ = db.record_presence(&ip.to_string(), None, hostname.as_deref(), "offline");
                            }
                            openfing_core::network::MonitorEvent::NewDevice { ip, mac, hostname, .. } => {
                                let _ = db.record_presence(&ip.to_string(), mac.as_deref(), hostname.as_deref(), "online");
                            }
                            _ => {}
                        }
                    }
                }
            } // DB lock released here

            // Auto-block unknown devices (R3: engage ARP blocker)
            if app_settings.as_ref().map(|s| s.auto_block_unknown).unwrap_or(false) {
                for event in &events {
                    if let openfing_core::network::MonitorEvent::NewDevice { ip, mac, hostname, .. } = event {
                        let already_blocked = {
                            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                            db_guard.as_ref()
                                .and_then(|db| db.get_blocked_devices().ok())
                                .map(|b| b.iter().any(|d| d.ip == ip.to_string()))
                                .unwrap_or(false)
                        };

                        if !already_blocked {
                            // Save to DB
                            {
                                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                                if let Some(ref db) = *db_guard {
                                    let _ = db.block_device(&ip.to_string(), mac.as_deref(), "auto-block");
                                    let name = hostname.as_deref().unwrap_or("unknown");
                                    let _ = db.record_event("auto_block", Some(&ip.to_string()),
                                        Some(&format!("Auto-blocked new device: {} ({})", name, ip)));
                                    tracing::info!("Monitor: auto-blocked new device {} ({})", name, ip);
                                }
                            }
                            // Engage ARP blocker
                            if let Ok(blocker_guard) = state.blocker.lock() {
                                if let Some(ref blocker) = *blocker_guard {
                                    if let Some(mac_str) = mac.as_ref() {
                                        if let Some(mac_addr) = openfing_core::network::blocker::parse_mac(mac_str) {
                                            blocker.block(*ip, mac_addr);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // Enforce schedule rules (R1+R4: ARP blocker + local time)
            {
                // Use local time for schedule evaluation
                let now_local = chrono::Local::now();
                let hour = now_local.hour() as i32;
                let day_name = now_local.format("%a").to_string(); // "Mon", "Tue", etc.

                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(ref db) = *db_guard {
                    if let Ok(active_rules) = db.get_active_schedule_rules(hour, &day_name) {
                        let active_ips: std::collections::HashSet<String> = active_rules.iter()
                            .map(|r| r.device_ip.clone())
                            .collect();

                        // Block devices with active rules
                        for rule in &active_rules {
                            let _ = db.block_device(&rule.device_ip, None, "schedule");
                            // Engage ARP blocker
                            if let Ok(blocker_guard) = state.blocker.lock() {
                                if let Some(ref blocker) = *blocker_guard {
                                    if let Ok(ip_addr) = rule.device_ip.parse::<std::net::IpAddr>() {
                                        // We need the MAC from last_results
                                        let mac = {
                                            let last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
                                            last.iter().find(|d| d.ip == ip_addr)
                                                .and_then(|d| d.mac.as_ref().and_then(|m| openfing_core::network::blocker::parse_mac(&m.to_string())))
                                        };
                                        if let Some(mac_addr) = mac {
                                            blocker.block(ip_addr, mac_addr);
                                        }
                                    }
                                }
                            }
                        }

                        // R2: Unblock devices whose schedule has expired
                        let schedule_blocked: Vec<String> = db.get_blocked_devices()
                            .unwrap_or_default()
                            .into_iter()
                            .filter(|d| d.reason.as_deref() == Some("schedule"))
                            .map(|d| d.ip)
                            .collect();

                        for ip_str in schedule_blocked {
                            if !active_ips.contains(&ip_str) {
                                let _ = db.unblock_device(&ip_str);
                                if let Ok(ip_addr) = ip_str.parse::<std::net::IpAddr>() {
                                    if let Ok(blocker_guard) = state.blocker.lock() {
                                        if let Some(ref blocker) = *blocker_guard {
                                            blocker.unblock(&ip_addr);
                                        }
                                    }
                                }
                                tracing::info!("Monitor: schedule-unblocked {}", ip_str);
                            }
                        }
                    }
                }
            } // DB lock released
        }
    });
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("openfing=info,warn")
        .init();

    // Determine DB path: use settings_dir/openfing.db
    let home = std::env::var_os("HOME").unwrap_or_default();
    let config_dir = std::path::PathBuf::from(&home).join(".config").join("openfing");
    let db_path = config_dir.join("openfing.db");

    // Read settings to get custom db_path if configured
    let settings_path = config_dir.join("settings.json");
    let effective_db_path = if settings_path.exists() {
        std::fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str::<settings::AppSettings>(&s).ok())
            .map(|s| {
                if s.db_path.is_empty() || s.db_path == "openfing.db" {
                    db_path.to_string_lossy().to_string()
                } else {
                    s.db_path
                }
            })
            .unwrap_or_else(|| db_path.to_string_lossy().to_string())
    } else {
        db_path.to_string_lossy().to_string()
    };

    let scanner_state = scanner::ScannerState::new(&effective_db_path);

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(scanner_state.clone())
        .invoke_handler(tauri::generate_handler![
            scanner::check_scan_permissions,
            scanner::request_elevation,
            scanner::get_interfaces,
            scanner::scan_network,
            scanner::scan_host,
            scanner::scan_custom_ports,
            scanner::get_security_findings,
            scanner::get_router_vulns,
            scanner::scan_udp_ports,
            scanner::get_scan_history,
            scanner::get_monitor_events,
            scanner::get_scan_progress,
            scanner::get_timeline,
            scanner::get_camera_findings,
            scanner::get_speed_history,
            scanner::get_presence_history,
            scanner::get_all_presence,
            scanner::block_device,
            scanner::unblock_device,
            scanner::get_blocked_devices,
            scanner::add_schedule_rule,
            scanner::remove_schedule_rule,
            scanner::get_schedule_rules,
            scanner::run_isp_benchmark,
            scanner::get_isp_history,
            scanner::get_bandwidth_stats,
            scanner::get_network_report,
            scanner::get_network_insights,
            scanner::get_networks,
            scanner::scan_interface,
            network::speed_test,
            network::get_network_info,
            network::wake_on_lan,
            network::dns_benchmark,
            network::traceroute,
            network::network_health_check,
            network::send_test_notification,
            settings::get_settings,
            settings::save_settings,
        ])
        .setup(move |app| {
            // Use Tauri's path resolver for consistent settings directory
            let settings_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| {
                    let home = std::env::var_os("HOME").unwrap_or_default();
                    std::path::PathBuf::from(home).join(".config").join("openfing")
                });

            // Update ScannerState's settings_dir to match Tauri's resolved path
            if let Ok(mut dir) = scanner_state.settings_dir.lock() {
                *dir = settings_dir.clone();
            }

            // Start HTTP RPC server; store handle for graceful shutdown on exit
            let _rpc_handle = rpc::start_rpc_server(scanner_state.clone(), settings_dir);

            // Start background network monitor (scans every 60 seconds)
            start_background_monitor(scanner_state.clone());

            // Create system tray menu
            let scan_item = MenuItemBuilder::with_id("scan", "Scan Network").build(app)?;
            let show_item = MenuItemBuilder::with_id("show", "Show Window").build(app)?;
            let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;

            let menu = MenuBuilder::new(app)
                .item(&scan_item)
                .item(&show_item)
                .separator()
                .item(&quit_item)
                .build()?;

            // Build tray icon
            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("OpenFing - Network Scanner")
                .on_menu_event(move |app, event| {
                    match event.id().as_ref() {
                        "scan" => {
                            // Trigger a scan via the scanner state
                            tracing::info!("Tray: scan requested");
                        }
                        "show" => {
                            if let Some(window) = app.get_webview_window("main") {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                        "quit" => {
                            app.exit(0);
                        }
                        _ => {}
                    }
                })
                .build(app)?;

            // Leak the handle so it lives for the app lifetime.
            Box::leak(Box::new(_rpc_handle));

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

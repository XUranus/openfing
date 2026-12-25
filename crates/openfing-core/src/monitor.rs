//! Background network monitor.
//!
//! Periodically scans the network, detects device events, persists to SQLite,
//! auto-blocks unknown devices, and enforces schedule rules.

use crate::automation::{ResolvedAction, Trigger};
use crate::model::{Device, DeviceStatus};
use crate::network::blocker::parse_mac;
use crate::network::notify::{send_email, send_webhook, EmailConfig, WebhookConfig};
use crate::network::MonitorEvent;
use crate::platform;
use crate::state::{self, ensure_blocker, ScannerState};
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

/// Spawn the background monitor task (requires an active Tokio runtime).
pub fn start(state: ScannerState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(run(state))
}

/// Run the background monitor loop. The Tauri app spawns this via
/// `tauri::async_runtime::spawn`.
pub async fn run(state: ScannerState) {
    run_with_interface(state, None).await;
}

/// Run the background monitor loop using a specific interface (name or IP).
/// When `interface_selector` is `None`, the first non-loopback active interface
/// is chosen automatically, matching the desktop behaviour.
pub async fn run_with_interface(state: ScannerState, interface_selector: Option<String>) {
    let mut monitor = crate::network::NetworkMonitor::new();

    // Seed the monitor with devices from the DB so the first scan does not
    // treat every known device as "new" and spam notifications.
    {
        let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref db) = *db_guard {
            match db.get_all_devices() {
                Ok(existing) if !existing.is_empty() => {
                    tracing::info!(
                        "Monitor: seeded with {} existing devices from DB",
                        existing.len()
                    );
                    monitor.seed(existing);
                }
                Ok(_) => tracing::info!("Monitor: no existing devices in DB, starting fresh"),
                Err(e) => tracing::warn!("Monitor: failed to load existing devices: {}", e),
            }
        }
    }

    let mut first_cycle = true;
    let mut last_cycle_at: Option<std::time::Instant> = None;
    let mut auto_scan_announced = false;
    loop {
        let app_settings = state::load_app_settings(&state);
        // 0 means auto scanning is disabled ("Off (manual only)"); the monitor
        // still runs local schedule/time-limit enforcement and speed tests.
        let scan_enabled = app_settings.auto_scan_interval_secs > 0;
        let interval_secs = if scan_enabled {
            app_settings.auto_scan_interval_secs.clamp(10, 86_400)
        } else {
            60
        };
        let delay = if first_cycle {
            first_cycle = false;
            if scan_enabled {
                Duration::from_secs(2)
            } else {
                Duration::from_secs(5)
            }
        } else {
            Duration::from_secs(interval_secs)
        };
        tokio::time::sleep(delay).await;

        let (devices, events) = if scan_enabled {
            if !auto_scan_announced {
                auto_scan_announced = true;
                tracing::info!(
                    "Monitor: periodic auto scan enabled every {}s",
                    interval_secs
                );
            }
            let interfaces = match platform::get_interfaces() {
                Ok(ifaces) => ifaces,
                Err(e) => {
                    tracing::warn!("Monitor: failed to get interfaces: {}", e);
                    continue;
                }
            };

            let iface = match &interface_selector {
                Some(selector) => {
                    let selector = selector.trim();
                    let found = interfaces
                        .iter()
                        .find(|i| i.name == selector || i.ip.to_string() == selector);
                    if found.is_none() {
                        tracing::warn!(
                            "Monitor: configured interface '{}' not found (available: {})",
                            selector,
                            interfaces
                                .iter()
                                .map(|i| i.name.as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        );
                        continue;
                    }
                    found.cloned()
                }
                None => interfaces.into_iter().find(|i| !i.is_loopback && i.is_up),
            };
            let Some(iface) = iface else { continue };

            // scan_network_for_monitor handles timeouts, locking, fingerprinting,
            // merging and persistence of the merged (including offline) device list.
            let devices = match state::scan_network_for_monitor(iface.clone(), &state).await {
                Ok(d) => d,
                Err(e) => {
                    if e.contains("in progress") {
                        tracing::debug!("Monitor: skipping scan cycle: {}", e);
                        continue;
                    }
                    tracing::warn!("Monitor: scan failed: {}", e);
                    continue;
                }
            };
            let events = monitor.update(devices.clone());
            (devices, events)
        } else {
            if !auto_scan_announced {
                auto_scan_announced = true;
                tracing::info!("Monitor: periodic auto scan disabled (manual scans only)");
            }
            (Vec::new(), Vec::new())
        };

        // Push events to shared state
        if !events.is_empty() {
            let mut evts = state
                .monitor_events
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            evts.extend(events.clone());
            if evts.len() > 1000 {
                let drain_count = evts.len() - 1000;
                evts.drain(..drain_count);
            }
        }

        // Persist events and presence transitions
        {
            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref db) = *db_guard {
                for event in &events {
                    let ip_str = event.ip().map(|ip| ip.to_string());
                    let detail = Some(event.description());
                    let _ =
                        db.record_event(event.event_type(), ip_str.as_deref(), detail.as_deref());
                }
                for event in &events {
                    match event {
                        MonitorEvent::DeviceOnline { ip, hostname, .. } => {
                            let mac_str = devices
                                .iter()
                                .find(|d| d.ip == *ip)
                                .and_then(|d| d.mac.as_ref().map(|m| m.to_string()));
                            let _ = db.record_presence(
                                &ip.to_string(),
                                mac_str.as_deref(),
                                hostname.as_deref(),
                                "online",
                            );
                        }
                        MonitorEvent::DeviceOffline { ip, hostname, .. } => {
                            let mac_str = devices
                                .iter()
                                .find(|d| d.ip == *ip)
                                .and_then(|d| d.mac.as_ref().map(|m| m.to_string()));
                            let _ = db.record_presence(
                                &ip.to_string(),
                                mac_str.as_deref(),
                                hostname.as_deref(),
                                "offline",
                            );
                        }
                        MonitorEvent::NewDevice {
                            ip, mac, hostname, ..
                        } => {
                            let _ = db.record_presence(
                                &ip.to_string(),
                                mac.as_deref(),
                                hostname.as_deref(),
                                "online",
                            );
                        }
                        _ => {}
                    }
                }
            }
        }

        // Dispatch notifications
        {
            let email_cfg = EmailConfig {
                enabled: app_settings.email_enabled,
                smtp_server: app_settings.smtp_server.clone(),
                smtp_port: app_settings.smtp_port,
                smtp_username: app_settings.smtp_username.clone(),
                smtp_password: app_settings.smtp_password.clone(),
                from_address: app_settings.email_from.clone(),
                to_address: app_settings.email_to.clone(),
                use_tls: true,
            };
            let webhook_cfg = WebhookConfig {
                enabled: app_settings.webhook_enabled,
                url: app_settings.webhook_url.clone(),
                secret: None,
            };

            for event in &events {
                let should_notify = match event {
                    MonitorEvent::NewDevice { .. } => app_settings.notify_new_devices,
                    MonitorEvent::DeviceOffline { .. } => app_settings.notify_device_offline,
                    MonitorEvent::DeviceOnline { .. } => app_settings.notify_device_online,
                    MonitorEvent::InternetDown { .. } => app_settings.notify_internet_down,
                    MonitorEvent::InternetUp { .. } => false,
                    _ => false,
                };
                if !should_notify {
                    continue;
                }

                let et = event.event_type().to_string();
                let msg_owned = event.description();
                let email = email_cfg.clone();
                let webhook = webhook_cfg.clone();

                tokio::spawn(async move {
                    if email.enabled {
                        let subject = format!("OpenFing: {et}");
                        if let Err(e) = send_email(&email, &subject, &msg_owned).await {
                            tracing::warn!("Email notification failed: {}", e);
                        }
                    }
                    if webhook.enabled {
                        if let Err(e) = send_webhook(&webhook, &et, &msg_owned).await {
                            tracing::warn!("Webhook notification failed: {}", e);
                        }
                    }
                });
            }
        }

        // Evaluate automation rules
        {
            let rules = {
                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                db_guard
                    .as_ref()
                    .and_then(|db| db.get_automation_rules().ok())
                    .unwrap_or_default()
            };

            if !rules.is_empty() {
                let device_map: HashMap<IpAddr, Device> = {
                    let last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
                    last.iter().map(|d| (d.ip, d.clone())).collect()
                };

                for event in &events {
                    let trigger = match event {
                        MonitorEvent::NewDevice { .. } => Trigger::NewDevice,
                        MonitorEvent::DeviceOffline { .. } => Trigger::DeviceOffline,
                        MonitorEvent::DeviceOnline { .. } => Trigger::DeviceOnline,
                        MonitorEvent::InternetDown { .. } => Trigger::InternetDown,
                        MonitorEvent::InternetUp { .. } => Trigger::InternetUp,
                        _ => continue,
                    };
                    let online_like = matches!(
                        event,
                        MonitorEvent::NewDevice { .. } | MonitorEvent::DeviceOnline { .. }
                    );

                    let event_ip = event.ip();
                    let device_ref = event_ip.and_then(|ip| device_map.get(&ip).cloned());

                    for rule in &rules {
                        let is_metric_trigger = matches!(
                            rule.trigger,
                            Trigger::PortOpen { .. } | Trigger::LatencyAbove { .. }
                        );
                        let matched = if is_metric_trigger {
                            online_like
                                && rule.condition_matches_device(device_ref.as_ref())
                                && rule.metric_trigger_matches(device_ref.as_ref())
                        } else {
                            rule.matches(&trigger, device_ref.as_ref())
                        };
                        if !matched {
                            continue;
                        }

                        let ip = match event_ip {
                            Some(ip) => ip,
                            None => continue,
                        };
                        let mac = device_ref
                            .as_ref()
                            .and_then(|d| d.mac.as_ref().map(|m| m.to_string()));
                        let hostname = device_ref.as_ref().and_then(|d| d.hostname.clone());
                        let resolved = rule.resolve(ip, mac.as_deref(), hostname.as_deref());

                        match resolved {
                            ResolvedAction::Block {
                                ip: block_ip,
                                mac: block_mac,
                            } => {
                                {
                                    let db_guard =
                                        state.db.lock().unwrap_or_else(|e| e.into_inner());
                                    if let Some(ref db) = *db_guard {
                                        let _ = db.block_device(
                                            &block_ip.to_string(),
                                            block_mac.as_deref(),
                                            "automation",
                                        );
                                    }
                                }
                                if let Some(mac_str) = block_mac {
                                    if let Some(mac_addr) = parse_mac(&mac_str) {
                                        if ensure_blocker(&state) {
                                            if let Ok(blocker_guard) = state.blocker.lock() {
                                                if let Some(ref blocker) = *blocker_guard {
                                                    blocker.block(block_ip, mac_addr);
                                                }
                                            }
                                        }
                                    }
                                }
                                tracing::info!(
                                    "Automation: rule '{}' blocked {}",
                                    rule.name,
                                    block_ip
                                );
                            }
                            ResolvedAction::Notify { message } => {
                                let email = EmailConfig {
                                    enabled: app_settings.email_enabled,
                                    smtp_server: app_settings.smtp_server.clone(),
                                    smtp_port: app_settings.smtp_port,
                                    smtp_username: app_settings.smtp_username.clone(),
                                    smtp_password: app_settings.smtp_password.clone(),
                                    from_address: app_settings.email_from.clone(),
                                    to_address: app_settings.email_to.clone(),
                                    use_tls: true,
                                };
                                let webhook = WebhookConfig {
                                    enabled: app_settings.webhook_enabled,
                                    url: app_settings.webhook_url.clone(),
                                    secret: None,
                                };
                                let msg = message.clone();
                                let rule_name = rule.name.clone();
                                tokio::spawn(async move {
                                    if email.enabled {
                                        let subject = format!("OpenFing Rule: {rule_name}");
                                        let _ = send_email(&email, &subject, &msg).await;
                                    }
                                    if webhook.enabled {
                                        let _ = send_webhook(&webhook, &rule_name, &msg).await;
                                    }
                                });
                            }
                            ResolvedAction::Webhook {
                                url,
                                event: evt,
                                message: msg,
                            } => {
                                let webhook = WebhookConfig {
                                    enabled: true,
                                    url,
                                    secret: None,
                                };
                                tokio::spawn(async move {
                                    let _ = send_webhook(&webhook, &evt, &msg).await;
                                });
                            }
                            ResolvedAction::Log {
                                event_type,
                                ip: log_ip,
                                detail,
                            } => {
                                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                                if let Some(ref db) = *db_guard {
                                    let _ = db.record_event(
                                        &event_type,
                                        log_ip.as_deref(),
                                        Some(&detail),
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }

        // Auto-block unknown devices
        if app_settings.auto_block_unknown {
            for event in &events {
                if let MonitorEvent::NewDevice {
                    ip, mac, hostname, ..
                } = event
                {
                    let device_info = {
                        let last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
                        last.iter().find(|d| d.ip == *ip).cloned()
                    };
                    // Never auto-block the gateway or local host.
                    if device_info
                        .as_ref()
                        .map(|d| d.is_gateway || d.is_local)
                        .unwrap_or(false)
                    {
                        continue;
                    }

                    let already_blocked = {
                        let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                        db_guard
                            .as_ref()
                            .and_then(|db| db.get_blocked_devices().ok())
                            .map(|b| b.iter().any(|d| d.ip == ip.to_string()))
                            .unwrap_or(false)
                    };

                    if !already_blocked {
                        {
                            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                            if let Some(ref db) = *db_guard {
                                let _ =
                                    db.block_device(&ip.to_string(), mac.as_deref(), "auto-block");
                                let name = hostname.as_deref().unwrap_or("unknown");
                                let _ = db.record_event(
                                    "auto_block",
                                    Some(&ip.to_string()),
                                    Some(&format!("Auto-blocked new device: {name} ({ip})")),
                                );
                                tracing::info!(
                                    "Monitor: auto-blocked new device {} ({})",
                                    name,
                                    ip
                                );
                            }
                        }
                        if ensure_blocker(&state) {
                            if let Ok(blocker_guard) = state.blocker.lock() {
                                if let Some(ref blocker) = *blocker_guard {
                                    if let Some(mac_str) = mac.as_ref() {
                                        if let Some(mac_addr) = parse_mac(mac_str) {
                                            blocker.block(*ip, mac_addr);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Enforce schedule rules
        {
            use chrono::Timelike;
            let now_local = chrono::Local::now();
            let hour = now_local.hour() as i32;
            let day_name = now_local.format("%a").to_string();

            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref db) = *db_guard {
                if let Ok(active_rules) = db.get_active_schedule_rules(hour, &day_name) {
                    let active_ips: std::collections::HashSet<String> =
                        active_rules.iter().map(|r| r.device_ip.clone()).collect();

                    for rule in &active_rules {
                        let _ = db.block_device(&rule.device_ip, None, "schedule");
                        if let Ok(ip_addr) = rule.device_ip.parse::<IpAddr>() {
                            let mac = {
                                let last =
                                    state.last_results.lock().unwrap_or_else(|e| e.into_inner());
                                last.iter().find(|d| d.ip == ip_addr).and_then(|d| {
                                    d.mac.as_ref().and_then(|m| parse_mac(&m.to_string()))
                                })
                            };
                            if let Some(mac_addr) = mac {
                                if ensure_blocker(&state) {
                                    if let Ok(blocker_guard) = state.blocker.lock() {
                                        if let Some(ref blocker) = *blocker_guard {
                                            blocker.block(ip_addr, mac_addr);
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let schedule_blocked: Vec<String> = db
                        .get_blocked_devices()
                        .unwrap_or_default()
                        .into_iter()
                        .filter(|d| d.reason.as_deref() == Some("schedule"))
                        .map(|d| d.ip)
                        .collect();

                    for ip_str in schedule_blocked {
                        if !active_ips.contains(&ip_str) {
                            let _ = db.unblock_device(&ip_str);
                            if let Ok(ip_addr) = ip_str.parse::<IpAddr>() {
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
        }

        // Daily internet time limits (parental controls)
        {
            let day = chrono::Local::now().format("%Y-%m-%d").to_string();
            let elapsed_secs = last_cycle_at.map(|t| t.elapsed().as_secs()).unwrap_or(0);
            last_cycle_at = Some(std::time::Instant::now());

            let online_remote: Vec<Device> = {
                let last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
                last.iter()
                    .filter(|d| d.status == DeviceStatus::Online && !d.is_local && !d.is_gateway)
                    .cloned()
                    .collect()
            };

            let limit_secs = (app_settings.daily_time_limit_mins as u64).saturating_mul(60);
            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref db) = *db_guard {
                if elapsed_secs > 0 {
                    for device in &online_remote {
                        let _ = db.add_daily_usage(&device.ip.to_string(), &day, elapsed_secs);
                    }
                }
                let usage = db.get_daily_usage_map(&day).unwrap_or_default();
                let blocked = db.get_blocked_devices().unwrap_or_default();

                if limit_secs > 0 {
                    for device in &online_remote {
                        let ip_str = device.ip.to_string();
                        let used = usage.get(&ip_str).copied().unwrap_or(0);
                        let already = blocked
                            .iter()
                            .any(|b| b.ip == ip_str && b.reason.as_deref() == Some("daily_limit"));
                        if used >= limit_secs && !already {
                            let mac = device.mac.as_ref().map(|m| m.to_string());
                            let _ = db.block_device(&ip_str, mac.as_deref(), "daily_limit");
                            let _ = db.record_event(
                                "daily_limit",
                                Some(&ip_str),
                                Some(&format!(
                                    "Daily time limit reached ({} min)",
                                    app_settings.daily_time_limit_mins
                                )),
                            );
                            if let Some(mac_str) = mac.as_deref() {
                                if let Some(mac_addr) = parse_mac(mac_str) {
                                    if ensure_blocker(&state) {
                                        if let Ok(blocker_guard) = state.blocker.lock() {
                                            if let Some(ref blocker) = *blocker_guard {
                                                blocker.block(device.ip, mac_addr);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Lift daily-limit blocks when the limit no longer applies
                for b in blocked
                    .iter()
                    .filter(|b| b.reason.as_deref() == Some("daily_limit"))
                {
                    let used = usage.get(&b.ip).copied().unwrap_or(0);
                    if limit_secs == 0 || used < limit_secs {
                        let _ = db.unblock_device(&b.ip);
                        if let Ok(ip_addr) = b.ip.parse::<IpAddr>() {
                            if let Ok(blocker_guard) = state.blocker.lock() {
                                if let Some(ref blocker) = *blocker_guard {
                                    blocker.unblock(&ip_addr);
                                }
                            }
                        }
                    }
                }
            }
        }

        // Auto speed test
        if app_settings.auto_speed_test_enabled {
            let should_run = {
                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(ref db) = *db_guard {
                    match db.get_last_speed_test_timestamp() {
                        Ok(Some(last_ts)) => {
                            let interval_secs = app_settings
                                .auto_speed_test_interval_hours
                                .saturating_mul(3600);
                            let now = crate::utils::now_epoch();
                            now.saturating_sub(last_ts) >= interval_secs
                        }
                        Ok(None) => true,
                        Err(_) => false,
                    }
                } else {
                    false
                }
            };

            if should_run {
                tracing::info!("Monitor: running auto speed test");
                match crate::network::speed::run_speed_test().await {
                    Ok(result) => {
                        let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(ref db) = *db_guard {
                            let _ = db.record_speed_test(
                                result.download_mbps,
                                result.upload_mbps,
                                result.ping_ms,
                                result.jitter_ms,
                                &result.server,
                            );
                            let _ = db.record_event(
                                "auto_speed_test",
                                None,
                                Some(&format!(
                                    "↓{:.1} ↑{:.1} Mbps, ping {:.0}ms",
                                    result.download_mbps, result.upload_mbps, result.ping_ms
                                )),
                            );
                        }
                        tracing::info!(
                            "Monitor: auto speed test done — ↓{:.1} ↑{:.1} Mbps",
                            result.download_mbps,
                            result.upload_mbps
                        );
                    }
                    Err(e) => tracing::warn!("Monitor: auto speed test failed: {}", e),
                }
            }
        }

        // Record per-device bandwidth samples
        {
            let devices = state
                .last_results
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .clone();
            let online_remote: Vec<Device> = devices
                .iter()
                .filter(|d| d.status == DeviceStatus::Online && !d.is_local)
                .cloned()
                .collect();
            if !online_remote.is_empty() {
                let interface_name = platform::get_interfaces()
                    .ok()
                    .and_then(|ifaces| match &interface_selector {
                        Some(selector) => ifaces
                            .into_iter()
                            .find(|i| i.name == *selector || i.ip.to_string() == *selector)
                            .map(|i| i.name),
                        None => ifaces
                            .into_iter()
                            .find(|i| !i.is_loopback && i.is_up)
                            .map(|i| i.name),
                    })
                    .unwrap_or_else(|| "eth0".to_string());
                let samples = crate::network::bandwidth::measure_device_bandwidth(
                    &interface_name,
                    &online_remote,
                );
                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(ref db) = *db_guard {
                    for sample in &samples {
                        if sample.rx_bytes_per_sec > 0.0 || sample.tx_bytes_per_sec > 0.0 {
                            let _ = db.record_bandwidth_sample(
                                &sample.ip,
                                sample.rx_bytes_per_sec,
                                sample.tx_bytes_per_sec,
                            );
                        }
                    }
                }
            }
        }
    }
}

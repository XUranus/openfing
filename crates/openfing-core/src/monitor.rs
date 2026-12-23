//! Background network monitor.
//!
//! Periodically scans the network, detects device events, persists to SQLite,
//! auto-blocks unknown devices, and enforces schedule rules.

use crate::fingerprint;
use crate::model::{Device, DeviceType};
use crate::network::blocker::parse_mac;
use crate::network::MonitorEvent;
use crate::platform;
use crate::scanner::Scanner;
use crate::settings;
use crate::state::{ScannerState, build_scan_config};

/// Start a background task that periodically scans the network.
/// Returns a JoinHandle that can be aborted to stop the monitor.
pub fn start(state: ScannerState) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut monitor = crate::network::NetworkMonitor::new();

        // Seed the monitor with devices from the DB so the first scan
        // doesn't treat every device as "new" and spam notifications.
        {
            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref db) = *db_guard {
                match db.get_all_devices() {
                    Ok(existing) if !existing.is_empty() => {
                        tracing::info!("Monitor: seeded with {} existing devices from DB", existing.len());
                        monitor.seed(existing);
                    }
                    Ok(_) => {
                        tracing::info!("Monitor: no existing devices in DB, starting fresh");
                    }
                    Err(e) => {
                        tracing::warn!("Monitor: failed to load existing devices: {}", e);
                    }
                }
            }
        }

        loop {
            // Read ALL settings once per cycle
            let app_settings = {
                let settings_dir = state.settings_dir.lock()
                    .map(|g| g.clone())
                    .unwrap_or_else(|_| std::path::PathBuf::from("."));
                settings::load_settings(&settings_dir)
            };

            let interval_secs = app_settings.auto_scan_interval_secs;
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
            let config = build_scan_config(&state);
            let scanner_inst = Scanner::with_config(iface, config);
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

            // Merge last_results: preserve enriched fields from old results
            // that the monitor scan may not have populated (vendor, hostname,
            // device_type, os_guess, open_ports, services, probe data, etc.)
            {
                let mut last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
                let old_map: std::collections::HashMap<std::net::IpAddr, &Device> =
                    last.iter().map(|d| (d.ip, d)).collect();

                for device in &mut devices {
                    if let Some(old) = old_map.get(&device.ip) {
                        // Preserve enriched fields the monitor scan may not have populated
                        if device.vendor.is_none() { device.vendor = old.vendor.clone(); }
                        if device.hostname.is_none() { device.hostname = old.hostname.clone(); }
                        if device.device_type == DeviceType::Unknown { device.device_type = old.device_type.clone(); }
                        if device.os_guess.is_none() { device.os_guess = old.os_guess.clone(); }
                        if device.open_ports.is_empty() { device.open_ports = old.open_ports.clone(); }
                        if device.services.is_empty() { device.services = old.services.clone(); }
                        if device.netbios_name.is_none() { device.netbios_name = old.netbios_name.clone(); }
                        if device.snmp_sys_descr.is_none() { device.snmp_sys_descr = old.snmp_sys_descr.clone(); }
                        if device.upnp_friendly_name.is_none() { device.upnp_friendly_name = old.upnp_friendly_name.clone(); }
                        if device.upnp_model_name.is_none() { device.upnp_model_name = old.upnp_model_name.clone(); }
                        if device.upnp_device_type.is_none() { device.upnp_device_type = old.upnp_device_type.clone(); }
                        if device.http_server.is_none() { device.http_server = old.http_server.clone(); }
                        if device.http_title.is_none() { device.http_title = old.http_title.clone(); }
                        if device.device_model.is_none() { device.device_model = old.device_model.clone(); }
                        // Preserve user-set custom fields (never overwritten by scans)
                        device.custom_name = old.custom_name.clone();
                        device.notes = old.notes.clone();
                        // Preserve first_seen from the older record
                        if old.first_seen < device.first_seen {
                            device.first_seen = old.first_seen;
                        }
                    }
                }
                *last = devices.clone();
            }

            // Push events to shared state
            if !events.is_empty() {
                let mut evts = state.monitor_events.lock().unwrap_or_else(|e| e.into_inner());
                evts.extend(events.clone());
                if evts.len() > 1000 {
                    let drain_count = evts.len() - 1000;
                    evts.drain(..drain_count);
                }
            }

            // Persist to DB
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
                            MonitorEvent::DeviceOnline { ip, hostname, .. } => {
                                let mac_str = devices.iter().find(|d| d.ip == *ip)
                                    .and_then(|d| d.mac.as_ref().map(|m| m.to_string()));
                                let _ = db.record_presence(&ip.to_string(), mac_str.as_deref(), hostname.as_deref(), "online");
                            }
                            MonitorEvent::DeviceOffline { ip, hostname, .. } => {
                                let _ = db.record_presence(&ip.to_string(), None, hostname.as_deref(), "offline");
                            }
                            MonitorEvent::NewDevice { ip, mac, hostname, .. } => {
                                let _ = db.record_presence(&ip.to_string(), mac.as_deref(), hostname.as_deref(), "online");
                            }
                            _ => {}
                        }
                    }
                }
            }

            // Dispatch notifications
            {
                use crate::network::notify::{send_email, send_webhook};

                let email_cfg = crate::network::notify::EmailConfig {
                    enabled: app_settings.email_enabled,
                    smtp_server: app_settings.smtp_server.clone(),
                    smtp_port: app_settings.smtp_port,
                    smtp_username: app_settings.smtp_username.clone(),
                    smtp_password: app_settings.smtp_password.clone(),
                    from_address: app_settings.email_from.clone(),
                    to_address: app_settings.email_to.clone(),
                    use_tls: true,
                };
                let webhook_cfg = crate::network::notify::WebhookConfig {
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
                        MonitorEvent::InternetUp { .. } => false, // No notification for recovery
                        _ => false,
                    };

                    if !should_notify { continue; }

                    let et = event.event_type().to_string();
                    let msg = event.description();
                    let email = email_cfg.clone();
                    let webhook = webhook_cfg.clone();
                    let msg_owned = msg.to_string();

                    tokio::spawn(async move {
                        if email.enabled {
                            let subject = format!("OpenFing: {}", et);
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
                use crate::automation::{ResolvedAction, Trigger};
                use crate::network::notify::{send_email, send_webhook};

                let rules = {
                    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                    db_guard.as_ref()
                        .and_then(|db| db.get_automation_rules().ok())
                        .unwrap_or_default()
                };

                if !rules.is_empty() {
                    // Build device lookup map once (avoid repeated lock acquisition)
                    let device_map: std::collections::HashMap<std::net::IpAddr, Device> = {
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

                        let event_ip = event.ip();
                        let device_ref = event_ip.and_then(|ip| {
                            device_map.get(&ip).cloned()
                        });

                        for rule in &rules {
                            if !rule.matches(&trigger, device_ref.as_ref()) {
                                continue;
                            }

                            let ip = match event_ip {
                                Some(ip) => ip,
                                None => continue,
                            };
                            let mac = device_ref.as_ref().and_then(|d| d.mac.as_ref().map(|m| m.to_string()));
                            let hostname = device_ref.as_ref().and_then(|d| d.hostname.clone());
                            let resolved = rule.resolve(ip, mac.as_deref(), hostname.as_deref());

                            match resolved {
                                ResolvedAction::Block { ip: block_ip, mac: block_mac } => {
                                    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                                    if let Some(ref db) = *db_guard {
                                        let _ = db.block_device(&block_ip.to_string(), block_mac.as_deref(), "automation");
                                    }
                                    if let Some(mac_str) = block_mac {
                                        if let Some(mac_addr) = parse_mac(&mac_str) {
                                            if let Ok(blocker_guard) = state.blocker.lock() {
                                                if let Some(ref blocker) = *blocker_guard {
                                                    blocker.block(block_ip, mac_addr);
                                                }
                                            }
                                        }
                                    }
                                    tracing::info!("Automation: rule '{}' blocked {}", rule.name, block_ip);
                                }
                                ResolvedAction::Notify { message } => {
                                    let email = crate::network::notify::EmailConfig {
                                        enabled: app_settings.email_enabled,
                                        smtp_server: app_settings.smtp_server.clone(),
                                        smtp_port: app_settings.smtp_port,
                                        smtp_username: app_settings.smtp_username.clone(),
                                        smtp_password: app_settings.smtp_password.clone(),
                                        from_address: app_settings.email_from.clone(),
                                        to_address: app_settings.email_to.clone(),
                                        use_tls: true,
                                    };
                                    let webhook = crate::network::notify::WebhookConfig {
                                        enabled: app_settings.webhook_enabled,
                                        url: app_settings.webhook_url.clone(),
                                        secret: None,
                                    };
                                    let msg = message.clone();
                                    let rule_name = rule.name.clone();
                                    tokio::spawn(async move {
                                        if email.enabled {
                                            let subject = format!("OpenFing Rule: {}", rule_name);
                                            let _ = send_email(&email, &subject, &msg).await;
                                        }
                                        if webhook.enabled {
                                            let _ = send_webhook(&webhook, &rule_name, &msg).await;
                                        }
                                    });
                                }
                                ResolvedAction::Webhook { url, event: evt, message: msg } => {
                                    let webhook = crate::network::notify::WebhookConfig {
                                        enabled: true,
                                        url,
                                        secret: None,
                                    };
                                    tokio::spawn(async move {
                                        let _ = send_webhook(&webhook, &evt, &msg).await;
                                    });
                                }
                                ResolvedAction::Log { event_type, ip: log_ip, detail } => {
                                    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                                    if let Some(ref db) = *db_guard {
                                        let _ = db.record_event(&event_type, log_ip.as_deref(), Some(&detail));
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
                    if let MonitorEvent::NewDevice { ip, mac, hostname, .. } = event {
                        let already_blocked = {
                            let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                            db_guard.as_ref()
                                .and_then(|db| db.get_blocked_devices().ok())
                                .map(|b| b.iter().any(|d| d.ip == ip.to_string()))
                                .unwrap_or(false)
                        };

                        if !already_blocked {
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

            // Enforce schedule rules
            {
                use chrono::Timelike;
                let now_local = chrono::Local::now();
                let hour = now_local.hour() as i32;
                let day_name = now_local.format("%a").to_string();

                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(ref db) = *db_guard {
                    if let Ok(active_rules) = db.get_active_schedule_rules(hour, &day_name) {
                        let active_ips: std::collections::HashSet<String> = active_rules.iter()
                            .map(|r| r.device_ip.clone())
                            .collect();

                        for rule in &active_rules {
                            let _ = db.block_device(&rule.device_ip, None, "schedule");
                            if let Ok(blocker_guard) = state.blocker.lock() {
                                if let Some(ref blocker) = *blocker_guard {
                                    if let Ok(ip_addr) = rule.device_ip.parse::<std::net::IpAddr>() {
                                        let mac = {
                                            let last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
                                            last.iter().find(|d| d.ip == ip_addr)
                                                .and_then(|d| d.mac.as_ref().and_then(|m| parse_mac(&m.to_string())))
                                        };
                                        if let Some(mac_addr) = mac {
                                            blocker.block(ip_addr, mac_addr);
                                        }
                                    }
                                }
                            }
                        }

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
            }

            // Auto speed test
            if app_settings.auto_speed_test_enabled {
                let should_run = {
                    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(ref db) = *db_guard {
                        match db.get_last_speed_test_timestamp() {
                            Ok(Some(last_ts)) => {
                                let interval_secs = app_settings.auto_speed_test_interval_hours * 3600;
                                let now = crate::utils::now_epoch();
                                now.saturating_sub(last_ts) >= interval_secs
                            }
                            Ok(None) => true, // Never ran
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
                                let _ = db.record_event("auto_speed_test", None,
                                    Some(&format!("↓{:.1} ↑{:.1} Mbps, ping {:.0}ms",
                                        result.download_mbps, result.upload_mbps, result.ping_ms)));
                            }
                            tracing::info!("Monitor: auto speed test done — ↓{:.1} ↑{:.1} Mbps",
                                result.download_mbps, result.upload_mbps);
                        }
                        Err(e) => {
                            tracing::warn!("Monitor: auto speed test failed: {}", e);
                        }
                    }
                }
            }

            // Record per-device bandwidth samples
            {
                let devices = state.last_results.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                if !devices.is_empty() {
                    let iface = platform::get_interfaces()
                        .ok()
                        .and_then(|ifaces| ifaces.into_iter().find(|i| !i.is_loopback && i.is_up))
                        .map(|i| i.name)
                        .unwrap_or_else(|| "eth0".to_string());
                    let samples = crate::network::bandwidth::measure_device_bandwidth(&iface, &devices);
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
    })
}

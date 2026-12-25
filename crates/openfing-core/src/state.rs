//! Shared scanner state, scan progress, and scan configuration.
//!
//! This module provides the core state management used by both the kernel
//! HTTP server and the Tauri desktop app.

use crate::fingerprint;
use crate::model::*;
use crate::network::blocker::ArpBlocker;
use crate::network::MonitorEvent;
use crate::scanner::{ScanConfig, Scanner};
use crate::settings::{self, AppSettings};
use crate::storage::Database;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// Scan progress information (exposed to frontend)
#[derive(Debug, Clone, serde::Serialize)]
pub struct ScanProgress {
    pub phase: String,
    pub discovered: usize,
    pub message: String,
}

/// Per-network scan results
#[derive(Debug, Clone, serde::Serialize)]
pub struct NetworkResult {
    pub interface: NetworkInterface,
    pub devices: Vec<Device>,
    pub last_scan: u64,
}

/// Permission check result
#[derive(Debug, Clone, serde::Serialize)]
pub struct PermissionStatus {
    pub has_permission: bool,
    pub needs_elevation: bool,
}

/// Elevation result
#[derive(Debug, Clone, serde::Serialize)]
pub struct ElevationResult {
    pub success: bool,
    pub needs_restart: bool,
}

/// Presence status for a device
#[derive(Debug, Clone, serde::Serialize)]
pub struct PresenceStatusEntry {
    pub ip: std::net::IpAddr,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub is_online: bool,
    pub since: Option<u64>,
}

/// Shared scanner state (clonable via Arc for HTTP RPC server)
#[derive(Clone)]
pub struct ScannerState {
    pub last_results: Arc<Mutex<Vec<Device>>>,
    pub networks: Arc<Mutex<HashMap<String, NetworkResult>>>,
    pub db: Arc<Mutex<Option<Database>>>,
    pub monitor_events: Arc<Mutex<Vec<MonitorEvent>>>,
    pub settings_dir: Arc<Mutex<PathBuf>>,
    pub scan_progress: Arc<Mutex<Option<ScanProgress>>>,
    pub blocker: Arc<Mutex<Option<ArpBlocker>>>,
    /// Serializes full network scans across manual, API and monitor paths.
    pub scan_lock: Arc<tokio::sync::Mutex<()>>,
    /// Cooperative cancellation flag for the active scan.
    pub scan_cancel: Arc<AtomicBool>,
}

impl ScannerState {
    /// Build state using the legacy default settings directory.
    /// Prefer `new_with_config_dir` so settings share the app config directory.
    pub fn new(db_path: &str) -> Self {
        let fallback = PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
            .join(".config")
            .join("openfing");
        Self::new_with_config_dir(db_path, &fallback)
    }

    /// Build state with the same config directory used by the Tauri settings commands.
    pub fn new_with_config_dir(db_path: &str, config_dir: &std::path::Path) -> Self {
        let (db, initial_devices) = if db_path.is_empty() {
            (None, Vec::new())
        } else {
            match Database::open(std::path::Path::new(db_path)) {
                Ok(db) => {
                    let mut devices = db.get_all_devices().unwrap_or_default();
                    crate::fingerprint::enrich_vendors(&mut devices);
                    tracing::info!("Loaded {} devices from database", devices.len());
                    (Some(db), devices)
                }
                Err(e) => {
                    tracing::warn!("Failed to open database at {}: {}", db_path, e);
                    (None, Vec::new())
                }
            }
        };

        Self {
            last_results: Arc::new(Mutex::new(initial_devices)),
            networks: Arc::new(Mutex::new(HashMap::new())),
            db: Arc::new(Mutex::new(db)),
            monitor_events: Arc::new(Mutex::new(Vec::new())),
            settings_dir: Arc::new(Mutex::new(config_dir.to_path_buf())),
            scan_progress: Arc::new(Mutex::new(None)),
            blocker: Arc::new(Mutex::new(None)),
            scan_lock: Arc::new(tokio::sync::Mutex::new(())),
            scan_cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl Default for ScannerState {
    fn default() -> Self {
        Self {
            last_results: Arc::new(Mutex::new(Vec::new())),
            networks: Arc::new(Mutex::new(HashMap::new())),
            db: Arc::new(Mutex::new(None)),
            monitor_events: Arc::new(Mutex::new(Vec::new())),
            settings_dir: Arc::new(Mutex::new(
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".config")
                    .join("openfing"),
            )),
            scan_progress: Arc::new(Mutex::new(None)),
            blocker: Arc::new(Mutex::new(None)),
            scan_lock: Arc::new(tokio::sync::Mutex::new(())),
            scan_cancel: Arc::new(AtomicBool::new(false)),
        }
    }
}

/// Build ScanConfig from stored settings
pub fn build_scan_config(state: &ScannerState) -> ScanConfig {
    let settings_dir = state
        .settings_dir
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| PathBuf::from("."));
    let settings = settings::load_settings(&settings_dir);
    ScanConfig {
        scan_timeout_ms: settings.scan_timeout_ms,
        port_scan_concurrency: settings.port_scan_concurrency,
        use_extended_ports: settings.use_extended_ports,
    }
}

/// Load app settings using the shared settings directory.
pub fn load_app_settings(state: &ScannerState) -> AppSettings {
    let settings_dir = state
        .settings_dir
        .lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| PathBuf::from("."));
    settings::load_settings(&settings_dir)
}

/// Merge one freshly scanned device with its previous record, preserving
/// user-editable fields and info the scan could not re-discover.
pub fn merge_device(old: &Device, mut new: Device) -> Device {
    if new.mac.is_none() {
        new.mac = old.mac.clone();
    }
    if new.hostname.is_none() {
        new.hostname = old.hostname.clone();
    }
    if new.vendor.is_none() {
        new.vendor = old.vendor.clone();
    }
    if new.vendor.is_none() {
        if let Some(mac) = &new.mac {
            if let Some(oui) = mac.oui() {
                new.vendor = crate::fingerprint::oui::lookup_vendor(oui);
            }
        }
    }
    if new.device_type == DeviceType::Unknown {
        new.device_type = old.device_type.clone();
    }
    if new.os_guess.is_none() {
        new.os_guess = old.os_guess.clone();
    }
    if new.netbios_name.is_none() {
        new.netbios_name = old.netbios_name.clone();
    }
    if new.snmp_sys_descr.is_none() {
        new.snmp_sys_descr = old.snmp_sys_descr.clone();
    }
    if new.upnp_friendly_name.is_none() {
        new.upnp_friendly_name = old.upnp_friendly_name.clone();
    }
    if new.upnp_model_name.is_none() {
        new.upnp_model_name = old.upnp_model_name.clone();
    }
    if new.upnp_device_type.is_none() {
        new.upnp_device_type = old.upnp_device_type.clone();
    }
    if new.http_server.is_none() {
        new.http_server = old.http_server.clone();
    }
    if new.http_title.is_none() {
        new.http_title = old.http_title.clone();
    }
    if new.device_model.is_none() {
        new.device_model = old.device_model.clone();
    }
    if !new.is_openfing_agent && old.is_openfing_agent {
        new.is_openfing_agent = true;
    }
    if new.agent_id.is_none() {
        new.agent_id = old.agent_id.clone();
    }
    if new.agent_version.is_none() {
        new.agent_version = old.agent_version.clone();
    }
    if new.open_ports.is_empty() && new.status == DeviceStatus::Offline {
        new.open_ports = old.open_ports.clone();
        new.services = old.services.clone();
    }
    new.custom_name = old.custom_name.clone();
    new.notes = old.notes.clone();
    if old.first_seen < new.first_seen {
        new.first_seen = old.first_seen;
    }
    new
}

/// Merge a full scan result into the known device list.
/// Devices that disappeared are retained with status Offline.
pub fn merge_scan_results(existing: &[Device], found: Vec<Device>) -> Vec<Device> {
    let mut merged: Vec<Device> = Vec::with_capacity(existing.len().max(found.len()));
    let found_ips: std::collections::HashSet<std::net::IpAddr> =
        found.iter().map(|d| d.ip).collect();

    for device in found {
        let combined = match existing.iter().find(|o| o.ip == device.ip) {
            Some(old) => merge_device(old, device),
            None => device,
        };
        merged.push(combined);
    }

    for old in existing {
        if !found_ips.contains(&old.ip) {
            let mut offline = old.clone();
            offline.status = DeviceStatus::Offline;
            merged.push(offline);
        }
    }

    merged
}

/// Ensure an ARP blocker exists for the active interface (best effort).
pub fn ensure_blocker(state: &ScannerState) -> bool {
    if state.blocker.lock().map(|g| g.is_some()).unwrap_or(false) {
        return true;
    }

    let interfaces = match crate::platform::get_interfaces() {
        Ok(ifaces) => ifaces,
        Err(_) => return false,
    };
    let iface = match interfaces
        .into_iter()
        .find(|i| !i.is_loopback && i.gateway.is_some())
    {
        Some(i) => i,
        None => return false,
    };
    match ArpBlocker::new(iface) {
        Ok(mut blocker) => {
            blocker.start();
            if let Ok(mut guard) = state.blocker.lock() {
                *guard = Some(blocker);
                return true;
            }
            false
        }
        Err(e) => {
            tracing::warn!("Could not initialize ARP blocker: {}", e);
            false
        }
    }
}

/// Set scan progress (shared state update)
pub fn set_progress(state: &ScannerState, phase: &str, discovered: usize, message: &str) {
    let mut progress = state
        .scan_progress
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *progress = Some(ScanProgress {
        phase: phase.to_string(),
        discovered,
        message: message.to_string(),
    });
}

/// Clear scan progress
pub fn clear_progress(state: &ScannerState) {
    let mut progress = state
        .scan_progress
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *progress = None;
}

/// Request cancellation of the currently running scan.
pub fn cancel_scan(state: &ScannerState) {
    state.scan_cancel.store(true, Ordering::SeqCst);
}

/// Check if we have permission to create raw sockets (needed for ARP scan)
pub fn check_scan_permissions() -> PermissionStatus {
    #[cfg(target_os = "android")]
    {
        // Android: rootless scanning via /proc/net/arp + TCP connect is always available
        return PermissionStatus {
            has_permission: true,
            needs_elevation: false,
        };
    }

    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        let result =
            unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be()) };
        if result >= 0 {
            unsafe {
                libc::close(result);
            }
            return PermissionStatus {
                has_permission: true,
                needs_elevation: false,
            };
        }
        PermissionStatus {
            has_permission: false,
            needs_elevation: true,
        }
    }

    #[cfg(target_os = "macos")]
    {
        let result = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
        if result >= 0 {
            unsafe {
                libc::close(result);
            }
            return PermissionStatus {
                has_permission: true,
                needs_elevation: false,
            };
        }
        let is_root = unsafe { libc::getuid() == 0 };
        PermissionStatus {
            has_permission: is_root,
            needs_elevation: !is_root,
        }
    }

    #[cfg(target_os = "windows")]
    {
        PermissionStatus {
            has_permission: true,
            needs_elevation: false,
        }
    }
}

/// Core scan-network logic (records scan history).
pub async fn scan_network_inner(
    interface: NetworkInterface,
    state: &ScannerState,
) -> Result<Vec<Device>, String> {
    scan_network_impl(interface, state, true).await
}

/// Scan used by the background monitor; avoids flooding scan_history.
pub async fn scan_network_for_monitor(
    interface: NetworkInterface,
    state: &ScannerState,
) -> Result<Vec<Device>, String> {
    scan_network_impl(interface, state, false).await
}

async fn scan_network_impl(
    interface: NetworkInterface,
    state: &ScannerState,
    record_history: bool,
) -> Result<Vec<Device>, String> {
    let _scan_guard = match state.scan_lock.try_lock() {
        Ok(guard) => guard,
        Err(_) => return Err("A scan is already in progress".to_string()),
    };

    let start = std::time::Instant::now();
    state.scan_cancel.store(false, Ordering::SeqCst);

    set_progress(state, "arp", 0, "Starting ARP scan...");

    let config = build_scan_config(state);
    let progress_state = state.clone();
    let progress_cb: crate::scanner::ProgressCallback = Arc::new(move |phase, count, msg| {
        set_progress(&progress_state, phase, count, msg);
    });
    let scanner = Scanner::with_config(interface.clone(), config)
        .with_progress(progress_cb)
        .with_cancel(state.scan_cancel.clone());

    set_progress(state, "arp", 0, &format!("Scanning {}...", interface.name));

    // Overall scan deadline: 90 seconds max (safety net)
    let scan_deadline = std::time::Duration::from_secs(90);
    let scan_result = tokio::time::timeout(scan_deadline, scanner.full_scan()).await;

    let mut found = match scan_result {
        Ok(Ok(devices)) => devices,
        Ok(Err(e)) => {
            clear_progress(state);
            return Err(e.to_string());
        }
        Err(_) => {
            clear_progress(state);
            return Err("Scan timed out after 90 seconds".to_string());
        }
    };

    // On Android we cannot read the client ARP table, but the connected WiFi
    // AP's BSSID still lets us identify the gateway/router vendor.
    if let Some(gateway_ip) = interface.gateway {
        if let Some(vendor) = crate::network::wifi::connected_ap_vendor() {
            if let Some(gateway) = found.iter_mut().find(|d| d.ip == gateway_ip) {
                if gateway.vendor.is_none() {
                    tracing::debug!(
                        "Inferred gateway {} vendor from connected AP BSSID: {}",
                        gateway_ip,
                        vendor
                    );
                    gateway.vendor = Some(vendor);
                }
            }
        }
    }

    set_progress(
        state,
        "fingerprint",
        found.len(),
        "Fingerprinting devices...",
    );
    crate::fingerprint::fingerprint_all(&mut found);

    // Merge with previous results: retain disappeared devices as offline and
    // preserve enriched/user-editable fields.
    let devices = {
        let mut last = state.last_results.lock().unwrap_or_else(|e| {
            tracing::warn!("Recovering from poisoned last_results mutex");
            e.into_inner()
        });
        let merged = merge_scan_results(&last, found);
        *last = merged.clone();
        merged
    };

    // Persist to SQLite if available
    {
        let db_guard = state.db.lock().unwrap_or_else(|e| {
            tracing::warn!("Recovering from poisoned db mutex");
            e.into_inner()
        });
        if let Some(ref db) = *db_guard {
            let duration_ms = start.elapsed().as_millis() as u64;
            if let Err(e) = db.save_devices(&devices) {
                tracing::warn!("Failed to save devices to DB: {}", e);
            }
            if record_history {
                let online_count = devices
                    .iter()
                    .filter(|d| d.status == DeviceStatus::Online)
                    .count();
                if let Err(e) = db.record_scan(online_count, duration_ms) {
                    tracing::warn!("Failed to record scan history: {}", e);
                }
            }
        }
    }

    clear_progress(state);

    Ok(devices)
}

/// Core scan-host logic
pub async fn scan_host_inner(
    interface: NetworkInterface,
    ip: &str,
    state: &ScannerState,
) -> Result<Device, String> {
    let _scan_guard = match state.scan_lock.try_lock() {
        Ok(guard) => guard,
        Err(_) => {
            return Err(
                "A network scan is already in progress. Please wait for it to finish.".to_string(),
            )
        }
    };
    state.scan_cancel.store(false, Ordering::SeqCst);
    let config = build_scan_config(state);
    let progress_state = state.clone();
    let progress_cb: crate::scanner::ProgressCallback = Arc::new(move |phase, count, msg| {
        set_progress(&progress_state, phase, count, msg);
    });
    let scanner = Scanner::with_config(interface, config)
        .with_progress(progress_cb)
        .with_cancel(state.scan_cancel.clone());
    let ip: std::net::IpAddr = ip
        .parse()
        .map_err(|e: std::net::AddrParseError| e.to_string())?;
    let mut device = scanner.scan_host(ip).await.map_err(|e| e.to_string())?;
    if device.is_gateway && device.vendor.is_none() {
        if let Some(vendor) = crate::network::wifi::connected_ap_vendor() {
            device.vendor = Some(vendor);
        }
    }
    crate::fingerprint::identify_device(&mut device);
    crate::fingerprint::enrich_vendors(std::slice::from_mut(&mut device));

    // Merge with the previous record so scanning a host never wipes
    // MAC/vendor/custom fields or resets first_seen.
    let merged = {
        let mut last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(existing) = last.iter_mut().find(|d| d.ip == ip) {
            let combined = merge_device(existing, device.clone());
            *existing = combined.clone();
            combined
        } else {
            last.push(device.clone());
            device
        }
    };

    {
        let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref db) = *db_guard {
            if let Err(e) = db.save_devices(std::slice::from_ref(&merged)) {
                tracing::warn!("Failed to save scanned host to DB: {}", e);
            }
        }
    }

    Ok(merged)
}

/// Core scan-interface logic
pub async fn scan_interface_inner(
    interface: NetworkInterface,
    state: &ScannerState,
) -> Result<Vec<Device>, String> {
    let config = build_scan_config(state);
    let scanner = Scanner::with_config(interface.clone(), config);
    let mut found = scanner.full_scan().await.map_err(|e| e.to_string())?;
    fingerprint::fingerprint_all(&mut found);

    let now = crate::utils::now_epoch();

    // Store raw per-interface results in networks map
    {
        let mut networks = state.networks.lock().unwrap_or_else(|e| e.into_inner());
        networks.insert(
            interface.name.clone(),
            NetworkResult {
                interface: interface.clone(),
                devices: found.clone(),
                last_scan: now,
            },
        );
    }

    // Merge into last_results
    let devices = {
        let mut last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
        let merged = merge_scan_results(&last, found);
        *last = merged.clone();
        merged
    };

    // Save to DB
    {
        let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(ref db) = *db_guard {
            let _ = db.save_devices(&devices);
        }
    }

    Ok(devices)
}

/// Core elevation logic. Returns Ok(ElevationResult) on success, Err(message) on failure.
pub fn do_request_elevation(exe_path: &str) -> Result<ElevationResult, String> {
    use std::process::Command;

    #[cfg(target_os = "android")]
    {
        return Ok(ElevationResult {
            success: true,
            needs_restart: false,
        });
    }

    #[cfg(target_os = "linux")]
    {
        // Check if we already have permissions
        let check =
            unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be()) };
        if check >= 0 {
            unsafe {
                libc::close(check);
            }
            return Ok(ElevationResult {
                success: true,
                needs_restart: false,
            });
        }

        // Set capabilities via pkexec setcap
        let output = Command::new("pkexec")
            .args(["setcap", "cap_net_raw,cap_net_admin+ep", exe_path])
            .output()
            .map_err(|e| format!("Failed to run pkexec: {e}. Is polkit installed?"))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let msg = if stderr.is_empty() {
                stdout.to_string()
            } else {
                stderr.to_string()
            };

            if msg.contains("cancelled")
                || msg.contains("Not authorized")
                || msg.contains("dismissed")
            {
                return Err("Authorization cancelled by user".to_string());
            }
            return Err(format!("Failed to set capabilities: {msg}"));
        }

        // Verify capabilities were actually set
        let verify = Command::new("getcap").arg(exe_path).output();
        match verify {
            Ok(v) if String::from_utf8_lossy(&v.stdout).contains("cap_net_raw") => {
                tracing::info!("Capabilities set successfully on {}", exe_path);
                Ok(ElevationResult { success: true, needs_restart: true })
            }
            _ => Err("setcap succeeded but verification failed. Try running manually:\n  sudo setcap cap_net_raw,cap_net_admin+ep <binary>".to_string()),
        }
    }

    #[cfg(target_os = "macos")]
    {
        if unsafe { libc::getuid() == 0 } {
            return Ok(ElevationResult {
                success: true,
                needs_restart: false,
            });
        }

        let escaped_path = exe_path
            .replace("\\", "\\\\")
            .replace("\"", "\\\"")
            .replace("$", "\\$");
        let script = format!(
            "do shell script \"{}\" with administrator privileges",
            escaped_path
        );

        let output = Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| format!("Failed to run osascript: {}", e))?;

        if output.status.success() {
            Ok(ElevationResult {
                success: true,
                needs_restart: true,
            })
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.contains("User canceled") || stderr.contains("-128") {
                Err("Authorization cancelled by user".to_string())
            } else {
                Err(format!("Failed to get admin privileges: {}", stderr))
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let ps_command = format!(
            "Start-Process -FilePath '{}' -Verb RunAs -Wait",
            exe_path.replace('\'', "''")
        );

        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", &ps_command])
            .output()
            .map_err(|e| format!("Failed to run PowerShell: {}", e))?;

        if output.status.success() {
            Ok(ElevationResult {
                success: true,
                needs_restart: true,
            })
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            if stderr.is_empty() {
                Err("UAC elevation was cancelled or failed".to_string())
            } else {
                Err(format!("Elevation failed: {}", stderr))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;
    use std::time::{Duration, SystemTime};

    fn dev(ip_octet: u8) -> Device {
        let mut d = Device::new(std::net::IpAddr::V4(Ipv4Addr::new(192, 168, 1, ip_octet)));
        d.status = DeviceStatus::Online;
        d
    }

    #[test]
    fn merge_device_preserves_user_fields_and_first_seen() {
        let mut old = dev(5);
        old.mac = Some(MacAddress::new("AA:BB:CC:DD:EE:FF"));
        old.vendor = Some("Test Vendor".into());
        old.custom_name = Some("Living Room".into());
        old.notes = Some("note".into());
        old.first_seen = SystemTime::UNIX_EPOCH + Duration::from_secs(100);

        let mut new = dev(5);
        new.first_seen = SystemTime::UNIX_EPOCH + Duration::from_secs(500);
        new.status = DeviceStatus::Offline;

        let merged = merge_device(&old, new);
        assert_eq!(merged.mac.as_ref().unwrap().0, "AA:BB:CC:DD:EE:FF");
        assert_eq!(merged.vendor.as_deref(), Some("Test Vendor"));
        assert_eq!(merged.custom_name.as_deref(), Some("Living Room"));
        assert_eq!(merged.notes.as_deref(), Some("note"));
        assert_eq!(
            merged.first_seen,
            SystemTime::UNIX_EPOCH + Duration::from_secs(100)
        );
    }

    #[test]
    fn merge_scan_results_marks_missing_devices_offline() {
        let mut old = dev(7);
        old.custom_name = Some("Keep Me".into());
        let found = vec![dev(8)];
        let merged = merge_scan_results(&[old], found);
        assert_eq!(merged.len(), 2);
        let offline = merged
            .iter()
            .find(|d| d.ip.to_string().ends_with(".7"))
            .unwrap();
        assert_eq!(offline.status, DeviceStatus::Offline);
        assert_eq!(offline.custom_name.as_deref(), Some("Keep Me"));
        let online = merged
            .iter()
            .find(|d| d.ip.to_string().ends_with(".8"))
            .unwrap();
        assert_eq!(online.status, DeviceStatus::Online);
    }
}

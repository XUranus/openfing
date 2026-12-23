//! Shared scanner state, scan progress, and scan configuration.
//!
//! This module provides the core state management used by both the kernel
//! HTTP server and the Tauri desktop app.

use crate::model::*;
use crate::network::MonitorEvent;
use crate::storage::Database;
use crate::scanner::{Scanner, ScanConfig};
use crate::fingerprint;
use crate::network::blocker::ArpBlocker;
use std::collections::HashMap;
use std::path::PathBuf;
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
}

impl ScannerState {
    pub fn new(db_path: &str) -> Self {
        let (db, initial_devices) = if db_path.is_empty() {
            (None, Vec::new())
        } else {
            match Database::open(std::path::Path::new(db_path)) {
                Ok(db) => {
                    let devices = db.get_all_devices().unwrap_or_default();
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
            settings_dir: Arc::new(Mutex::new(
                PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".config").join("openfing")
            )),
            scan_progress: Arc::new(Mutex::new(None)),
            blocker: Arc::new(Mutex::new(None)),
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
                    .join(".config").join("openfing")
            )),
            scan_progress: Arc::new(Mutex::new(None)),
            blocker: Arc::new(Mutex::new(None)),
        }
    }
}

/// Build ScanConfig from stored settings
pub fn build_scan_config(state: &ScannerState) -> ScanConfig {
    let settings_dir = state.settings_dir.lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| PathBuf::from("."));
    let settings_path = settings_dir.join("settings.json");

    if settings_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&settings_path) {
            if let Ok(settings) = serde_json::from_str::<serde_json::Value>(&content) {
                let timeout = settings.get("scan_timeout_ms")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1000);
                let concurrency = settings.get("port_scan_concurrency")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(200) as usize;
                let extended = settings.get("use_extended_ports")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                return ScanConfig {
                    scan_timeout_ms: timeout,
                    port_scan_concurrency: concurrency,
                    use_extended_ports: extended,
                };
            }
        }
    }

    ScanConfig::default()
}

/// Set scan progress (shared state update)
pub fn set_progress(state: &ScannerState, phase: &str, discovered: usize, message: &str) {
    let mut progress = state.scan_progress.lock().unwrap_or_else(|e| e.into_inner());
    *progress = Some(ScanProgress {
        phase: phase.to_string(),
        discovered,
        message: message.to_string(),
    });
}

/// Clear scan progress
pub fn clear_progress(state: &ScannerState) {
    let mut progress = state.scan_progress.lock().unwrap_or_else(|e| e.into_inner());
    *progress = None;
}

/// Check if we have permission to create raw sockets (needed for ARP scan)
pub fn check_scan_permissions() -> PermissionStatus {
    #[cfg(target_os = "android")]
    {
        // Android: rootless scanning via /proc/net/arp + TCP connect is always available
        return PermissionStatus { has_permission: true, needs_elevation: false };
    }

    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        let result = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be()) };
        if result >= 0 {
            unsafe { libc::close(result); }
            return PermissionStatus { has_permission: true, needs_elevation: false };
        }
        return PermissionStatus { has_permission: false, needs_elevation: true };
    }

    #[cfg(target_os = "macos")]
    {
        let result = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
        if result >= 0 {
            unsafe { libc::close(result); }
            return PermissionStatus { has_permission: true, needs_elevation: false };
        }
        let is_root = unsafe { libc::getuid() == 0 };
        PermissionStatus { has_permission: is_root, needs_elevation: !is_root }
    }

    #[cfg(target_os = "windows")]
    {
        PermissionStatus { has_permission: true, needs_elevation: false }
    }
}

/// Core scan-network logic
pub async fn scan_network_inner(
    interface: NetworkInterface,
    state: &ScannerState,
) -> Result<Vec<Device>, String> {
    let start = std::time::Instant::now();

    set_progress(state, "arp", 0, "Starting ARP scan...");

    let config = build_scan_config(state);
    let scanner = Scanner::with_config(interface.clone(), config);

    set_progress(state, "arp", 0, &format!("Scanning {}...", interface.name));

    // Overall scan deadline: 90 seconds max (safety net)
    let scan_deadline = std::time::Duration::from_secs(90);
    let mut devices = tokio::time::timeout(scan_deadline, scanner.full_scan())
        .await
        .map_err(|_| "Scan timed out after 90 seconds".to_string())?
        .map_err(|e| e.to_string())?;

    set_progress(state, "fingerprint", devices.len(), "Fingerprinting devices...");
    fingerprint::fingerprint_all(&mut devices);

    // Store results in memory
    let mut last = state.last_results.lock().unwrap_or_else(|e| {
        tracing::warn!("Recovering from poisoned last_results mutex");
        e.into_inner()
    });
    *last = devices.clone();
    drop(last);

    // Persist to SQLite if available
    let db_guard = state.db.lock().unwrap_or_else(|e| {
        tracing::warn!("Recovering from poisoned db mutex");
        e.into_inner()
    });
    if let Some(ref db) = *db_guard {
        let duration_ms = start.elapsed().as_millis() as u64;
        if let Err(e) = db.save_devices(&devices) {
            tracing::warn!("Failed to save devices to DB: {}", e);
        }
        if let Err(e) = db.record_scan(devices.len(), duration_ms) {
            tracing::warn!("Failed to record scan history: {}", e);
        }
    }

    clear_progress(state);

    Ok(devices)
}

/// Core scan-host logic
pub async fn scan_host_inner(
    interface: NetworkInterface,
    ip: &str,
) -> Result<Device, String> {
    let scanner = Scanner::new(interface);
    let ip: std::net::IpAddr = ip.parse().map_err(|e: std::net::AddrParseError| e.to_string())?;
    let mut device = scanner.scan_host(ip).await.map_err(|e| e.to_string())?;
    fingerprint::identify_device(&mut device);
    Ok(device)
}

/// Core scan-interface logic
pub async fn scan_interface_inner(
    interface: NetworkInterface,
    state: &ScannerState,
) -> Result<Vec<Device>, String> {
    let config = build_scan_config(state);
    let scanner = Scanner::with_config(interface.clone(), config);
    let mut devices = scanner.full_scan().await.map_err(|e| e.to_string())?;
    fingerprint::fingerprint_all(&mut devices);

    let now = crate::utils::now_epoch();

    // Store in networks map
    {
        let mut networks = state.networks.lock().unwrap_or_else(|e| e.into_inner());
        networks.insert(interface.name.clone(), NetworkResult {
            interface: interface.clone(),
            devices: devices.clone(),
            last_scan: now,
        });
    }

    // Also merge into last_results
    {
        let mut last = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
        for device in &devices {
            if let Some(existing) = last.iter_mut().find(|d| d.ip == device.ip) {
                *existing = device.clone();
            } else {
                last.push(device.clone());
            }
        }
    }

    // Save to DB
    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref db) = *db_guard {
        let _ = db.save_devices(&devices);
    }

    Ok(devices)
}

/// Core elevation logic. Returns Ok(ElevationResult) on success, Err(message) on failure.
pub fn do_request_elevation(exe_path: &str) -> Result<ElevationResult, String> {
    use std::process::Command;

    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        // Check if we already have permissions
        let check = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be()) };
        if check >= 0 {
            unsafe { libc::close(check); }
            return Ok(ElevationResult { success: true, needs_restart: false });
        }

        // Set capabilities via pkexec setcap
        let output = Command::new("pkexec")
            .args(["setcap", "cap_net_raw,cap_net_admin+ep", exe_path])
            .output()
            .map_err(|e| format!("Failed to run pkexec: {}. Is polkit installed?", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let msg = if stderr.is_empty() { stdout.to_string() } else { stderr.to_string() };

            if msg.contains("cancelled") || msg.contains("Not authorized") || msg.contains("dismissed") {
                return Err("Authorization cancelled by user".to_string());
            }
            return Err(format!("Failed to set capabilities: {}", msg));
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
            return Ok(ElevationResult { success: true, needs_restart: false });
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
            Ok(ElevationResult { success: true, needs_restart: true })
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
            Ok(ElevationResult { success: true, needs_restart: true })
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

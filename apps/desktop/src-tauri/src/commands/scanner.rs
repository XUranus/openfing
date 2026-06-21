use openfing_core::{model::*, scanner::{self, Scanner, ScanConfig, router_vuln, camera_detect}, fingerprint, platform, storage::{Database, ScanHistoryEntry, TimelineEvent, SpeedTestEntry, PresenceEvent, BlockedDevice, ScheduleRule, IspRecord}, network::{MonitorEvent, blocker::ArpBlocker}};
use std::process::Command;
use tauri::{AppHandle, State};

/// Scan progress information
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

/// Shared scanner state (clonable via Arc for HTTP RPC server)
#[derive(Clone)]
pub struct ScannerState {
    pub last_results: std::sync::Arc<std::sync::Mutex<Vec<Device>>>,
    pub networks: std::sync::Arc<std::sync::Mutex<std::collections::HashMap<String, NetworkResult>>>,
    pub db: std::sync::Arc<std::sync::Mutex<Option<Database>>>,
    pub monitor_events: std::sync::Arc<std::sync::Mutex<Vec<MonitorEvent>>>,
    pub settings_dir: std::sync::Arc<std::sync::Mutex<std::path::PathBuf>>,
    pub scan_progress: std::sync::Arc<std::sync::Mutex<Option<ScanProgress>>>,
    pub blocker: std::sync::Arc<std::sync::Mutex<Option<ArpBlocker>>>,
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
            last_results: std::sync::Arc::new(std::sync::Mutex::new(initial_devices)),
            networks: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            db: std::sync::Arc::new(std::sync::Mutex::new(db)),
            monitor_events: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            settings_dir: std::sync::Arc::new(std::sync::Mutex::new(
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".config").join("openfing")
            )),
            scan_progress: std::sync::Arc::new(std::sync::Mutex::new(None)),
            blocker: std::sync::Arc::new(std::sync::Mutex::new(None)),
        }
    }
}

impl Default for ScannerState {
    fn default() -> Self {
        Self {
            last_results: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            networks: std::sync::Arc::new(std::sync::Mutex::new(std::collections::HashMap::new())),
            db: std::sync::Arc::new(std::sync::Mutex::new(None)),
            monitor_events: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
            settings_dir: std::sync::Arc::new(std::sync::Mutex::new(
                std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
                    .join(".config").join("openfing")
            )),
            scan_progress: std::sync::Arc::new(std::sync::Mutex::new(None)),
            blocker: std::sync::Arc::new(std::sync::Mutex::new(None)),
        }
    }
}

/// Build ScanConfig from stored settings
pub fn build_scan_config(state: &ScannerState) -> ScanConfig {
    let settings_dir = state.settings_dir.lock()
        .map(|g| g.clone())
        .unwrap_or_else(|_| std::path::PathBuf::from("."));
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
                return ScanConfig { scan_timeout_ms: timeout, port_scan_concurrency: concurrency, use_extended_ports: extended };
            }
        }
    }

    ScanConfig::default()
}

/// Check if we have permission to create raw sockets (needed for ARP scan)
#[tauri::command]
pub fn check_scan_permissions() -> PermissionStatus {
    #[cfg(target_os = "linux")]
    {
        // Try to create a raw socket
        let result = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be()) };
        if result >= 0 {
            unsafe { libc::close(result); }
            return PermissionStatus { has_permission: true, needs_elevation: false };
        }
        return PermissionStatus { has_permission: false, needs_elevation: true };
    }

    #[cfg(not(target_os = "linux"))]
    {
        // macOS and Windows handle permissions differently
        PermissionStatus { has_permission: true, needs_elevation: false }
    }
}

#[derive(serde::Serialize)]
pub struct PermissionStatus {
    pub has_permission: bool,
    pub needs_elevation: bool,
}

#[tauri::command]
pub fn get_interfaces() -> Result<Vec<NetworkInterface>, String> {
    platform::get_interfaces().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn scan_network(
    interface: NetworkInterface,
    state: State<'_, ScannerState>,
) -> Result<Vec<Device>, String> {
    scan_network_inner(interface, &state).await
}

#[tauri::command]
pub async fn scan_host(
    interface: NetworkInterface,
    ip: String,
) -> Result<Device, String> {
    scan_host_inner(interface, &ip).await
}

/// Core scan logic shared by Tauri command and HTTP RPC server
pub async fn scan_network_inner(
    interface: NetworkInterface,
    state: &ScannerState,
) -> Result<Vec<Device>, String> {
    let start = std::time::Instant::now();

    // Update progress: starting
    set_progress(state, "arp", 0, "Starting ARP scan...");

    // Build scan config from settings if available
    let config = build_scan_config(state);
    let scanner = Scanner::with_config(interface.clone(), config);

    set_progress(state, "arp", 0, &format!("Scanning {}...", interface.name));
    let mut devices = scanner.full_scan().await.map_err(|e| e.to_string())?;

    set_progress(state, "fingerprint", devices.len(), "Fingerprinting devices...");
    fingerprint::fingerprint_all(&mut devices);

    // Store results in memory (recover from poisoned mutex)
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

    // Clear progress
    clear_progress(state);

    Ok(devices)
}

fn set_progress(state: &ScannerState, phase: &str, discovered: usize, message: &str) {
    let mut progress = state.scan_progress.lock().unwrap_or_else(|e| e.into_inner());
    *progress = Some(ScanProgress {
        phase: phase.to_string(),
        discovered,
        message: message.to_string(),
    });
}

fn clear_progress(state: &ScannerState) {
    let mut progress = state.scan_progress.lock().unwrap_or_else(|e| e.into_inner());
    *progress = None;
}

/// Get current scan progress
#[tauri::command]
pub fn get_scan_progress(
    state: State<'_, ScannerState>,
) -> Option<ScanProgress> {
    state.scan_progress.lock().ok()?.clone()
}

/// Core scan-host logic shared by Tauri command and HTTP RPC server
pub async fn scan_host_inner(
    interface: NetworkInterface,
    ip: &str,
) -> Result<Device, String> {
    // Use default config for single-host scan (no state available)
    let scanner = Scanner::new(interface);
    let ip: std::net::IpAddr = ip.parse().map_err(|e: std::net::AddrParseError| e.to_string())?;
    let mut device = scanner.scan_host(ip).await.map_err(|e| e.to_string())?;

    fingerprint::identify_device(&mut device);

    Ok(device)
}

/// Scan specific ports on a host
#[tauri::command]
pub async fn scan_custom_ports(
    _interface: NetworkInterface,
    ip: String,
    ports: Vec<u16>,
) -> Result<Vec<Port>, String> {
    let ip_addr: std::net::IpAddr = ip.parse().map_err(|e: std::net::AddrParseError| e.to_string())?;

    // Check if host is reachable first
    if let Err(_) = openfing_core::scanner::icmp::ping(ip_addr).await {
        return Err("Host unreachable".to_string());
    }

    openfing_core::scanner::port::scan_ports_with_concurrency(ip_addr, &ports, 200)
        .await
        .map_err(|e| e.to_string())
}

/// Get security findings from the last scan results
#[tauri::command]
pub fn get_security_findings(
    state: State<'_, ScannerState>,
) -> Result<Vec<(std::net::IpAddr, Vec<SecurityFinding>)>, String> {
    let devices = state.last_results.lock()
        .map_err(|e| format!("Lock error: {}", e))?;
    Ok(scanner::security::analyze_all(&devices))
}

/// Get router vulnerability findings from the last scan results
#[tauri::command]
pub fn get_router_vulns(
    state: State<'_, ScannerState>,
) -> Result<Vec<(std::net::IpAddr, Vec<router_vuln::RouterVulnFinding>)>, String> {
    let devices = state.last_results.lock()
        .map_err(|e| format!("Lock error: {}", e))?;
    Ok(router_vuln::analyze_all_routers(&devices))
}

/// Scan UDP ports on a host
#[tauri::command]
pub async fn scan_udp_ports(
    ip: String,
) -> Result<Vec<Port>, String> {
    let ip_addr: std::net::IpAddr = ip.parse().map_err(|e: std::net::AddrParseError| e.to_string())?;
    scanner::port::scan_udp_ports(ip_addr, scanner::port::COMMON_UDP_PORTS)
        .await
        .map_err(|e| e.to_string())
}

/// Get scan history from the database
#[tauri::command]
pub fn get_scan_history(
    state: State<'_, ScannerState>,
    limit: Option<usize>,
) -> Result<Vec<ScanHistoryEntry>, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.get_scan_history(limit.unwrap_or(50)).map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    }
}

/// Get and drain monitor events (new/offline/online device notifications)
#[tauri::command]
pub fn get_monitor_events(
    state: State<'_, ScannerState>,
) -> Result<Vec<MonitorEvent>, String> {
    let mut events = state.monitor_events.lock()
        .map_err(|e| format!("Lock error: {}", e))?;
    Ok(std::mem::take(&mut *events))
}

// ── Timeline Events ─────────────────────────────────────

/// Get timeline events from the database
#[tauri::command]
pub fn get_timeline(
    state: State<'_, ScannerState>,
    limit: Option<usize>,
    offset: Option<usize>,
) -> Result<Vec<TimelineEvent>, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.get_events(limit.unwrap_or(50), offset.unwrap_or(0)).map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    }
}

// ── Hidden Camera Detection ─────────────────────────────

/// Get camera findings from the last scan results
#[tauri::command]
pub fn get_camera_findings(
    state: State<'_, ScannerState>,
) -> Result<Vec<camera_detect::CameraFinding>, String> {
    let devices = state.last_results.lock()
        .map_err(|e| format!("Lock error: {}", e))?;
    Ok(camera_detect::detect_cameras(&devices))
}

// ── Speed Test History ──────────────────────────────────

/// Get speed test history from the database
#[tauri::command]
pub fn get_speed_history(
    state: State<'_, ScannerState>,
    limit: Option<usize>,
) -> Result<Vec<SpeedTestEntry>, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.get_speed_history(limit.unwrap_or(30)).map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    }
}

// ── Presence Tracking ───────────────────────────────────

/// Get presence history for a specific device
#[tauri::command]
pub fn get_presence_history(
    state: State<'_, ScannerState>,
    ip: String,
    limit: Option<usize>,
) -> Result<Vec<PresenceEvent>, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.get_presence_history(&ip, limit.unwrap_or(50)).map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    }
}

/// Presence status for a device (matches frontend PresenceStatus type)
#[derive(serde::Serialize)]
pub struct PresenceStatusEntry {
    pub ip: std::net::IpAddr,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub is_online: bool,
    pub since: Option<u64>,
}

/// Get current presence status for all known devices
#[tauri::command]
pub fn get_all_presence(
    state: State<'_, ScannerState>,
) -> Result<Vec<PresenceStatusEntry>, String> {
    // Clone devices and drop lock before acquiring db lock (R7: avoid holding two locks)
    let devices = {
        let guard = state.last_results.lock().map_err(|e| format!("Lock error: {}", e))?;
        guard.clone()
    };
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;

    let mut result = Vec::new();
    for device in devices.iter() {
        let is_online = device.status == DeviceStatus::Online;
        let last_event = match db_guard.as_ref() {
            Some(db) => db.get_last_presence_event(&device.ip.to_string()).ok().flatten(),
            None => None,
        };
        let since = last_event.as_ref().map(|e| e.timestamp);
        result.push(PresenceStatusEntry {
            ip: device.ip,
            mac: device.mac.as_ref().map(|m| m.to_string()),
            hostname: device.hostname.clone(),
            vendor: device.vendor.clone(),
            is_online,
            since,
        });
    }
    Ok(result)
}

// ── Device Blocking ─────────────────────────────────────

/// Block a device from the network (DB + ARP spoofing)
#[tauri::command]
pub fn block_device(
    state: State<'_, ScannerState>,
    ip: String,
    mac: Option<String>,
) -> Result<(), String> {
    // Save to DB
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    if let Some(ref db) = *db_guard {
        db.block_device(&ip, mac.as_deref(), "manual").map_err(|e| e.to_string())?;
    }
    drop(db_guard);

    // Start ARP spoofing if blocker is available
    if let Ok(blocker_guard) = state.blocker.lock() {
        if let Some(ref blocker) = *blocker_guard {
            if let (Ok(ip_addr), Some(mac_str)) = (ip.parse::<std::net::IpAddr>(), &mac) {
                if let Some(mac_addr) = parse_mac_addr(mac_str) {
                    blocker.block(ip_addr, mac_addr);
                }
            }
        }
    }

    Ok(())
}

/// Unblock a device (DB + stop ARP spoofing)
#[tauri::command]
pub fn unblock_device(
    state: State<'_, ScannerState>,
    ip: String,
) -> Result<(), String> {
    // Remove from DB
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    if let Some(ref db) = *db_guard {
        db.unblock_device(&ip).map_err(|e| e.to_string())?;
    }
    drop(db_guard);

    // Stop ARP spoofing
    if let Ok(blocker_guard) = state.blocker.lock() {
        if let Some(ref blocker) = *blocker_guard {
            if let Ok(ip_addr) = ip.parse::<std::net::IpAddr>() {
                blocker.unblock(&ip_addr);
            }
        }
    }

    Ok(())
}

/// Get list of blocked devices
#[tauri::command]
pub fn get_blocked_devices(
    state: State<'_, ScannerState>,
) -> Result<Vec<BlockedDevice>, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.get_blocked_devices().map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    }
}

// ── Schedule Rules (Parental Controls) ──────────────────

#[tauri::command]
pub fn add_schedule_rule(
    state: State<'_, ScannerState>,
    device_ip: String,
    block_start_hour: i32,
    block_end_hour: i32,
    days_of_week: String,
) -> Result<i64, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.add_schedule_rule(&device_ip, block_start_hour, block_end_hour, &days_of_week).map_err(|e| e.to_string()),
        None => Err("No database available".to_string()),
    }
}

#[tauri::command]
pub fn remove_schedule_rule(state: State<'_, ScannerState>, id: i64) -> Result<(), String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.remove_schedule_rule(id).map_err(|e| e.to_string()),
        None => Err("No database available".to_string()),
    }
}

#[tauri::command]
pub fn get_schedule_rules(state: State<'_, ScannerState>) -> Result<Vec<ScheduleRule>, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.get_schedule_rules().map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    }
}

// ── ISP Benchmark ───────────────────────────────────────

#[tauri::command]
pub async fn run_isp_benchmark(state: State<'_, ScannerState>) -> Result<IspRecord, String> {
    let result = openfing_core::network::isp_bench::run_isp_benchmark()
        .await
        .map_err(|e| e.to_string())?;

    // Save to DB and get the saved record back
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref db) = *db_guard {
        if let Err(e) = db.record_isp_benchmark(
            result.download_mbps,
            result.upload_mbps,
            result.ping_ms,
            result.jitter_ms,
            result.public_ip.as_deref(),
            result.isp_name.as_deref(),
            &result.server,
        ) {
            tracing::warn!("Failed to save ISP benchmark: {}", e);
        }
    }

    Ok(IspRecord {
        id: 0,
        timestamp: now,
        download_mbps: result.download_mbps,
        upload_mbps: result.upload_mbps,
        ping_ms: result.ping_ms,
        jitter_ms: result.jitter_ms,
        public_ip: result.public_ip,
        isp_name: result.isp_name,
        server: Some(result.server),
    })
}

#[tauri::command]
pub fn get_isp_history(state: State<'_, ScannerState>, limit: Option<usize>) -> Result<Vec<IspRecord>, String> {
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    match db_guard.as_ref() {
        Some(db) => db.get_isp_history(limit.unwrap_or(30)).map_err(|e| e.to_string()),
        None => Ok(Vec::new()),
    }
}

// ── Network Report ──────────────────────────────────────

/// Generate a comprehensive network report
#[tauri::command]
pub fn get_network_report(
    state: State<'_, ScannerState>,
) -> Result<serde_json::Value, String> {
    let devices = state.last_results.lock().map_err(|e| format!("Lock error: {}", e))?;
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;

    let total_devices = devices.len();
    let online_devices = devices.iter().filter(|d| d.status == DeviceStatus::Online).count();
    let gateways = devices.iter().filter(|d| d.is_gateway).count();
    let device_types: std::collections::HashMap<String, usize> = devices.iter().fold(
        std::collections::HashMap::new(),
        |mut acc, d| {
            *acc.entry(d.device_type.to_string()).or_insert(0) += 1;
            acc
        },
    );

    let security_findings = scanner::security::analyze_all(&devices);
    let total_findings: usize = security_findings.iter().map(|(_, f)| f.len()).sum();
    let router_vulns = router_vuln::analyze_all_routers(&devices);
    let camera_findings = camera_detect::detect_cameras(&devices);

    let scan_history = db_guard.as_ref()
        .and_then(|db| db.get_scan_history(10).ok())
        .unwrap_or_default();

    let speed_history = db_guard.as_ref()
        .and_then(|db| db.get_speed_history(10).ok())
        .unwrap_or_default();

    let blocked = db_guard.as_ref()
        .and_then(|db| db.get_blocked_devices().ok())
        .unwrap_or_default();

    Ok(serde_json::json!({
        "generated_at": std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
        "summary": {
            "total_devices": total_devices,
            "online_devices": online_devices,
            "gateways": gateways,
            "device_types": device_types,
            "security_findings": total_findings,
            "router_vulnerabilities": router_vulns.len(),
            "camera_findings": camera_findings.len(),
            "blocked_devices": blocked.len(),
        },
        "devices": devices.iter().map(|d| serde_json::json!({
            "ip": d.ip.to_string(),
            "hostname": d.hostname,
            "vendor": d.vendor,
            "device_type": d.device_type.to_string(),
            "os_guess": d.os_guess,
            "status": d.status.to_string(),
            "open_ports": d.open_ports.len(),
            "is_gateway": d.is_gateway,
        })).collect::<Vec<_>>(),
        "scan_history": scan_history,
        "speed_history": speed_history,
        "blocked_devices": blocked,
    }))
}

// ── Network Insights ────────────────────────────────────

/// Generate personalized network insights
#[tauri::command]
pub fn get_network_insights(
    state: State<'_, ScannerState>,
) -> Result<Vec<openfing_core::network::insights::Insight>, String> {
    // Clone devices and drop lock before acquiring db lock (R5: avoid holding two locks)
    let devices = {
        let guard = state.last_results.lock().map_err(|e| format!("Lock error: {}", e))?;
        guard.clone()
    };
    let db_guard = state.db.lock().map_err(|e| format!("Lock error: {}", e))?;
    Ok(openfing_core::network::insights::generate_insights(&devices, db_guard.as_ref()))
}

// ── Multi-Network ───────────────────────────────────────

/// Get all monitored networks and their devices
#[tauri::command]
pub fn get_networks(
    state: State<'_, ScannerState>,
) -> Result<Vec<NetworkResult>, String> {
    let networks = state.networks.lock().map_err(|e| format!("Lock error: {}", e))?;
    Ok(networks.values().cloned().collect())
}

/// Scan a specific interface and add it to monitored networks
#[tauri::command]
pub async fn scan_interface(
    interface: NetworkInterface,
    state: State<'_, ScannerState>,
) -> Result<Vec<Device>, String> {
    scan_interface_inner(interface, &state).await
}

/// Core scan-interface logic shared by Tauri command and RPC
pub async fn scan_interface_inner(
    interface: NetworkInterface,
    state: &ScannerState,
) -> Result<Vec<Device>, String> {
    let config = build_scan_config(state);
    let scanner = Scanner::with_config(interface.clone(), config);
    let mut devices = scanner.full_scan().await.map_err(|e| e.to_string())?;
    fingerprint::fingerprint_all(&mut devices);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    // Store in networks map
    {
        let mut networks = state.networks.lock().unwrap_or_else(|e| e.into_inner());
        networks.insert(interface.name.clone(), NetworkResult {
            interface: interface.clone(),
            devices: devices.clone(),
            last_scan: now,
        });
    }

    // Also merge into last_results (update existing, add new)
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

// ── Bandwidth ───────────────────────────────────────────

#[tauri::command]
pub fn get_bandwidth_stats() -> Result<Vec<openfing_core::network::bandwidth::BandwidthSample>, String> {
    Ok(openfing_core::network::bandwidth::read_all_interface_stats())
}

/// Helper: parse MAC address string to pnet MacAddr
fn parse_mac_addr(s: &str) -> Option<pnet::util::MacAddr> {
    openfing_core::network::blocker::parse_mac(s)
}

/// Request elevated permissions via pkexec (polkit).
/// Sets CAP_NET_RAW and CAP_NET_ADMIN on the current binary.
#[tauri::command]
pub fn request_elevation(_app: AppHandle) -> Result<ElevationResult, String> {
    do_request_elevation()
}

/// Core elevation logic shared by Tauri command and HTTP RPC server.
/// Returns Ok(ElevationResult) on success, Err(message) on failure.
pub fn do_request_elevation() -> Result<ElevationResult, String> {
    #[cfg(target_os = "linux")]
    {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe_str = exe.to_str().ok_or("Invalid binary path")?;

        // Check if we already have permissions (e.g. running as root)
        let check = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be()) };
        if check >= 0 {
            unsafe { libc::close(check); }
            return Ok(ElevationResult { success: true, needs_restart: false });
        }

        // Script is in the src-tauri/scripts/ directory (dev) or bundled as resource (production)
        let script_path = resolve_script_path("set-caps.sh")?;

        let output = Command::new("pkexec")
            .arg(script_path.to_str().ok_or("Invalid script path")?)
            .arg(exe_str)
            .output()
            .map_err(|e| format!("Failed to run pkexec: {}. Is polkit installed?", e))?;

        if output.status.success() {
            Ok(ElevationResult { success: true, needs_restart: true })
        } else {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            let msg = if stderr.is_empty() { stdout.to_string() } else { stderr.to_string() };

            if msg.contains("cancelled") || msg.contains("Not authorized") || msg.contains("dismissed") {
                Err("Authorization cancelled by user".to_string())
            } else if msg.contains("not authorized") || msg.contains("Cannot determine") {
                Err(format!(
                    "Polkit policy not installed. Run this once in terminal:\n\
                     sudo cp <install-dir>/scripts/com.openfing.scanner.policy /usr/share/polkit-1/actions/\n\
                     Then restart the app.\n\n\
                     Or set permissions manually:\n\
                     sudo setcap cap_net_raw,cap_net_admin+ep {}",
                    exe_str
                ))
            } else {
                Err(format!("Failed to set capabilities: {}", msg))
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    {
        Err("Permission elevation is only needed on Linux. On macOS/Windows, run the app normally.".to_string())
    }
}

/// Resolve the path to a helper script.
/// Search order:
///   1. /usr/lib/openfing/<name>  (system-wide install via setup-permissions.sh)
///   2. <binary-dir>/scripts/<name>  (bundled next to binary)
///   3. CARGO_MANIFEST_DIR/scripts/<name>  (development)
fn resolve_script_path(name: &str) -> Result<std::path::PathBuf, String> {
    // 1. System-wide install path
    let system_path = std::path::Path::new("/usr/lib/openfing").join(name);
    if system_path.exists() {
        return Ok(system_path);
    }

    // 2. Next to the binary
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(dir) = exe.parent() {
        let candidate = dir.join("scripts").join(name);
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    // 3. Development source tree
    let manifest_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts")
        .join(name);
    if manifest_path.exists() {
        return Ok(manifest_path);
    }

    Err(format!(
        "Helper script '{}' not found. Searched:\n  - /usr/lib/openfing/{}\n  - {:?}\n  - {:?}\n\
         Run: sudo ./scripts/setup-permissions.sh",
        name,
        name,
        exe.parent().map(|p| p.join("scripts").join(name)),
        manifest_path
    ))
}

#[derive(serde::Serialize)]
pub struct ElevationResult {
    pub success: bool,
    pub needs_restart: bool,
}

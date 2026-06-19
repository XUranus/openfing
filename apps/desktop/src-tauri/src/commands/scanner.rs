use openfing_core::{model::*, scanner::Scanner, fingerprint, platform};
use tauri::State;

/// Shared scanner state
pub struct ScannerState {
    pub last_results: std::sync::Mutex<Vec<Device>>,
}

impl Default for ScannerState {
    fn default() -> Self {
        Self {
            last_results: std::sync::Mutex::new(Vec::new()),
        }
    }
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
    let scanner = Scanner::new(interface);
    let mut devices = scanner.full_scan().await.map_err(|e| e.to_string())?;

    // Fingerprint devices
    fingerprint::fingerprint_all(&mut devices);

    // Store results
    if let Ok(mut last) = state.last_results.lock() {
        *last = devices.clone();
    }

    Ok(devices)
}

#[tauri::command]
pub async fn scan_host(
    interface: NetworkInterface,
    ip: String,
) -> Result<Device, String> {
    let scanner = Scanner::new(interface);
    let ip: std::net::IpAddr = ip.parse().map_err(|e: std::net::AddrParseError| e.to_string())?;
    let mut device = scanner.scan_host(ip).await.map_err(|e| e.to_string())?;

    fingerprint::identify_device(&mut device);

    Ok(device)
}

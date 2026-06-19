use openfing_core::{model::*, scanner::Scanner, fingerprint, platform};
use std::sync::Mutex;
use tauri::State;

/// Shared scanner state
pub struct ScannerState {
    pub last_results: Mutex<Vec<Device>>,
}

impl Default for ScannerState {
    fn default() -> Self {
        Self {
            last_results: Mutex::new(Vec::new()),
        }
    }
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

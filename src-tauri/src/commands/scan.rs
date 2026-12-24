//! Tauri commands for network scanning.
//!
//! These commands wrap openfing-core functions and replace the kernel HTTP endpoints.
//! Each command is a `#[tauri::command]` that returns `Result<T, String>` for fallible
//! operations, allowing the frontend to handle errors gracefully.

use openfing_core::model::*;
use openfing_core::network::MonitorEvent;
use openfing_core::state::{
    build_scan_config, scan_host_inner, scan_network_inner, PermissionStatus, ScannerState,
};
use tauri::State;

/// Application state managed by Tauri, wrapping the core scanner state and
/// background task handles.
pub struct AppState {
    pub scanner: ScannerState,
    pub api_task: std::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    pub monitor_task: std::sync::Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    pub speed_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
}

/// Check whether the current process has the raw-socket permissions needed for
/// ARP scanning. Returns a `PermissionStatus` indicating whether elevation is
/// required.
#[tauri::command]
pub async fn check_scan_permissions() -> PermissionStatus {
    openfing_core::state::check_scan_permissions()
}

/// Enumerate non-loopback network interfaces with their IPv4 addresses,
/// netmasks, gateways, and MAC addresses.
#[tauri::command]
pub async fn get_interfaces() -> Result<Vec<NetworkInterface>, String> {
    openfing_core::platform::get_interfaces().map_err(|e| e.to_string())
}

/// Perform a full network scan on the given interface: ARP discovery, ICMP
/// ping sweep, reverse DNS, mDNS/SSDP/UPnP enrichment, port scanning, and
/// fingerprinting.  Results are persisted in-memory and to SQLite (if
/// configured).
#[tauri::command]
pub async fn scan_network(
    interface: NetworkInterface,
    state: State<'_, AppState>,
) -> Result<Vec<Device>, String> {
    scan_network_inner(interface, &state.scanner).await
}

/// Return the cached device list (including offline devices from the DB).
/// Used by the frontend on startup and after background monitor updates.
#[tauri::command]
pub async fn get_devices(state: State<'_, AppState>) -> Result<Vec<Device>, String> {
    state
        .scanner
        .last_results
        .lock()
        .map(|guard| guard.clone())
        .map_err(|e| format!("Lock poisoned: {e}"))
}

/// Cancel the currently running network scan (cooperative cancellation).
#[tauri::command]
pub async fn cancel_scan(state: State<'_, AppState>) -> Result<bool, String> {
    openfing_core::state::cancel_scan(&state.scanner);
    Ok(true)
}

/// Scan a single host by IP address: ICMP ping, TCP/UDP port scan, reverse
/// DNS, and extended probes (NetBIOS, SNMP, HTTP).  Requires the network
/// interface so the scanner can determine gateway/local status.
#[tauri::command]
pub async fn scan_host(
    interface: NetworkInterface,
    ip: String,
    state: State<'_, AppState>,
) -> Result<Device, String> {
    scan_host_inner(interface, &ip, &state.scanner).await
}

/// Return the current scan progress, if a scan is in progress.
/// Returns `Ok(None)` when no scan is active.
#[tauri::command]
pub async fn get_scan_progress(
    state: State<'_, AppState>,
) -> Result<Option<openfing_core::state::ScanProgress>, String> {
    state
        .scanner
        .scan_progress
        .lock()
        .map(|guard| guard.clone())
        .map_err(|e| format!("Lock poisoned: {e}"))
}

/// Drain and return all accumulated network monitoring events (device
/// online/offline, new device, latency spike, internet up/down).  Events are
/// removed from the buffer after being returned, so the caller receives each
/// event exactly once.
#[tauri::command]
pub async fn get_monitor_events(state: State<'_, AppState>) -> Result<Vec<MonitorEvent>, String> {
    state
        .scanner
        .monitor_events
        .lock()
        .map(|mut events| std::mem::take(&mut *events))
        .map_err(|e| format!("Lock poisoned: {e}"))
}

/// Scan specific TCP ports on a host.  First pings the host to verify
/// reachability, then performs a concurrent TCP connect scan on the requested
/// ports.  Concurrency is read from the stored scan settings.
#[tauri::command]
pub async fn scan_custom_ports(
    ip: String,
    ports: Vec<u16>,
    state: State<'_, AppState>,
) -> Result<Vec<Port>, String> {
    let ip_addr: std::net::IpAddr = ip.parse().map_err(|e| format!("Invalid IP: {e}"))?;

    // Do not gate on ICMP: hosts that drop ping often still expose TCP ports.

    // Read concurrency from stored settings (falls back to 200)
    let concurrency = build_scan_config(&state.scanner).port_scan_concurrency;

    openfing_core::scanner::port::scan_ports_with_concurrency(ip_addr, &ports, concurrency)
        .await
        .map_err(|e| e.to_string())
}

/// Scan common UDP ports (DNS, DHCP, NTP, SNMP, SSDP, mDNS, etc.) on a host.
/// Uses ICMP Port Unreachable detection to determine open/closed state.
/// Requires raw socket access (CAP_NET_RAW) for accurate results.
#[tauri::command]
pub async fn scan_udp_ports(ip: String) -> Result<Vec<Port>, String> {
    let ip_addr: std::net::IpAddr = ip.parse().map_err(|e| format!("Invalid IP: {e}"))?;
    openfing_core::scanner::port::scan_udp_ports(
        ip_addr,
        openfing_core::scanner::port::COMMON_UDP_PORTS,
    )
    .await
    .map_err(|e| e.to_string())
}

/// A DHCP lease entry returned to the frontend.
#[derive(serde::Serialize)]
pub struct DhcpLeaseInfo {
    pub ip: String,
    pub mac: String,
    pub hostname: Option<String>,
}

/// Discover devices from DHCP lease files on the local system.
/// Reads dnsmasq and dhclient lease files from common locations.
/// Returns all leases found, deduplicated by IP.
#[tauri::command]
pub async fn discover_dhcp_leases() -> Result<Vec<DhcpLeaseInfo>, String> {
    let leases = openfing_core::scanner::dhcp::discover_from_lease_files();
    Ok(leases
        .into_iter()
        .map(|l| DhcpLeaseInfo {
            ip: l.ip.to_string(),
            mac: l.mac.to_string(),
            hostname: l.hostname,
        })
        .collect())
}

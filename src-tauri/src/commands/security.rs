//! Security analysis commands.
//!
//! These replace the kernel HTTP endpoints for security scanning: port-based
//! findings, router vulnerability analysis, and hidden camera detection.

use super::scan::AppState;
use openfing_core::model::*;
use openfing_core::scanner::camera_detect::{self, CameraFinding};
use openfing_core::scanner::privacy::{self, PrivacyFinding};
use openfing_core::scanner::router_vuln::{self, RouterSecurityScore, RouterVulnFinding};
use openfing_core::scanner::security;
use tauri::State;

/// Analyze all scanned devices for security findings based on open ports.
/// Returns a list of (IP address, findings) pairs, only for devices with findings.
#[tauri::command]
pub async fn get_security_findings(
    state: State<'_, AppState>,
) -> Result<Vec<(String, Vec<SecurityFinding>)>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let findings = security::analyze_all(&devices);

    // Convert IpAddr keys to String for JSON serialization
    Ok(findings
        .into_iter()
        .map(|(ip, f)| (ip.to_string(), f))
        .collect())
}

/// Analyze all gateway/router devices for common vulnerabilities (Telnet, UPnP,
/// SNMP exposure, weak SSH, HTTP management, etc.).
#[tauri::command]
pub async fn get_router_vulns(
    state: State<'_, AppState>,
) -> Result<Vec<(String, Vec<RouterVulnFinding>)>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let findings = router_vuln::analyze_all_routers(&devices);

    Ok(findings
        .into_iter()
        .map(|(ip, f)| (ip.to_string(), f))
        .collect())
}

/// Detect potential hidden cameras on the network by checking vendor OUI prefixes,
/// camera-related ports (RTSP, ONVIF, etc.), banner keywords, and vendor names.
#[tauri::command]
pub async fn get_camera_findings(state: State<'_, AppState>) -> Result<Vec<CameraFinding>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    Ok(camera_detect::detect_cameras(&devices))
}

/// Compute security scores for all gateway/router devices.
/// Returns a list of (IP address, security score) pairs.
#[tauri::command]
pub async fn get_router_security_scores(
    state: State<'_, AppState>,
) -> Result<Vec<(String, RouterSecurityScore)>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let scores = router_vuln::score_all_routers(&devices);

    Ok(scores
        .into_iter()
        .map(|(ip, s)| (ip.to_string(), s))
        .collect())
}

/// Run a comprehensive privacy scan combining camera detection, hidden network
/// detection, suspicious IoT detection, and evil twin detection.
#[tauri::command]
pub async fn get_privacy_findings(
    state: State<'_, AppState>,
) -> Result<Vec<PrivacyFinding>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    // Get WiFi networks if available (on Android/Linux with WiFi)
    let wifi_networks = tokio::task::spawn_blocking(|| {
        let iface = openfing_core::network::wifi::find_wifi_interface()
            .unwrap_or_else(|| "wlan0".to_string());
        openfing_core::network::wifi::scan_wifi(&iface).unwrap_or_default()
    })
    .await
    .unwrap_or_default();

    Ok(privacy::scan_privacy(&devices, &wifi_networks))
}

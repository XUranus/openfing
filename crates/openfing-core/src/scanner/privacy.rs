//! Privacy protection scan — detects hidden cameras, suspicious IoT devices,
//! hidden WiFi networks, and potential evil twin access points.

use crate::model::Device;
use crate::network::wifi::WifiNetwork;
use serde::{Deserialize, Serialize};

/// Severity level for privacy findings
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PrivacySeverity {
    High,
    Medium,
    Low,
}

impl std::fmt::Display for PrivacySeverity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::High => write!(f, "High"),
            Self::Medium => write!(f, "Medium"),
            Self::Low => write!(f, "Low"),
        }
    }
}

/// A privacy-related finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrivacyFinding {
    pub severity: PrivacySeverity,
    pub category: String,
    pub title: String,
    pub description: String,
    pub ip: Option<String>,
    pub mac: Option<String>,
}

/// Run a comprehensive privacy scan combining device and WiFi analysis
pub fn scan_privacy(devices: &[Device], wifi_networks: &[WifiNetwork]) -> Vec<PrivacyFinding> {
    let mut findings = Vec::new();

    findings.extend(detect_suspicious_cameras(devices));
    findings.extend(detect_hidden_networks(wifi_networks));
    findings.extend(detect_suspicious_iot(devices));
    findings.extend(detect_evil_twins(wifi_networks));

    findings.sort_by(|a, b| severity_order(&a.severity).cmp(&severity_order(&b.severity)));

    findings
}

fn severity_order(s: &PrivacySeverity) -> u8 {
    match s {
        PrivacySeverity::High => 0,
        PrivacySeverity::Medium => 1,
        PrivacySeverity::Low => 2,
    }
}

/// Detect devices that look like cameras (RTSP ports, camera vendors, etc.)
fn detect_suspicious_cameras(devices: &[Device]) -> Vec<PrivacyFinding> {
    let mut findings = Vec::new();

    for device in devices {
        let has_rtsp = device
            .open_ports
            .iter()
            .any(|p| p.number == 554 || p.number == 8554);
        let vendor = device.vendor.as_deref().unwrap_or("").to_lowercase();
        let is_camera_vendor = vendor.contains("hikvision")
            || vendor.contains("dahua")
            || vendor.contains("axis")
            || vendor.contains("reolink")
            || vendor.contains("wyze")
            || vendor.contains("arlo");
        let hostname = device.hostname.as_deref().unwrap_or("").to_lowercase();
        let is_camera_name = hostname.contains("camera")
            || hostname.contains("cam-")
            || hostname.contains("ipcam")
            || hostname.contains("doorbell");

        if has_rtsp || is_camera_vendor || is_camera_name {
            findings.push(PrivacyFinding {
                severity: PrivacySeverity::High,
                category: "Camera".to_string(),
                title: "Potential IP Camera Detected".to_string(),
                description: format!(
                    "{} ({}) — {}",
                    device.hostname.as_deref().unwrap_or("Unknown device"),
                    device.ip,
                    if has_rtsp {
                        "RTSP port open"
                    } else {
                        "camera vendor/name match"
                    }
                ),
                ip: Some(device.ip.to_string()),
                mac: device.mac.as_ref().map(|m| m.to_string()),
            });
        }
    }

    findings
}

/// Detect hidden WiFi networks (empty SSID)
fn detect_hidden_networks(networks: &[WifiNetwork]) -> Vec<PrivacyFinding> {
    let mut findings = Vec::new();

    for net in networks {
        if net.ssid.is_empty() {
            findings.push(PrivacyFinding {
                severity: PrivacySeverity::Medium,
                category: "Hidden Network".to_string(),
                title: "Hidden WiFi Network Detected".to_string(),
                description: format!(
                    "BSSID: {} ({} MHz, {})",
                    net.bssid, net.frequency_mhz, net.encryption
                ),
                ip: None,
                mac: Some(net.bssid.clone()),
            });
        }
    }

    findings
}

/// Detect suspicious IoT devices: no hostname, no vendor, open unusual ports
fn detect_suspicious_iot(devices: &[Device]) -> Vec<PrivacyFinding> {
    let mut findings = Vec::new();

    for device in devices {
        let has_no_hostname = device.hostname.as_ref().is_none_or(|h| h.is_empty());
        let has_no_vendor = device.vendor.as_ref().is_none_or(|v| v.is_empty());
        let is_not_local = !device.is_local;
        let is_not_gateway = !device.is_gateway;

        // Devices with no identifying info and open ports are suspicious
        if has_no_hostname
            && has_no_vendor
            && is_not_local
            && is_not_gateway
            && !device.open_ports.is_empty()
        {
            let ports: Vec<String> = device
                .open_ports
                .iter()
                .map(|p| format!("{}/{}", p.number, p.protocol))
                .collect();
            findings.push(PrivacyFinding {
                severity: PrivacySeverity::Low,
                category: "Unknown Device".to_string(),
                title: "Unidentified Device with Open Ports".to_string(),
                description: format!("{} — ports: {}", device.ip, ports.join(", ")),
                ip: Some(device.ip.to_string()),
                mac: device.mac.as_ref().map(|m| m.to_string()),
            });
        }
    }

    findings
}

/// Detect potential evil twin APs (multiple APs with similar SSIDs but different BSSIDs)
fn detect_evil_twins(networks: &[WifiNetwork]) -> Vec<PrivacyFinding> {
    use std::collections::HashMap;

    let mut findings = Vec::new();
    let mut ssid_bssids: HashMap<String, Vec<String>> = HashMap::new();

    for net in networks {
        if !net.ssid.is_empty() {
            ssid_bssids
                .entry(net.ssid.clone())
                .or_default()
                .push(net.bssid.clone());
        }
    }

    for (ssid, bssids) in &ssid_bssids {
        if bssids.len() >= 2 {
            // Check if BSSIDs are from different vendors (different OUI prefixes)
            let oui_prefixes: Vec<String> = bssids.iter().map(|b| b[..8].to_string()).collect();
            let unique_ouis: std::collections::HashSet<_> = oui_prefixes.iter().collect();

            if unique_ouis.len() >= 2 {
                findings.push(PrivacyFinding {
                    severity: PrivacySeverity::Medium,
                    category: "Evil Twin".to_string(),
                    title: format!("Potential Evil Twin: \"{ssid}\""),
                    description: format!(
                        "{} APs with different vendors detected: {}",
                        bssids.len(),
                        bssids.join(", ")
                    ),
                    ip: None,
                    mac: None,
                });
            }
        }
    }

    findings
}

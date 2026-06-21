use crate::model::*;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

/// A potential hidden camera finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraFinding {
    pub ip: IpAddr,
    pub mac: Option<String>,
    pub vendor: Option<String>,
    pub hostname: Option<String>,
    pub reasons: Vec<String>,
}

/// Known camera vendor OUI prefixes (first 3 octets)
const CAMERA_VENDORS: &[&str] = &[
    "00:12:16", // Hikvision
    "00:1E:C0", // Hikvision (alt)
    "28:57:BE", // Hikvision
    "44:19:B6", // Hikvision
    "E0:50:8B", // Hikvision / Dahua (shared OUI)
    "24:86:13", // Dahua
    "3C:EF:8C", // Dahua
    "40:F4:EC", // Dahua
    "B0:C5:54", // Reolink
    "8C:1E:80", // Reolink
    "D8:EB:46", // Reolink
    "A4:BA:DB", // Amcrest
    "F0:F0:A4", // Amcrest
    "00:40:8C", // Axis
    "AC:CC:8E", // Axis
    "B8:A4:4F", // Axis
    "70:B3:D5", // Uniview
    "4C:11:BF", // Uniview
    "00:62:6E", // Foscam
    "00:9A:CD", // Foscam
    "2C:DC:78", // Wyze
    "D0:76:50", // Wyze
    "24:4B:FE", // TP-Link Tapo
    "5C:A6:E6", // TP-Link Tapo
    "30:DE:4B", // Ezviz
    "54:C9:DF", // Ezviz
];

/// Camera-related banner keywords
const CAMERA_BANNER_KEYWORDS: &[&str] = &[
    "camera",
    "cam",
    "rtsp",
    "onvif",
    "hikvision",
    "dahua",
    "reolink",
    "amcrest",
    "axis",
    "uniview",
    "foscam",
    "wyze",
    "ipc",
    "nvr",
    "dvr",
    "surveillance",
    "webcam",
    "ipcam",
];

/// Ports commonly associated with IP cameras
const CAMERA_PORTS: &[(u16, &str)] = &[
    (554, "RTSP"),
    (8554, "RTSP (alt)"),
    (8080, "HTTP (possible ONVIF)"),
    (80, "HTTP (possible ONVIF)"),
    (37777, "Dahua proprietary"),
    (34567, "Dahua video"),
    (8999, "Hikvision SDK"),
    (8000, "Hikvision ISAPI"),
];

/// Analyze devices for potential hidden cameras
pub fn detect_cameras(devices: &[Device]) -> Vec<CameraFinding> {
    let mut findings = Vec::new();

    for device in devices {
        let mut reasons = Vec::new();

        // Check 1: Known camera vendor from OUI
        if let Some(ref mac) = device.mac {
            if let Some(oui) = mac.oui() {
                let oui_upper = oui.to_uppercase();
                for vendor_prefix in CAMERA_VENDORS {
                    if oui_upper == vendor_prefix.to_uppercase() {
                        reasons.push(format!("Known camera vendor OUI: {}", oui));
                        break;
                    }
                }
            }
        }

        // Check 2: Camera-related ports open
        for port in &device.open_ports {
            if port.state == PortState::Open {
                for &(cam_port, desc) in CAMERA_PORTS {
                    if port.number == cam_port {
                        reasons.push(format!("Camera port {} open ({})", cam_port, desc));
                    }
                }
            }
        }

        // Check 3: Banner contains camera-related keywords
        for port in &device.open_ports {
            if let Some(ref banner) = port.banner {
                let banner_lower = banner.to_lowercase();
                for keyword in CAMERA_BANNER_KEYWORDS {
                    if banner_lower.contains(keyword) {
                        reasons.push(format!("Banner contains '{}': {}", keyword, truncate(banner, 80)));
                        break;
                    }
                }
            }
        }

        // Check 4: Vendor name contains camera keywords
        if let Some(ref vendor) = device.vendor {
            let vendor_lower = vendor.to_lowercase();
            for keyword in &["hikvision", "dahua", "reolink", "amcrest", "axis", "uniview", "foscam", "wyze", "camera", "surveillance"] {
                if vendor_lower.contains(keyword) {
                    reasons.push(format!("Camera vendor: {}", vendor));
                    break;
                }
            }
        }

        // Check 5: Device already classified as Camera
        if device.device_type == DeviceType::Camera {
            if reasons.is_empty() {
                reasons.push("Device classified as camera by fingerprinting".to_string());
            }
        }

        // Deduplicate reasons
        reasons.sort();
        reasons.dedup();

        if !reasons.is_empty() {
            findings.push(CameraFinding {
                ip: device.ip,
                mac: device.mac.as_ref().map(|m| m.to_string()),
                vendor: device.vendor.clone(),
                hostname: device.hostname.clone(),
                reasons,
            });
        }
    }

    findings
}

fn truncate(s: &str, max_len: usize) -> &str {
    if s.len() <= max_len {
        s
    } else {
        // Find the nearest valid UTF-8 boundary at or before max_len
        let mut end = max_len;
        while end > 0 && !s.is_char_boundary(end) {
            end -= 1;
        }
        &s[..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn make_device(ip: &str, mac: Option<&str>, vendor: Option<&str>) -> Device {
        Device {
            ip: IpAddr::V4(ip.parse::<Ipv4Addr>().unwrap()),
            mac: mac.map(|s| MacAddress::new(s)),
            hostname: None,
            vendor: vendor.map(|s| s.to_string()),
            device_type: DeviceType::Unknown,
            os_guess: None,
            open_ports: vec![],
            services: vec![],
            status: DeviceStatus::Online,
            first_seen: std::time::SystemTime::now(),
            last_seen: std::time::SystemTime::now(),
            rtt_ms: None,
            is_gateway: false,
            is_local: false,
        }
    }

    #[test]
    fn test_detect_camera_vendor() {
        let d = make_device("192.168.1.100", Some("00:12:16:AA:BB:CC"), None);
        let findings = detect_cameras(&[d]);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].reasons.iter().any(|r| r.contains("OUI")));
    }

    #[test]
    fn test_detect_camera_rtsp_port() {
        let mut d = make_device("192.168.1.101", None, None);
        d.open_ports = vec![Port {
            number: 554,
            protocol: Protocol::TCP,
            state: PortState::Open,
            service: Some("rtsp".to_string()),
            banner: None,
        }];
        let findings = detect_cameras(&[d]);
        assert_eq!(findings.len(), 1);
    }

    #[test]
    fn test_no_false_positive() {
        let d = make_device("192.168.1.200", Some("AA:BB:CC:DD:EE:FF"), Some("Apple"));
        let findings = detect_cameras(&[d]);
        assert!(findings.is_empty());
    }
}

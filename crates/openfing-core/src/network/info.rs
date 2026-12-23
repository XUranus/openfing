//! Network information helpers: public IP detection, DNS server detection, SSID detection.

use std::net::IpAddr;

/// Detect public IP via HTTP request to a public service
pub async fn detect_public_ip() -> Option<IpAddr> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .ok()?;

    // China-accessible JSON endpoint first, then plain-text global fallbacks
    if let Ok(resp) = client.get("https://api.ip.sb/jsonip").send().await {
        if let Ok(text) = resp.text().await {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                if let Some(ip_str) = v.get("ip").and_then(|v| v.as_str()) {
                    if let Ok(ip) = ip_str.parse::<IpAddr>() {
                        return Some(ip);
                    }
                }
            }
        }
    }

    for url in &[
        "https://api.ipify.org",
        "https://ifconfig.me/ip",
        "https://icanhazip.com",
    ] {
        if let Ok(resp) = client.get(*url).send().await {
            if let Ok(text) = resp.text().await {
                let trimmed = text.trim();
                if let Ok(ip) = trimmed.parse::<IpAddr>() {
                    return Some(ip);
                }
            }
        }
    }
    None
}

/// Detect DNS servers from the system
pub fn detect_dns_servers() -> Vec<IpAddr> {
    #[cfg(unix)]
    {
        detect_dns_servers_unix()
    }

    #[cfg(windows)]
    {
        detect_dns_servers_windows()
    }
}

/// Detect DNS servers from /etc/resolv.conf (Linux/macOS)
#[cfg(unix)]
fn detect_dns_servers_unix() -> Vec<IpAddr> {
    let mut servers = Vec::new();
    if let Ok(content) = std::fs::read_to_string("/etc/resolv.conf") {
        for line in content.lines() {
            let line = line.trim();
            if line.starts_with("nameserver") {
                if let Some(ip_str) = line.split_whitespace().nth(1) {
                    if let Ok(ip) = ip_str.parse::<IpAddr>() {
                        servers.push(ip);
                    }
                }
            }
        }
    }
    servers
}

/// Detect DNS servers on Windows via PowerShell
#[cfg(windows)]
fn detect_dns_servers_windows() -> Vec<IpAddr> {
    let mut servers = Vec::new();

    if let Ok(output) = std::process::Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-DnsClientServerAddress | Select-Object -ExpandProperty ServerAddresses",
        ])
        .output()
    {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            for line in stdout.lines() {
                let trimmed = line.trim();
                if let Ok(ip) = trimmed.parse::<IpAddr>() {
                    servers.push(ip);
                }
            }
        }
    }

    if servers.is_empty() {
        if let Ok(output) = std::process::Command::new("ipconfig").arg("/all").output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let mut in_dns_section = false;
                for line in stdout.lines() {
                    let trimmed = line.trim();
                    if trimmed.contains("DNS Servers") || trimmed.contains("DNS 服务器") {
                        in_dns_section = true;
                        if let Some(after_colon) = trimmed.split(':').nth(1) {
                            let ip_str = after_colon.trim();
                            if let Ok(ip) = ip_str.parse::<IpAddr>() {
                                servers.push(ip);
                            }
                        }
                        continue;
                    }
                    if in_dns_section {
                        if trimmed.is_empty()
                            || (trimmed.contains(':')
                                && !trimmed
                                    .chars()
                                    .next()
                                    .map_or(false, |c| c.is_ascii_digit() || c == '['))
                        {
                            in_dns_section = false;
                        } else if let Ok(ip) = trimmed.parse::<IpAddr>() {
                            servers.push(ip);
                        }
                    }
                }
            }
        }
    }

    servers
}

/// Detect WiFi SSID from system commands
pub fn detect_ssid() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = std::process::Command::new("iwgetid").arg("-r").output() {
            if output.status.success() {
                let ssid = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !ssid.is_empty() {
                    return Some(ssid);
                }
            }
        }
        if let Ok(output) = std::process::Command::new("nmcli")
            .args(["-t", "-f", "active,ssid", "dev", "wifi"])
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    if let Some(ssid) = line.strip_prefix("yes:") {
                        return Some(ssid.to_string());
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new(
            "/System/Library/PrivateFrameworks/Apple80211.framework/Versions/Current/Resources/airport",
        )
        .arg("-I")
        .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    if line.contains("SSID:") && !line.contains("BSSID") {
                        if let Some(ssid) = line.split(':').nth(1) {
                            return Some(ssid.trim().to_string());
                        }
                    }
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("netsh")
            .args(["wlan", "show", "interfaces"])
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("SSID") || trimmed.contains("SSID") {
                        if let Some(after_colon) = trimmed.split(':').last() {
                            let ssid = after_colon.trim();
                            if !ssid.is_empty() && ssid != "BSSID" {
                                return Some(ssid.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    None
}

/// Complete network information snapshot (includes computed fields)
#[derive(Debug, Clone, serde::Serialize)]
pub struct NetworkInfoSummary {
    pub interfaces: Vec<crate::model::NetworkInterface>,
    pub interface_count: usize,
    pub public_ip: Option<IpAddr>,
    pub dns_servers: Vec<IpAddr>,
    pub ssid: Option<String>,
}

/// Gather complete network information
pub async fn get_network_info() -> Result<NetworkInfoSummary, String> {
    let interfaces = crate::platform::get_interfaces().map_err(|e| e.to_string())?;
    let count = interfaces.len();
    let public_ip = detect_public_ip().await;
    let dns_servers = detect_dns_servers();
    let ssid = detect_ssid();

    Ok(NetworkInfoSummary {
        interfaces,
        interface_count: count,
        public_ip,
        dns_servers,
        ssid,
    })
}

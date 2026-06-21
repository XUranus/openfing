use openfing_core::network::speed::{run_speed_test, SpeedTestResult};
use openfing_core::network::dns_bench::{run_dns_benchmark, DnsBenchmarkReport};
use openfing_core::network::traceroute::{run_traceroute, TracerouteResult};
use openfing_core::platform;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

use super::scanner::ScannerState;

#[tauri::command]
pub async fn speed_test(state: tauri::State<'_, ScannerState>) -> Result<SpeedTestResult, String> {
    let result = speed_test_inner().await?;

    // Auto-save to DB
    let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref db) = *db_guard {
        if let Err(e) = db.record_speed_test(
            result.download_mbps,
            result.upload_mbps,
            result.ping_ms,
            result.jitter_ms,
            &result.server,
        ) {
            tracing::warn!("Failed to save speed test result: {}", e);
        }
    }

    Ok(result)
}

#[derive(Serialize, Deserialize)]
pub struct NetworkInfo {
    pub interfaces: Vec<openfing_core::model::NetworkInterface>,
    pub interface_count: usize,
    pub public_ip: Option<IpAddr>,
    pub dns_servers: Vec<IpAddr>,
    pub ssid: Option<String>,
}

#[tauri::command]
pub async fn get_network_info() -> Result<NetworkInfo, String> {
    get_network_info_inner().await
}

/// Core logic shared by Tauri command and HTTP RPC server
pub async fn speed_test_inner() -> Result<SpeedTestResult, String> {
    run_speed_test().await.map_err(|e| e.to_string())
}

/// Core logic shared by Tauri command and HTTP RPC server
pub async fn get_network_info_inner() -> Result<NetworkInfo, String> {
    let interfaces = platform::get_interfaces().map_err(|e| e.to_string())?;
    let count = interfaces.len();
    let public_ip = detect_public_ip().await;
    let dns_servers = detect_dns_servers();
    let ssid = detect_ssid();

    Ok(NetworkInfo {
        interfaces,
        interface_count: count,
        public_ip,
        dns_servers,
        ssid,
    })
}

/// Detect public IP via HTTP request to a public service
async fn detect_public_ip() -> Option<IpAddr> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .ok()?;

    // Try multiple services for reliability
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

/// Detect DNS servers from /etc/resolv.conf (Linux/macOS)
fn detect_dns_servers() -> Vec<IpAddr> {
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

/// Detect WiFi SSID from system commands
fn detect_ssid() -> Option<String> {
    // Linux: try iwgetid or nmcli
    #[cfg(target_os = "linux")]
    {
        // Try iwgetid first
        if let Ok(output) = std::process::Command::new("iwgetid").arg("-r").output() {
            if output.status.success() {
                let ssid = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !ssid.is_empty() {
                    return Some(ssid);
                }
            }
        }
        // Try nmcli
        if let Ok(output) = std::process::Command::new("nmcli")
            .args(["-t", "-f", "active,ssid", "dev", "wifi"])
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    if line.starts_with("yes:") {
                        return Some(line[4..].to_string());
                    }
                }
            }
        }
    }

    // macOS: try airport command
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

    None
}

/// Run comprehensive network health check
#[tauri::command]
pub async fn network_health_check(
    state: tauri::State<'_, super::scanner::ScannerState>,
) -> Result<openfing_core::network::health::NetworkHealthReport, String> {
    // Get gateway IP from last scan results
    let gateway_ip = {
        let devices = state.last_results.lock().unwrap_or_else(|e| e.into_inner());
        devices.iter().find(|d| d.is_gateway).map(|d| d.ip)
    };
    Ok(openfing_core::network::health::run_health_check(gateway_ip).await)
}

/// Send a test notification
#[tauri::command]
pub async fn send_test_notification(
    state: tauri::State<'_, super::scanner::ScannerState>,
) -> Result<(), String> {
    let settings_dir = state.settings_dir.lock().map(|g| g.clone()).unwrap_or_default();
    let settings_path = settings_dir.join("settings.json");
    let settings: super::settings::AppSettings = if settings_path.exists() {
        std::fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        return Err("No settings found".to_string());
    };

    if settings.email_enabled {
        let email_config = openfing_core::network::notify::EmailConfig {
            enabled: true,
            smtp_server: settings.smtp_server,
            smtp_port: settings.smtp_port,
            smtp_username: settings.smtp_username,
            smtp_password: settings.smtp_password,
            from_address: settings.email_from,
            to_address: settings.email_to,
            use_tls: true,
        };
        openfing_core::network::notify::send_email(
            &email_config,
            "OpenFing Test Notification",
            "This is a test notification from OpenFing. If you received this, email notifications are working correctly.",
        ).map_err(|e| e.to_string())?;
    }

    if settings.webhook_enabled {
        let webhook_config = openfing_core::network::notify::WebhookConfig {
            enabled: true,
            url: settings.webhook_url,
            secret: None,
        };
        openfing_core::network::notify::send_webhook(
            &webhook_config,
            "test",
            "OpenFing test notification",
        ).await.map_err(|e| e.to_string())?;
    }

    if !settings.email_enabled && !settings.webhook_enabled {
        return Err("No notification channels enabled".to_string());
    }

    Ok(())
}

/// Send a Wake-on-LAN magic packet to a device
#[tauri::command]
pub fn wake_on_lan(mac: String) -> Result<(), String> {
    openfing_core::network::wol::send_wol(&mac).map_err(|e| e.to_string())
}

/// Run DNS benchmark against multiple well-known servers
#[tauri::command]
pub async fn dns_benchmark(domain: Option<String>) -> Result<DnsBenchmarkReport, String> {
    run_dns_benchmark(domain.as_deref()).await.map_err(|e| e.to_string())
}

/// Run traceroute to a target host
#[tauri::command]
pub async fn traceroute(target: String, max_hops: Option<u8>) -> Result<TracerouteResult, String> {
    let ip: IpAddr = target.parse().map_err(|e: std::net::AddrParseError| e.to_string())?;
    run_traceroute(ip, max_hops, None).await.map_err(|e| e.to_string())
}

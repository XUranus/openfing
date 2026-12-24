//! Network tool commands: speed test, DNS benchmark, traceroute, health check, ISP benchmark, WoL, insights.
//!
//! These replace the kernel HTTP endpoints for network diagnostic tools.

use super::scan::AppState;
use openfing_core::network::bandwidth::{measure_device_bandwidth, DeviceBandwidth};
use openfing_core::network::dns_bench::DnsBenchmarkReport;
use openfing_core::network::health::{self, NetworkHealthReport};
use openfing_core::network::insights::{self, Insight};
use openfing_core::network::isp_bench::IspBenchResult;
use openfing_core::network::quality::{self, NetworkQualityScore};
use openfing_core::network::speed::SpeedTestResult;
use openfing_core::network::traceroute::TracerouteResult;
use openfing_core::network::wifi;
use openfing_core::storage::db::OutageRecord;
use tauri::State;

/// Run a network speed test (download, upload, ping, jitter) using Cloudflare servers.
/// Records the result to the database if available.
#[tauri::command]
pub async fn speed_test(state: State<'_, AppState>) -> Result<SpeedTestResult, String> {
    use std::sync::atomic::Ordering;
    state.speed_cancel.store(false, Ordering::SeqCst);
    let cancel = state.speed_cancel.clone();
    let cancel_future = async move {
        loop {
            if cancel.load(Ordering::SeqCst) {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
    };
    let result = tokio::select! {
        _ = cancel_future => return Err("Speed test cancelled".to_string()),
        r = openfing_core::network::speed::run_speed_test() => r.map_err(|e| e.to_string())?,
    };

    // Record to DB
    let db_guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(ref db) = *db_guard {
        if let Err(e) = db.record_speed_test(
            result.download_mbps,
            result.upload_mbps,
            result.ping_ms,
            result.jitter_ms,
            &result.server,
        ) {
            tracing::warn!("Failed to record speed test to DB: {}", e);
        }
    }

    Ok(result)
}

/// Cancel an in-progress speed test.
#[tauri::command]
pub async fn cancel_speed_test(state: State<'_, AppState>) -> Result<bool, String> {
    state
        .speed_cancel
        .store(true, std::sync::atomic::Ordering::SeqCst);
    Ok(true)
}

/// Benchmark multiple DNS servers and return latency comparisons.
/// Accepts an optional domain to query (defaults to "google.com").
#[tauri::command]
pub async fn dns_benchmark(domain: Option<String>) -> Result<DnsBenchmarkReport, String> {
    openfing_core::network::dns_bench::run_dns_benchmark(domain.as_deref())
        .await
        .map_err(|e| e.to_string())
}

/// Run a traceroute to the given target IP address.
/// Returns per-hop latency and hostname information.
#[tauri::command]
pub async fn traceroute(target: String, max_hops: Option<u8>) -> Result<TracerouteResult, String> {
    let ip: std::net::IpAddr = target.parse().map_err(|e| format!("Invalid IP: {e}"))?;
    openfing_core::network::traceroute::run_traceroute(ip, max_hops, None)
        .await
        .map_err(|e| e.to_string())
}

/// Compute a composite network quality score by running a speed test and
/// measuring latency/jitter/packet loss. Returns a weighted score 0-100.
static QUALITY_CACHE: std::sync::Mutex<Option<(u64, NetworkQualityScore)>> =
    std::sync::Mutex::new(None);

#[tauri::command]
pub async fn get_network_quality_score() -> Result<NetworkQualityScore, String> {
    let now = openfing_core::utils::now_epoch();
    if let Ok(guard) = QUALITY_CACHE.lock() {
        if let Some((ts, score)) = guard.as_ref() {
            if now.saturating_sub(*ts) < 300 {
                return Ok(score.clone());
            }
        }
    }

    // Run speed test for download/upload
    let speed = openfing_core::network::speed::run_speed_test()
        .await
        .map_err(|e| e.to_string())?;

    // Measure latency/jitter/loss via ICMP pings
    let latency_info = openfing_core::network::latency::measure_latency(std::net::IpAddr::V4(
        std::net::Ipv4Addr::new(8, 8, 8, 8),
    ))
    .await;

    let (latency_ms, jitter_ms, packet_loss) = match latency_info {
        Ok(info) => (info.rtt_ms, info.jitter_ms, info.packet_loss),
        Err(_) => (speed.ping_ms, speed.jitter_ms, 0.0),
    };

    let score = quality::compute_quality_score(
        latency_ms,
        jitter_ms,
        packet_loss,
        speed.download_mbps,
        speed.upload_mbps,
    );
    if let Ok(mut guard) = QUALITY_CACHE.lock() {
        *guard = Some((now, score.clone()));
    }
    Ok(score)
}

/// Run a comprehensive network health check (gateway reachability, internet latency,
/// jitter, packet loss, DNS leak detection, MTU discovery).
#[tauri::command]
pub async fn network_health_check(
    state: State<'_, AppState>,
) -> Result<NetworkHealthReport, String> {
    // Try to find the gateway IP from the last scan results
    let gateway_ip = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .find(|d| d.is_gateway)
        .map(|d| d.ip);

    let report = health::run_health_check(gateway_ip).await;
    Ok(report)
}

/// Run a full ISP benchmark: speed test plus ISP detection via external services.
/// Records the result to the database if available.
#[tauri::command]
pub async fn run_isp_benchmark(state: State<'_, AppState>) -> Result<IspBenchResult, String> {
    let result = openfing_core::network::isp_bench::run_isp_benchmark()
        .await
        .map_err(|e| e.to_string())?;

    // Record to DB
    let db_guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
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
            tracing::warn!("Failed to record ISP benchmark to DB: {}", e);
        }
    }

    Ok(result)
}

/// Send a Wake-on-LAN magic packet to the device with the given MAC address.
/// MAC should be in "XX:XX:XX:XX:XX:XX" format.
#[tauri::command]
pub async fn wake_on_lan(mac: String) -> Result<bool, String> {
    openfing_core::network::wol::send_wol(&mac).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Generate personalized network insights from the current scan results and history.
/// Covers security, performance, reliability, and optimization recommendations.
#[tauri::command]
pub async fn get_network_insights(state: State<'_, AppState>) -> Result<Vec<Insight>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let db_guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db_ref = db_guard.as_ref();

    Ok(insights::generate_insights(&devices, db_ref))
}

/// Scan for nearby WiFi networks
#[tauri::command]
pub async fn scan_wifi(interface: Option<String>) -> Result<Vec<wifi::WifiNetwork>, String> {
    let iface = interface
        .unwrap_or_else(|| wifi::find_wifi_interface().unwrap_or_else(|| "wlan0".to_string()));
    tokio::task::spawn_blocking(move || wifi::scan_wifi(&iface))
        .await
        .map_err(|e| format!("WiFi scan task failed: {e}"))?
        .map_err(|e| e.to_string())
}

/// Get WiFi channel analysis and recommendations
#[tauri::command]
pub async fn get_wifi_channels(interface: Option<String>) -> Result<wifi::WifiAnalysis, String> {
    let iface = interface
        .unwrap_or_else(|| wifi::find_wifi_interface().unwrap_or_else(|| "wlan0".to_string()));
    tokio::task::spawn_blocking(move || wifi::run_wifi_analysis(&iface))
        .await
        .map_err(|e| format!("WiFi analysis task failed: {e}"))?
        .map_err(|e| e.to_string())
}

/// Get bandwidth history for a specific device
#[tauri::command]
pub async fn get_bandwidth_history(
    state: State<'_, AppState>,
    ip: String,
    limit: Option<usize>,
) -> Result<Vec<openfing_core::storage::db::BandwidthHistoryEntry>, String> {
    let db_guard = state.scanner.db.lock().map_err(|e| e.to_string())?;
    let db = db_guard.as_ref().ok_or("Database not initialized")?;
    db.get_bandwidth_history(&ip, limit.unwrap_or(100))
        .map_err(|e| e.to_string())
}

/// Get current per-device bandwidth estimates
#[tauri::command]
pub async fn get_device_bandwidth(
    state: State<'_, AppState>,
) -> Result<Vec<DeviceBandwidth>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .map_err(|e| e.to_string())?
        .clone();
    let iface = openfing_core::platform::get_interfaces()
        .ok()
        .and_then(|ifaces| ifaces.into_iter().find(|i| !i.is_loopback))
        .map(|i| i.name)
        .unwrap_or_else(|| "eth0".to_string());
    Ok(measure_device_bandwidth(&iface, &devices))
}

/// Look up the vendor name for a MAC address using the OUI database.
/// MAC should be in "XX:XX:XX:XX:XX:XX" format (or any format with first 3 octets).
#[tauri::command]
pub async fn lookup_mac_vendor(mac: String) -> Option<String> {
    let mac_addr = openfing_core::model::MacAddress::new(&mac);
    mac_addr
        .oui()
        .and_then(openfing_core::fingerprint::oui::lookup_vendor)
}

/// Get internet outage history (paired down/up events)
#[tauri::command]
pub async fn get_outage_history(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> Result<Vec<OutageRecord>, String> {
    let db_guard = state.scanner.db.lock().map_err(|e| e.to_string())?;
    let db = db_guard.as_ref().ok_or("Database not initialized")?;
    db.get_outage_history(limit.unwrap_or(50))
        .map_err(|e| e.to_string())
}

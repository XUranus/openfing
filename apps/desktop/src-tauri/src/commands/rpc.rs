use axum::{
    extract::State as AxumState,
    http::StatusCode,
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Serialize;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Notify;

use super::scanner::ScannerState;

/// Shared state for the HTTP RPC server
#[derive(Clone)]
struct RpcState {
    scanner: ScannerState,
    settings_dir: PathBuf,
}

/// Unified error type for RPC responses with configurable status code
struct RpcError {
    message: String,
    status: StatusCode,
}

impl RpcError {
    fn internal(message: impl Into<String>) -> Self {
        Self { message: message.into(), status: StatusCode::INTERNAL_SERVER_ERROR }
    }
    fn bad_request(message: impl Into<String>) -> Self {
        Self { message: message.into(), status: StatusCode::BAD_REQUEST }
    }
}

impl IntoResponse for RpcError {
    fn into_response(self) -> axum::response::Response {
        let body = serde_json::json!({ "error": self.message });
        (self.status, Json(body)).into_response()
    }
}

/// Wrap a result into a JSON response
fn ok_json<T: Serialize>(value: T) -> impl IntoResponse {
    Json(serde_json::json!({ "ok": true, "data": value }))
}

/// Handle for the RPC server thread, used for graceful shutdown.
pub struct RpcHandle {
    shutdown: Arc<Notify>,
    _thread: std::thread::JoinHandle<()>,
}

impl Drop for RpcHandle {
    fn drop(&mut self) {
        self.shutdown.notify_one();
    }
}

/// Start the HTTP RPC server on a background tokio task.
/// Default port: 9877, override with OPENFING_RPC_PORT env var.
/// Returns a handle that shuts down the server when dropped.
pub fn start_rpc_server(scanner: ScannerState, settings_dir: PathBuf) -> RpcHandle {
    let port = std::env::var("OPENFING_RPC_PORT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(9877u16);

    let state = RpcState {
        scanner,
        settings_dir,
    };

    // CORS: only allow requests from localhost origins
    let cors = tower_http::cors::CorsLayer::new()
        .allow_origin([
            "http://localhost".parse::<axum::http::HeaderValue>().unwrap(),
            "http://127.0.0.1".parse::<axum::http::HeaderValue>().unwrap(),
            format!("http://localhost:{}", port).parse().unwrap(),
            format!("http://127.0.0.1:{}", port).parse().unwrap(),
        ])
        .allow_methods(tower_http::cors::Any)
        .allow_headers(tower_http::cors::Any);

    let app = Router::new()
        // health
        .route("/api/health", get(health))
        // scanner commands
        .route("/api/check_scan_permissions", post(check_scan_permissions))
        .route("/api/request_elevation", post(request_elevation_rpc))
        .route("/api/get_interfaces", post(get_interfaces))
        .route("/api/scan_network", post(scan_network))
        .route("/api/scan_host", post(scan_host))
        .route("/api/get_security_findings", post(get_security_findings))
        .route("/api/get_router_vulns", post(get_router_vulns_rpc))
        .route("/api/scan_udp_ports", post(scan_udp_ports_rpc))
        .route("/api/get_scan_history", post(get_scan_history_rpc))
        .route("/api/get_scan_progress", post(get_scan_progress_rpc))
        // new feature commands
        .route("/api/get_timeline", post(get_timeline_rpc))
        .route("/api/get_camera_findings", post(get_camera_findings_rpc))
        .route("/api/get_speed_history", post(get_speed_history_rpc))
        .route("/api/get_presence_history", post(get_presence_history_rpc))
        .route("/api/get_all_presence", post(get_all_presence_rpc))
        .route("/api/block_device", post(block_device_rpc))
        .route("/api/unblock_device", post(unblock_device_rpc))
        .route("/api/get_blocked_devices", post(get_blocked_devices_rpc))
        .route("/api/add_schedule_rule", post(add_schedule_rule_rpc))
        .route("/api/remove_schedule_rule", post(remove_schedule_rule_rpc))
        .route("/api/get_schedule_rules", post(get_schedule_rules_rpc))
        .route("/api/run_isp_benchmark", post(run_isp_benchmark_rpc))
        .route("/api/get_isp_history", post(get_isp_history_rpc))
        .route("/api/get_bandwidth_stats", post(get_bandwidth_stats_rpc))
        // network commands
        .route("/api/speed_test", post(speed_test))
        .route("/api/get_network_info", post(get_network_info))
        .route("/api/wake_on_lan", post(wake_on_lan_rpc))
        .route("/api/dns_benchmark", post(dns_benchmark_rpc))
        .route("/api/traceroute", post(traceroute_rpc))
        .route("/api/network_health_check", post(network_health_check_rpc))
        .route("/api/send_test_notification", post(send_test_notification_rpc))
        .route("/api/get_network_insights", post(get_network_insights_rpc))
        .route("/api/get_networks", post(get_networks_rpc))
        .route("/api/scan_interface", post(scan_interface_rpc))
        // settings commands
        .route("/api/get_settings", post(get_settings_rpc))
        .route("/api/save_settings", post(save_settings_rpc))
        .layer(cors)
        .with_state(state);

    let shutdown = Arc::new(Notify::new());
    let shutdown_clone = shutdown.clone();

    // Spawn on a dedicated thread with its own tokio runtime,
    // since Tauri's setup hook is synchronous (no reactor running).
    let thread = std::thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().expect("Failed to create RPC tokio runtime");
        rt.block_on(async move {
            let addr = SocketAddr::from(([127, 0, 0, 1], port));
            tracing::info!("RPC server listening on http://{}", addr);
            let listener = match tokio::net::TcpListener::bind(addr).await {
                Ok(l) => l,
                Err(e) => {
                    tracing::error!("RPC server failed to bind {}: {}", addr, e);
                    return;
                }
            };

            // Graceful shutdown: wait for either the server to exit or the shutdown signal
            tokio::select! {
                result = axum::serve(listener, app) => {
                    if let Err(e) = result {
                        tracing::error!("RPC server error: {}", e);
                    }
                }
                _ = shutdown_clone.notified() => {
                    tracing::info!("RPC server shutting down");
                }
            }
        });
    });

    RpcHandle { shutdown, _thread: thread }
}

// ── Health ──────────────────────────────────────────────

async fn health() -> impl IntoResponse {
    Json(serde_json::json!({ "status": "ok" }))
}

// ── Scanner commands ────────────────────────────────────

async fn check_scan_permissions() -> impl IntoResponse {
    let result = super::scanner::check_scan_permissions();
    ok_json(result)
}

/// RPC handler for elevation — delegates to shared do_request_elevation()
/// via spawn_blocking to avoid blocking the async runtime (F8).
async fn request_elevation_rpc() -> impl IntoResponse {
    match tokio::task::spawn_blocking(super::scanner::do_request_elevation).await {
        Ok(Ok(result)) => ok_json(result).into_response(),
        Ok(Err(e)) => RpcError::internal(e).into_response(),
        Err(e) => RpcError::internal(format!("Task join error: {}", e)).into_response(),
    }
}

async fn get_interfaces() -> impl IntoResponse {
    match super::scanner::get_interfaces() {
        Ok(ifaces) => ok_json(ifaces).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

async fn scan_network(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let iface: openfing_core::model::NetworkInterface = match serde_json::from_value(
        body.get("interface").cloned().unwrap_or(serde_json::Value::Null),
    ) {
        Ok(v) => v,
        Err(e) => return RpcError::bad_request(format!("Invalid interface: {}", e)).into_response(),
    };

    match super::scanner::scan_network_inner(iface, &state.scanner).await {
        Ok(devices) => ok_json(devices).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

async fn scan_host(
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let iface: openfing_core::model::NetworkInterface = match serde_json::from_value(
        body.get("interface").cloned().unwrap_or(serde_json::Value::Null),
    ) {
        Ok(v) => v,
        Err(e) => return RpcError::bad_request(format!("Invalid interface: {}", e)).into_response(),
    };

    let ip_str = match body.get("ip").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'ip' field").into_response(),
    };

    match super::scanner::scan_host_inner(iface, &ip_str).await {
        Ok(device) => ok_json(device).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

async fn get_security_findings(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let devices = match state.scanner.last_results.lock() {
        Ok(d) => d,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    let findings = openfing_core::scanner::security::analyze_all(&devices);
    ok_json(findings).into_response()
}

async fn get_scan_history_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let limit = body.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.get_scan_history(limit) {
            Ok(entries) => ok_json(entries).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => ok_json(Vec::<serde_json::Value>::new()).into_response(),
    }
}

async fn get_router_vulns_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let devices = match state.scanner.last_results.lock() {
        Ok(d) => d,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    let findings = openfing_core::scanner::router_vuln::analyze_all_routers(&devices);
    ok_json(findings).into_response()
}

async fn scan_udp_ports_rpc(
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let ip = match body.get("ip").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'ip' field").into_response(),
    };
    match super::scanner::scan_udp_ports(ip).await {
        Ok(ports) => ok_json(ports).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

async fn get_scan_progress_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let progress = state.scanner.scan_progress.lock().ok()
        .and_then(|g| g.clone());
    ok_json(progress).into_response()
}

// ── Network commands ────────────────────────────────────

async fn speed_test(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    match super::network::speed_test_inner().await {
        Ok(result) => {
            // Persist to DB (same as Tauri command)
            let db_guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref db) = *db_guard {
                if let Err(e) = db.record_speed_test(
                    result.download_mbps,
                    result.upload_mbps,
                    result.ping_ms,
                    result.jitter_ms,
                    &result.server,
                ) {
                    tracing::warn!("Failed to save speed test result via RPC: {}", e);
                }
            }
            ok_json(result).into_response()
        }
        Err(e) => RpcError::internal(e).into_response(),
    }
}

async fn get_network_info() -> impl IntoResponse {
    match super::network::get_network_info_inner().await {
        Ok(info) => ok_json(info).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

async fn wake_on_lan_rpc(
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let mac = match body.get("mac").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'mac' field").into_response(),
    };
    match openfing_core::network::wol::send_wol(&mac) {
        Ok(()) => ok_json(serde_json::json!({"sent": true, "mac": mac})).into_response(),
        Err(e) => RpcError::internal(e.to_string()).into_response(),
    }
}

async fn dns_benchmark_rpc(
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let domain = body.get("domain").and_then(|v| v.as_str()).map(|s| s.to_string());
    match super::network::dns_benchmark(domain).await {
        Ok(report) => ok_json(report).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

async fn traceroute_rpc(
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let target = match body.get("target").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'target' field").into_response(),
    };
    let max_hops = body.get("max_hops").and_then(|v| v.as_u64()).map(|v| v as u8);
    match super::network::traceroute(target, max_hops).await {
        Ok(result) => ok_json(result).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

// ── Settings commands ───────────────────────────────────

async fn get_settings_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let path = state.settings_dir.join("settings.json");
    if !path.exists() {
        return ok_json(super::settings::AppSettings::default()).into_response();
    }

    match std::fs::read_to_string(&path) {
        Ok(content) => match serde_json::from_str::<super::settings::AppSettings>(&content) {
            Ok(settings) => ok_json(settings).into_response(),
            Err(_) => {
                // Corrupted settings file — fall back to defaults
                ok_json(super::settings::AppSettings::default()).into_response()
            }
        },
        Err(e) => RpcError::internal(format!("Failed to read settings: {}", e)).into_response(),
    }
}

async fn save_settings_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(settings): Json<super::settings::AppSettings>,
) -> impl IntoResponse {
    let path = state.settings_dir.join("settings.json");

    if let Some(parent) = path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            return RpcError::internal(format!("Failed to create config dir: {}", e)).into_response();
        }
    }

    match serde_json::to_string_pretty(&settings) {
        Ok(json) => match std::fs::write(&path, json) {
            Ok(_) => ok_json(serde_json::json!({"saved": true})).into_response(),
            Err(e) => RpcError::internal(format!("Failed to write settings: {}", e)).into_response(),
        },
        Err(e) => RpcError::internal(format!("Failed to serialize settings: {}", e)).into_response(),
    }
}

// ── New feature RPC handlers ─────────────────────────────

async fn get_timeline_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let limit = body.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;
    let offset = body.get("offset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.get_events(limit, offset) {
            Ok(events) => ok_json(events).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => ok_json(Vec::<serde_json::Value>::new()).into_response(),
    }
}

async fn get_camera_findings_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let devices = match state.scanner.last_results.lock() {
        Ok(d) => d,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    let findings = openfing_core::scanner::camera_detect::detect_cameras(&devices);
    ok_json(findings).into_response()
}

async fn get_speed_history_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let limit = body.get("limit").and_then(|v| v.as_u64()).unwrap_or(30) as usize;
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.get_speed_history(limit) {
            Ok(entries) => ok_json(entries).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => ok_json(Vec::<serde_json::Value>::new()).into_response(),
    }
}

async fn get_presence_history_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let ip = match body.get("ip").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'ip' field").into_response(),
    };
    let limit = body.get("limit").and_then(|v| v.as_u64()).unwrap_or(50) as usize;
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.get_presence_history(&ip, limit) {
            Ok(events) => ok_json(events).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => ok_json(Vec::<serde_json::Value>::new()).into_response(),
    }
}

async fn get_all_presence_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let devices = match state.scanner.last_results.lock() {
        Ok(d) => d,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };

    let mut result = Vec::new();
    for device in &*devices {
        let is_online = device.status == openfing_core::model::DeviceStatus::Online;
        let last_event = match db_guard.as_ref() {
            Some(db) => db.get_last_presence_event(&device.ip.to_string()).ok().flatten(),
            None => None,
        };
        let since = last_event.as_ref().map(|e| e.timestamp);
        result.push(serde_json::json!({
            "ip": device.ip.to_string(),
            "mac": device.mac.as_ref().map(|m| m.to_string()),
            "hostname": device.hostname,
            "vendor": device.vendor,
            "is_online": is_online,
            "since": since,
        }));
    }
    ok_json(result).into_response()
}

async fn block_device_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let ip = match body.get("ip").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'ip' field").into_response(),
    };
    let mac = body.get("mac").and_then(|v| v.as_str()).map(|s| s.to_string());
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.block_device(&ip, mac.as_deref(), "manual") {
            Ok(_) => ok_json(serde_json::json!({"blocked": true})).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => RpcError::internal("No database available").into_response(),
    }
}

async fn unblock_device_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let ip = match body.get("ip").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'ip' field").into_response(),
    };
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.unblock_device(&ip) {
            Ok(_) => ok_json(serde_json::json!({"unblocked": true})).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => RpcError::internal("No database available").into_response(),
    }
}

async fn get_blocked_devices_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.get_blocked_devices() {
            Ok(devices) => ok_json(devices).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => ok_json(Vec::<serde_json::Value>::new()).into_response(),
    }
}

// ── Schedule Rules (Parental Controls) ──────────────────

async fn add_schedule_rule_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let device_ip = match body.get("device_ip").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'device_ip' field").into_response(),
    };
    let start = match body.get("block_start_hour").and_then(|v| v.as_i64()) {
        Some(v) => v as i32,
        None => return RpcError::bad_request("Missing 'block_start_hour' field").into_response(),
    };
    let end = match body.get("block_end_hour").and_then(|v| v.as_i64()) {
        Some(v) => v as i32,
        None => return RpcError::bad_request("Missing 'block_end_hour' field").into_response(),
    };
    let days = match body.get("days_of_week").and_then(|v| v.as_str()) {
        Some(s) => s.to_string(),
        None => return RpcError::bad_request("Missing 'days_of_week' field").into_response(),
    };
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.add_schedule_rule(&device_ip, start, end, &days) {
            Ok(id) => ok_json(serde_json::json!({"id": id})).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => RpcError::internal("No database available").into_response(),
    }
}

async fn remove_schedule_rule_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let id = match body.get("id").and_then(|v| v.as_i64()) {
        Some(v) => v,
        None => return RpcError::bad_request("Missing 'id' field").into_response(),
    };
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.remove_schedule_rule(id) {
            Ok(_) => ok_json(serde_json::json!({"removed": true})).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => RpcError::internal("No database available").into_response(),
    }
}

async fn get_schedule_rules_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.get_schedule_rules() {
            Ok(rules) => ok_json(rules).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => ok_json(Vec::<serde_json::Value>::new()).into_response(),
    }
}

// ── ISP Benchmark ───────────────────────────────────────

async fn run_isp_benchmark_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    match openfing_core::network::isp_bench::run_isp_benchmark().await {
        Ok(result) => {
            let db_guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(ref db) = *db_guard {
                let _ = db.record_isp_benchmark(
                    result.download_mbps, result.upload_mbps,
                    result.ping_ms, result.jitter_ms,
                    result.public_ip.as_deref(), result.isp_name.as_deref(),
                    &result.server,
                );
            }
            ok_json(result).into_response()
        }
        Err(e) => RpcError::internal(e.to_string()).into_response(),
    }
}

async fn get_isp_history_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let limit = body.get("limit").and_then(|v| v.as_u64()).unwrap_or(30) as usize;
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    match db_guard.as_ref() {
        Some(db) => match db.get_isp_history(limit) {
            Ok(entries) => ok_json(entries).into_response(),
            Err(e) => RpcError::internal(e.to_string()).into_response(),
        },
        None => ok_json(Vec::<serde_json::Value>::new()).into_response(),
    }
}

// ── Bandwidth ───────────────────────────────────────────

async fn get_bandwidth_stats_rpc() -> impl IntoResponse {
    let stats = openfing_core::network::bandwidth::read_all_interface_stats();
    ok_json(stats)
}

// ── Network Health Check ────────────────────────────────

async fn network_health_check_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let gateway_ip = {
        let devices = state.scanner.last_results.lock().unwrap_or_else(|e| e.into_inner());
        devices.iter().find(|d| d.is_gateway).map(|d| d.ip)
    };
    let report = openfing_core::network::health::run_health_check(gateway_ip).await;
    ok_json(report)
}

// ── Notifications ───────────────────────────────────────

async fn send_test_notification_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let settings_dir = state.settings_dir.clone();
    let settings_path = settings_dir.join("settings.json");
    let settings: super::settings::AppSettings = if settings_path.exists() {
        std::fs::read_to_string(&settings_path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    } else {
        return RpcError::bad_request("No settings found").into_response();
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
        if let Err(e) = openfing_core::network::notify::send_email(
            &email_config,
            "OpenFing Test Notification",
            "This is a test notification from OpenFing.",
        ) {
            return RpcError::internal(e.to_string()).into_response();
        }
    }

    ok_json(serde_json::json!({"sent": true})).into_response()
}

// ── Network Insights ────────────────────────────────────

async fn get_network_insights_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let devices = match state.scanner.last_results.lock() {
        Ok(d) => d,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    let db_guard = match state.scanner.db.lock() {
        Ok(g) => g,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    let insights = openfing_core::network::insights::generate_insights(&devices, db_guard.as_ref());
    ok_json(insights).into_response()
}

// ── Multi-Network ───────────────────────────────────────

async fn get_networks_rpc(
    AxumState(state): AxumState<RpcState>,
) -> impl IntoResponse {
    let networks = match state.scanner.networks.lock() {
        Ok(n) => n,
        Err(e) => return RpcError::internal(format!("Lock error: {}", e)).into_response(),
    };
    let result: Vec<_> = networks.values().cloned().collect();
    ok_json(result).into_response()
}

async fn scan_interface_rpc(
    AxumState(state): AxumState<RpcState>,
    Json(body): Json<serde_json::Value>,
) -> impl IntoResponse {
    let iface: openfing_core::model::NetworkInterface = match serde_json::from_value(
        body.get("interface").cloned().unwrap_or(serde_json::Value::Null),
    ) {
        Ok(v) => v,
        Err(e) => return RpcError::bad_request(format!("Invalid interface: {}", e)).into_response(),
    };

    match super::scanner::scan_interface_inner(iface, &state.scanner).await {
        Ok(devices) => ok_json(devices).into_response(),
        Err(e) => RpcError::internal(e).into_response(),
    }
}

//! Open REST API and embedded status dashboard for external integrations.

use axum::{
    extract::{Path, Query, State as AxumState},
    http::StatusCode,
    middleware,
    response::{Html, Json},
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::info;

use crate::state::ScannerState;

const DASHBOARD_HTML: &str = include_str!("dashboard.html");

#[derive(Debug, Clone)]
pub struct ApiConfig {
    /// Address to bind. Desktop defaults to 127.0.0.1; the headless agent can
    /// opt into a LAN/container bind (e.g. 0.0.0.0) explicitly.
    pub bind: IpAddr,
    pub port: u16,
    pub api_key: Option<String>,
    /// Optional agent identifier exposed by `/api/v1/info`.
    pub agent_id: Option<String>,
    /// Optional interface selector (name or IP) used for API-triggered scans.
    pub interface: Option<String>,
}

#[derive(Clone)]
struct ApiState {
    scanner: ScannerState,
    api_key: Option<String>,
    bind: IpAddr,
    port: u16,
    agent_id: Option<String>,
    interface: Option<String>,
    started_at: u64,
}

pub async fn start_api_server(scanner: ScannerState, config: ApiConfig) -> anyhow::Result<()> {
    let api_state = Arc::new(ApiState {
        scanner,
        api_key: config.api_key.clone(),
        bind: config.bind,
        port: config.port,
        agent_id: config.agent_id.clone(),
        interface: config.interface.clone(),
        started_at: crate::utils::now_epoch(),
    });

    let mut api = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/info", get(get_info))
        .route("/api/v1/interfaces", get(get_interfaces))
        .route("/api/v1/progress", get(get_progress))
        .route("/api/v1/devices", get(get_devices))
        .route("/api/v1/devices/:ip", get(get_device))
        .route("/api/v1/events", get(get_events))
        .route("/api/v1/stats", get(get_stats))
        .route("/api/v1/scan", post(trigger_scan))
        .with_state(api_state.clone());

    if config.api_key.is_some() {
        api = api.layer(middleware::from_fn_with_state(
            api_state.clone(),
            auth_middleware,
        ));
    }

    // Public identity document used by scanners (including the Android app)
    // to recognize an OpenFing Agent. It exposes only protocol metadata, never
    // device data or API credentials.
    let identity = Router::new()
        .route("/.well-known/openfing-agent", get(get_identity))
        .with_state(api_state.clone());

    // The HTML shell is intentionally unauthenticated so a browser can load it
    // and ask for the API key before reading any data.
    let app = Router::new()
        .route("/", get(dashboard))
        .route("/status", get(dashboard))
        .merge(identity)
        .merge(api);

    let addr = SocketAddr::new(config.bind, config.port);
    info!("API server starting on {}", addr);
    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
}

async fn dashboard() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

async fn auth_middleware(
    AxumState(state): AxumState<Arc<ApiState>>,
    req: axum::extract::Request,
    next: middleware::Next,
) -> Result<axum::response::Response, StatusCode> {
    if let Some(ref expected_key) = state.api_key {
        let provided = req
            .headers()
            .get("X-API-Key")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        if !constant_time_eq(provided.as_bytes(), expected_key.as_bytes()) {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }
    Ok(next.run(req).await)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

/// Public unauthenticated identity document for LAN discovery.
async fn get_identity(AxumState(state): AxumState<Arc<ApiState>>) -> Json<serde_json::Value> {
    let is_agent = state
        .agent_id
        .as_deref()
        .map(|id| !id.trim().is_empty())
        .unwrap_or(false);
    Json(serde_json::json!({
        "app": if is_agent { "openfing-agent" } else { "openfing-desktop" },
        "name": if is_agent { "OpenFing Agent" } else { "OpenFing" },
        "version": env!("CARGO_PKG_VERSION"),
        "agent_id": state.agent_id.clone().unwrap_or_default(),
        "platform": format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        "interface": state.interface.clone(),
        "api_port": state.port,
        "api_key_required": state.api_key.is_some(),
    }))
}

async fn get_info(
    AxumState(state): AxumState<Arc<ApiState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let settings = crate::state::load_app_settings(&state.scanner);
    let progress = state
        .scanner
        .scan_progress
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .clone();
    let device_count = state
        .scanner
        .last_results
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .len();
    let db_connected = state
        .scanner
        .db
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .is_some();
    let now = crate::utils::now_epoch();

    Ok(Json(serde_json::json!({
        "name": "OpenFing Agent",
        "version": env!("CARGO_PKG_VERSION"),
        "agent_id": state.agent_id,
        "interface": state.interface,
        "bind": state.bind.to_string(),
        "port": state.port,
        "api_key_required": state.api_key.is_some(),
        "started_at": state.started_at,
        "uptime_secs": now.saturating_sub(state.started_at),
        "scan_interval_secs": settings.auto_scan_interval_secs,
        "extended_ports": settings.use_extended_ports,
        "scan_timeout_ms": settings.scan_timeout_ms,
        "port_scan_concurrency": settings.port_scan_concurrency,
        "device_count": device_count,
        "db_connected": db_connected,
        "scan_progress": progress,
    })))
}

async fn get_interfaces(
    AxumState(_state): AxumState<Arc<ApiState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let interfaces =
        crate::platform::get_interfaces().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(serde_json::json!({ "interfaces": interfaces })))
}

async fn get_progress(
    AxumState(state): AxumState<Arc<ApiState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let progress = state
        .scanner
        .scan_progress
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .clone();
    Ok(Json(serde_json::json!({ "progress": progress })))
}

async fn get_devices(
    AxumState(state): AxumState<Arc<ApiState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .clone();
    Ok(Json(
        serde_json::json!({ "devices": devices, "count": devices.len() }),
    ))
}

async fn get_device(
    AxumState(state): AxumState<Arc<ApiState>>,
    Path(ip_str): Path<String>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let ip: std::net::IpAddr = ip_str.parse().map_err(|_| StatusCode::BAD_REQUEST)?;
    let devices = state
        .scanner
        .last_results
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .clone();
    match devices.iter().find(|d| d.ip == ip) {
        Some(device) => Ok(Json(serde_json::json!({ "device": device }))),
        None => Err(StatusCode::NOT_FOUND),
    }
}

#[derive(Deserialize)]
struct EventsQuery {
    since: Option<u64>,
    limit: Option<usize>,
}

async fn get_events(
    AxumState(state): AxumState<Arc<ApiState>>,
    Query(query): Query<EventsQuery>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let guard = state
        .scanner
        .db
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let db = guard.as_ref().ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
    let events = if let Some(since) = query.since {
        db.get_events_since(since)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    } else {
        db.get_events(query.limit.unwrap_or(100), 0)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    };
    Ok(Json(
        serde_json::json!({ "events": events, "count": events.len() }),
    ))
}

async fn get_stats(
    AxumState(state): AxumState<Arc<ApiState>>,
) -> Result<Json<serde_json::Value>, StatusCode> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .clone();
    let total = devices.len();
    let online = devices
        .iter()
        .filter(|d| d.status == crate::model::DeviceStatus::Online)
        .count();
    Ok(Json(serde_json::json!({
        "total_devices": total,
        "online_devices": online,
        "offline_devices": total - online
    })))
}

async fn trigger_scan(AxumState(state): AxumState<Arc<ApiState>>) -> Json<serde_json::Value> {
    let state_clone = state.scanner.clone();
    let selector = state.interface.clone();
    tokio::spawn(async move {
        let interfaces = match crate::platform::get_interfaces() {
            Ok(ifaces) => ifaces,
            Err(e) => {
                tracing::warn!("API-triggered scan failed to enumerate interfaces: {e}");
                return;
            }
        };
        let iface = match selector {
            Some(selector) => interfaces
                .into_iter()
                .find(|i| i.name == selector || i.ip.to_string() == selector),
            None => interfaces.into_iter().find(|i| !i.is_loopback && i.is_up),
        };
        if let Some(iface) = iface {
            if let Err(e) = crate::state::scan_network_inner(iface, &state_clone).await {
                tracing::warn!("API-triggered scan failed: {}", e);
            }
        } else {
            tracing::warn!("API-triggered scan skipped: no usable network interface");
        }
    });
    Json(serde_json::json!({ "status": "scan_started" }))
}

//! Open REST API for external integrations.

use axum::{
    extract::{Path, Query, State as AxumState},
    http::StatusCode,
    middleware,
    response::Json,
    routing::{get, post},
    Router,
};
use serde::Deserialize;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;
use tracing::info;

use crate::state::ScannerState;

#[derive(Debug, Clone)]
pub struct ApiConfig {
    pub port: u16,
    pub api_key: Option<String>,
}

#[derive(Clone)]
struct ApiState {
    scanner: ScannerState,
    api_key: Option<String>,
}

pub async fn start_api_server(scanner: ScannerState, config: ApiConfig) -> anyhow::Result<()> {
    let api_state = Arc::new(ApiState {
        scanner,
        api_key: config.api_key.clone(),
    });

    let mut app = Router::new()
        .route("/api/v1/health", get(health))
        .route("/api/v1/devices", get(get_devices))
        .route("/api/v1/devices/:ip", get(get_device))
        .route("/api/v1/events", get(get_events))
        .route("/api/v1/stats", get(get_stats))
        .route("/api/v1/scan", post(trigger_scan))
        .with_state(api_state.clone());

    if config.api_key.is_some() {
        app = app.layer(middleware::from_fn_with_state(api_state.clone(), auth_middleware));
    }

    let bind_ip = if config.api_key.is_some() {
        [0, 0, 0, 0]
    } else {
        tracing::warn!("API server starting WITHOUT authentication (no api_key set). Binding to localhost only.");
        [127, 0, 0, 1]
    };
    let addr = SocketAddr::from((bind_ip, config.port));
    info!("API server starting on {}", addr);
    let listener = TcpListener::bind(addr).await?;
    axum::serve(listener, app).await?;
    Ok(())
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
        if provided != expected_key {
            return Err(StatusCode::UNAUTHORIZED);
        }
    }
    Ok(next.run(req).await)
}

async fn health() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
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
    let db = guard
        .as_ref()
        .ok_or(StatusCode::INTERNAL_SERVER_ERROR)?;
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
    tokio::spawn(async move {
        let iface = crate::platform::get_interfaces()
            .ok()
            .and_then(|ifaces| ifaces.into_iter().find(|i| !i.is_loopback));
        if let Some(iface) = iface {
            let config = crate::state::build_scan_config(&state_clone);
            let scanner = crate::scanner::Scanner::with_config(iface, config);
            if let Ok(devices) = scanner.full_scan().await {
                let mut d = devices.clone();
                crate::fingerprint::fingerprint_all(&mut d);

                // Update in-memory results
                {
                    let mut last = state_clone
                        .last_results
                        .lock()
                        .unwrap_or_else(|e| e.into_inner());
                    *last = d.clone();
                }

                // Persist to database
                let db_guard = state_clone
                    .db
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                if let Some(ref db) = *db_guard {
                    let _ = db.save_devices(&d);
                }
            }
        }
    });
    Json(serde_json::json!({ "status": "scan_started" }))
}

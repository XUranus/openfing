//! HTTP API and dashboard for the OpenFing Hub.

use crate::alerts::AlertService;
use crate::config::VERSION;
use crate::db::{EnrollInfo, HubDb, PairingCodeInfo, SyncInfo};
use crate::error::HubError;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Json, Router};
use rand::Rng;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

const DASHBOARD_HTML: &str = include_str!("dashboard.html");

#[derive(Clone)]
pub struct HubState {
    pub db: Arc<HubDb>,
    pub admin_token_hash: String,
    pub pairing_ttl_secs: u64,
    pub alerts: AlertService,
    pub offline_after_secs: u64,
}

impl HubState {
    pub fn new(
        db: HubDb,
        admin_token: &str,
        pairing_ttl_secs: u64,
        alerts: AlertService,
        offline_after_secs: u64,
    ) -> Self {
        Self {
            db: Arc::new(db),
            admin_token_hash: hash_token(admin_token),
            pairing_ttl_secs,
            alerts,
            offline_after_secs,
        }
    }
}

pub fn hash_token(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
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

fn header_token(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    {
        if let Some(token) = auth.strip_prefix("Bearer ") {
            let token = token.trim();
            if !token.is_empty() {
                return Some(token.to_string());
            }
        }
    }
    headers
        .get("X-API-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn require_admin(state: &HubState, headers: &HeaderMap) -> Result<(), HubError> {
    let token = header_token(headers).ok_or(HubError::Unauthorized)?;
    let provided = hash_token(&token);
    if constant_time_eq(provided.as_bytes(), state.admin_token_hash.as_bytes()) {
        Ok(())
    } else {
        Err(HubError::Unauthorized)
    }
}

fn require_agent(state: &HubState, headers: &HeaderMap) -> Result<String, HubError> {
    let token = header_token(headers).ok_or(HubError::Unauthorized)?;
    let token_hash = hash_token(&token);
    state
        .db
        .agent_id_for_token_hash(&token_hash)?
        .ok_or(HubError::Unauthorized)
}

fn generate_pairing_code() -> String {
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut rng = rand::thread_rng();
    (0..8)
        .map(|_| ALPHABET[rng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}

pub fn router(state: HubState) -> Router {
    Router::new()
        .route("/", get(dashboard))
        .route("/status", get(dashboard))
        .route("/api/v1/health", get(health))
        .route("/api/v1/agents/enroll", post(enroll))
        .route("/api/v1/agents/sync", post(sync))
        .route("/api/v1/agents/commands/:id/ack", post(ack_command))
        .route(
            "/api/v1/admin/pairing-codes",
            get(list_pairing_codes).post(create_pairing_code),
        )
        .route("/api/v1/admin/agents", get(list_agents))
        .route("/api/v1/admin/agents/:id/devices", get(agent_devices))
        .route("/api/v1/admin/agents/:id/events", get(agent_events))
        .route(
            "/api/v1/admin/agents/:id/commands",
            get(agent_commands).post(enqueue_command),
        )
        .layer(DefaultBodyLimit::max(16 * 1024 * 1024))
        .with_state(state)
}

async fn dashboard() -> Html<&'static str> {
    Html(DASHBOARD_HTML)
}

async fn health() -> Json<Value> {
    Json(json!({
        "status": "ok",
        "name": "OpenFing Hub",
        "version": VERSION,
    }))
}

#[derive(Deserialize)]
struct EnrollRequest {
    code: String,
    agent_id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    platform: Option<String>,
    #[serde(default)]
    interface: Option<String>,
    #[serde(default)]
    scan_interval_secs: Option<u64>,
    #[serde(default)]
    api_port: Option<u16>,
}

async fn enroll(
    State(state): State<HubState>,
    Json(req): Json<EnrollRequest>,
) -> Result<Json<Value>, HubError> {
    let token = crate::config::generate_token(32);
    let token_hash = hash_token(&token);
    let info = EnrollInfo {
        code: req.code,
        agent_id: req.agent_id,
        name: req.name,
        hostname: req.hostname,
        version: req.version,
        platform: req.platform,
        interface: req.interface,
        scan_interval_secs: req.scan_interval_secs,
        api_port: req.api_port,
    };
    let agent = state.db.enroll_agent(&info, &token_hash)?;
    Ok(Json(json!({
        "ok": true,
        "agent_id": agent.id,
        "token": token,
        "site": agent.site,
        "hub_version": VERSION,
    })))
}

#[derive(Deserialize)]
struct SyncRequest {
    #[serde(default)]
    agent_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default)]
    version: Option<String>,
    #[serde(default)]
    platform: Option<String>,
    #[serde(default)]
    interface: Option<String>,
    #[serde(default)]
    scan_interval_secs: Option<u64>,
    #[serde(default)]
    api_port: Option<u16>,
    #[serde(default)]
    extended_ports: Option<bool>,
    #[serde(default)]
    auto_block_unknown: Option<bool>,
    #[serde(default)]
    devices: Vec<Value>,
    #[serde(default)]
    events: Vec<Value>,
}

async fn sync(
    State(state): State<HubState>,
    headers: HeaderMap,
    Json(req): Json<SyncRequest>,
) -> Result<Json<Value>, HubError> {
    let agent_id = require_agent(&state, &headers)?;
    if let Some(body_agent) = req.agent_id.as_deref() {
        if body_agent != agent_id {
            return Err(HubError::Forbidden(
                "agent_id does not match the authenticated agent".into(),
            ));
        }
    }
    if req.devices.len() > 10_000 || req.events.len() > 5_000 {
        return Err(HubError::BadRequest("sync payload too large".into()));
    }
    let info = SyncInfo {
        name: req.name,
        hostname: req.hostname,
        version: req.version,
        platform: req.platform,
        interface: req.interface,
        scan_interval_secs: req.scan_interval_secs,
        api_port: req.api_port,
        extended_ports: req.extended_ports,
        auto_block_unknown: req.auto_block_unknown,
    };
    let outcome = state
        .db
        .sync_agent(&agent_id, &info, &req.devices, &req.events)?;
    if state.alerts.enabled() {
        if let Ok(Some(agent)) = state.db.agent_summary(&agent_id) {
            if outcome.became_online {
                let alerts = state.alerts.clone();
                let agent_clone = agent.clone();
                tokio::spawn(async move { alerts.agent_online(&agent_clone).await });
            }
            for event in &outcome.new_events {
                let alerts = state.alerts.clone();
                let agent_clone = agent.clone();
                let event_clone = event.clone();
                tokio::spawn(async move { alerts.sync_event(&agent_clone, &event_clone).await });
            }
        }
    }
    Ok(Json(json!({
        "ok": true,
        "commands": outcome.commands,
        "server_time": now_epoch(),
    })))
}

#[derive(Deserialize)]
struct AckRequest {
    success: bool,
    #[serde(default)]
    result: Option<String>,
}

async fn ack_command(
    State(state): State<HubState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
    Json(req): Json<AckRequest>,
) -> Result<Json<Value>, HubError> {
    let agent_id = require_agent(&state, &headers)?;
    state
        .db
        .ack_command(&agent_id, id, req.success, req.result.as_deref())?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct CreateCodeRequest {
    #[serde(default)]
    site: Option<String>,
    #[serde(default)]
    expires_secs: Option<u64>,
}

async fn create_pairing_code(
    State(state): State<HubState>,
    headers: HeaderMap,
    Json(req): Json<CreateCodeRequest>,
) -> Result<Json<PairingCodeInfo>, HubError> {
    require_admin(&state, &headers)?;
    let site = req
        .site
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("default")
        .to_string();
    if site.len() > 128 {
        return Err(HubError::BadRequest("site name too long".into()));
    }
    let ttl = req
        .expires_secs
        .unwrap_or(state.pairing_ttl_secs)
        .clamp(60, 86_400);
    for _ in 0..5 {
        let code = generate_pairing_code();
        match state.db.create_pairing_code(&code, &site, ttl) {
            Ok(info) => return Ok(Json(info)),
            Err(HubError::Conflict(_)) => continue,
            Err(e) => return Err(e),
        }
    }
    Err(HubError::Internal(
        "failed to generate a unique pairing code".into(),
    ))
}

#[derive(Deserialize)]
struct ListQuery {
    #[serde(default)]
    limit: Option<usize>,
}

async fn list_pairing_codes(
    State(state): State<HubState>,
    headers: HeaderMap,
    Query(query): Query<ListQuery>,
) -> Result<Json<Value>, HubError> {
    require_admin(&state, &headers)?;
    let codes = state.db.list_pairing_codes(query.limit.unwrap_or(20))?;
    Ok(Json(json!({ "codes": codes, "count": codes.len() })))
}

async fn list_agents(
    State(state): State<HubState>,
    headers: HeaderMap,
) -> Result<Json<Value>, HubError> {
    require_admin(&state, &headers)?;
    let agents = state.db.list_agents()?;
    Ok(Json(json!({ "agents": agents, "count": agents.len() })))
}

async fn agent_devices(
    State(state): State<HubState>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
) -> Result<Json<Value>, HubError> {
    require_admin(&state, &headers)?;
    let devices = state.db.agent_devices(&agent_id)?;
    Ok(Json(json!({ "devices": devices, "count": devices.len() })))
}

async fn agent_events(
    State(state): State<HubState>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Value>, HubError> {
    require_admin(&state, &headers)?;
    let events = state
        .db
        .agent_events(&agent_id, query.limit.unwrap_or(100))?;
    Ok(Json(json!({ "events": events, "count": events.len() })))
}

async fn agent_commands(
    State(state): State<HubState>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
    Query(query): Query<ListQuery>,
) -> Result<Json<Value>, HubError> {
    require_admin(&state, &headers)?;
    let commands = state
        .db
        .agent_commands(&agent_id, query.limit.unwrap_or(50))?;
    Ok(Json(
        json!({ "commands": commands, "count": commands.len() }),
    ))
}

#[derive(Deserialize)]
struct CommandRequest {
    action: String,
    #[serde(default)]
    payload: Value,
}

async fn enqueue_command(
    State(state): State<HubState>,
    headers: HeaderMap,
    Path(agent_id): Path<String>,
    Json(req): Json<CommandRequest>,
) -> Result<Json<Value>, HubError> {
    require_admin(&state, &headers)?;
    let payload = if req.payload.is_null() {
        json!({})
    } else {
        req.payload
    };
    if !payload.is_object() {
        return Err(HubError::BadRequest("payload must be a JSON object".into()));
    }
    let command = state.db.enqueue_command(&agent_id, &req.action, &payload)?;
    Ok(Json(json!({ "command": command })))
}

#[allow(dead_code)]
async fn not_found() -> impl IntoResponse {
    (StatusCode::NOT_FOUND, Json(json!({ "error": "not found" })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_hash_is_stable() {
        let h = hash_token("secret");
        assert_eq!(h.len(), 64);
        assert_eq!(h, hash_token("secret"));
        assert_ne!(h, hash_token("other"));
    }

    #[test]
    fn pairing_codes_are_unique_shape() {
        let code = generate_pairing_code();
        assert_eq!(code.len(), 8);
        assert!(code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()));
    }
}

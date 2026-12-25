//! OpenFing Hub enrollment, periodic sync and remote command execution.

use crate::config::{EffectiveConfig, VERSION};
use anyhow::{anyhow, bail, Context, Result};
use openfing_core::network::blocker::parse_mac;
use openfing_core::state::{self, ScannerState};
use reqwest::Client;
use serde_json::{json, Value};
use std::net::IpAddr;
use std::path::Path;
use std::time::Duration;
use tracing::{debug, info, warn};

pub fn spawn(state: ScannerState, cfg: EffectiveConfig) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move { run(state, cfg).await })
}

async fn run(state: ScannerState, cfg: EffectiveConfig) {
    let Some(base) = cfg
        .hub_url
        .clone()
        .map(|u| u.trim().trim_end_matches('/').to_string())
        .filter(|u| !u.is_empty())
    else {
        return;
    };
    let client = match Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(format!("openfing-agent/{VERSION}"))
        .build()
    {
        Ok(client) => client,
        Err(e) => {
            warn!("Hub client initialization failed: {e}");
            return;
        }
    };
    let mut token = load_token(&cfg.hub_token_path);
    let mut warned_missing_code = false;

    info!("Hub sync target: {base} (every {}s)", cfg.hub_sync_secs);
    if token.is_some() {
        info!("Hub credentials loaded");
    }

    loop {
        if token.is_none() {
            if let Some(code) = cfg.pairing_code.clone().filter(|c| !c.trim().is_empty()) {
                match enroll(&client, &base, &cfg, &code).await {
                    Ok(new_token) => {
                        if let Err(e) = save_token(&cfg.hub_token_path, &new_token) {
                            warn!("Failed to persist hub token: {e}");
                        }
                        token = Some(new_token);
                        info!("Enrolled with OpenFing Hub at {base}");
                    }
                    Err(e) => warn!("Hub enrollment failed: {e}"),
                }
            } else if !warned_missing_code {
                warned_missing_code = true;
                warn!(
                    "Hub URL configured but no hub-token exists; provide --pairing-code (or OPENFING_AGENT_PAIRING_CODE) once to enroll"
                );
            }
        }

        if let Some(current_token) = token.clone() {
            if let Err(e) = sync_once(&client, &base, &current_token, &state, &cfg).await {
                warn!("Hub sync failed: {e}");
            }
        }

        tokio::time::sleep(Duration::from_secs(cfg.hub_sync_secs)).await;
    }
}

fn hostname() -> String {
    std::env::var("HOSTNAME")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        })
        .unwrap_or_else(|| "openfing-agent".to_string())
}

fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

fn load_token(path: &Path) -> Option<String> {
    std::fs::read_to_string(path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn save_token(path: &Path, token: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, format!("{token}\n"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

async fn response_error(resp: reqwest::Response) -> anyhow::Error {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    if body.trim().is_empty() {
        anyhow!("HTTP {status}")
    } else {
        anyhow!("HTTP {status}: {}", body.trim())
    }
}

async fn enroll(client: &Client, base: &str, cfg: &EffectiveConfig, code: &str) -> Result<String> {
    let settings = openfing_core::settings::load_settings(&cfg.config_dir);
    let host = hostname();
    let body = json!({
        "code": code,
        "agent_id": cfg.agent_id,
        "name": host,
        "hostname": host,
        "version": VERSION,
        "platform": platform(),
        "interface": cfg.interface,
        "scan_interval_secs": settings.auto_scan_interval_secs,
        "api_port": settings.api_port,
    });
    let resp = client
        .post(format!("{base}/api/v1/agents/enroll"))
        .json(&body)
        .send()
        .await
        .context("failed to reach hub")?;
    if !resp.status().is_success() {
        return Err(response_error(resp).await);
    }
    let value: Value = resp.json().await.context("invalid enrollment response")?;
    value
        .get("token")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| anyhow!("enrollment response missing token"))
}

async fn sync_once(
    client: &Client,
    base: &str,
    token: &str,
    state: &ScannerState,
    cfg: &EffectiveConfig,
) -> Result<()> {
    let settings = state::load_app_settings(state);
    let devices = state
        .last_results
        .lock()
        .map(|guard| guard.clone())
        .map_err(|_| anyhow!("scanner state lock poisoned"))?;
    let events = {
        let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
        db_guard
            .as_ref()
            .and_then(|db| db.get_events(200, 0).ok())
            .unwrap_or_default()
    };
    let progress = state
        .scan_progress
        .lock()
        .map(|guard| guard.clone())
        .unwrap_or(None);
    let host = hostname();
    let body = json!({
        "agent_id": cfg.agent_id,
        "name": host,
        "hostname": host,
        "version": VERSION,
        "platform": platform(),
        "interface": cfg.interface,
        "scan_interval_secs": settings.auto_scan_interval_secs,
        "api_port": settings.api_port,
        "extended_ports": settings.use_extended_ports,
        "auto_block_unknown": settings.auto_block_unknown,
        "devices": devices,
        "events": events,
        "progress": progress,
    });
    let resp = client
        .post(format!("{base}/api/v1/agents/sync"))
        .bearer_auth(token)
        .json(&body)
        .send()
        .await
        .context("failed to reach hub")?;
    if !resp.status().is_success() {
        return Err(response_error(resp).await);
    }
    let value: Value = resp.json().await.context("invalid sync response")?;
    let Some(commands) = value.get("commands").and_then(Value::as_array) else {
        return Ok(());
    };
    for command in commands {
        let id = command.get("id").and_then(Value::as_i64).unwrap_or(0);
        if id == 0 {
            continue;
        }
        let action = command.get("action").and_then(Value::as_str).unwrap_or("");
        let payload = command.get("payload").cloned().unwrap_or_else(|| json!({}));
        debug!("Hub command {id}: {action} {payload}");
        let result = execute_command(state, cfg, action, &payload).await;
        let (success, message) = match result {
            Ok(message) => (true, message),
            Err(e) => (false, format!("{e:#}")),
        };
        if success {
            info!("Hub command {id} ({action}) succeeded: {message}");
        } else {
            warn!("Hub command {id} ({action}) failed: {message}");
        }
        if let Err(e) = ack(client, base, token, id, success, &message).await {
            warn!("Failed to acknowledge hub command {id}: {e}");
        }
    }
    Ok(())
}

async fn execute_command(
    state: &ScannerState,
    cfg: &EffectiveConfig,
    action: &str,
    payload: &Value,
) -> Result<String> {
    match action {
        "scan" => {
            // If the monitor is already running a cycle, wait for it before
            // issuing the requested manual scan instead of failing immediately.
            let mut waited = 0u64;
            loop {
                let busy = state
                    .scan_progress
                    .lock()
                    .map(|guard| guard.is_some())
                    .unwrap_or(false);
                if !busy {
                    break;
                }
                if waited >= 45 {
                    bail!("A scan is already in progress");
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                waited += 1;
            }
            let iface = crate::config::resolve_interface(cfg.interface.as_deref())?;
            let devices = state::scan_network_inner(iface, state)
                .await
                .map_err(anyhow::Error::msg)?;
            state::clear_progress(state);
            Ok(format!("Scan complete: {} device(s)", devices.len()))
        }
        "block" => {
            let ip_str = payload
                .get("ip")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow!("block command requires payload.ip"))?;
            let ip: IpAddr = ip_str
                .parse()
                .with_context(|| format!("Invalid IP address: {ip_str}"))?;
            let mac_str = payload
                .get("mac")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .or_else(|| {
                    let devices = state.last_results.lock().ok()?;
                    devices
                        .iter()
                        .find(|d| d.ip == ip)
                        .and_then(|d| d.mac.as_ref().map(|m| m.to_string()))
                })
                .ok_or_else(|| {
                    anyhow!(
                        "block requires a MAC address (provide payload.mac or scan the host first)"
                    )
                })?;
            let mac =
                parse_mac(&mac_str).ok_or_else(|| anyhow!("Invalid MAC address: {mac_str}"))?;
            {
                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                let db = db_guard
                    .as_ref()
                    .ok_or_else(|| anyhow!("database not initialized"))?;
                db.block_device(ip_str, Some(&mac_str), "remote")
                    .map_err(|e| anyhow!("failed to save blocked device: {e}"))?;
            }
            if !state::ensure_blocker(state) {
                bail!("ARP blocker unavailable; agent needs CAP_NET_RAW and CAP_NET_ADMIN");
            }
            let blocker_guard = state.blocker.lock().unwrap_or_else(|e| e.into_inner());
            let blocker = blocker_guard
                .as_ref()
                .ok_or_else(|| anyhow!("ARP blocker not initialized"))?;
            blocker.block(ip, mac);
            Ok(format!("Blocked {ip} ({mac})"))
        }
        "update_settings" => {
            let updates = payload
                .as_object()
                .ok_or_else(|| anyhow!("update_settings payload must be an object"))?;
            if updates.is_empty() {
                bail!("update_settings payload is empty");
            }
            let mut settings = state::load_app_settings(state);
            let mut applied = Vec::new();
            for (key, value) in updates {
                match key.as_str() {
                    "scan_interval_secs" => {
                        let v = value
                            .as_u64()
                            .ok_or_else(|| anyhow!("scan_interval_secs must be a number"))?;
                        if !(10..=86_400).contains(&v) {
                            bail!("scan_interval_secs must be between 10 and 86400");
                        }
                        settings.auto_scan_interval_secs = v;
                    }
                    "scan_timeout_ms" => {
                        let v = value
                            .as_u64()
                            .ok_or_else(|| anyhow!("scan_timeout_ms must be a number"))?;
                        if !(100..=60_000).contains(&v) {
                            bail!("scan_timeout_ms must be between 100 and 60000");
                        }
                        settings.scan_timeout_ms = v;
                    }
                    "port_scan_concurrency" => {
                        let v = value
                            .as_u64()
                            .ok_or_else(|| anyhow!("port_scan_concurrency must be a number"))?;
                        if !(1..=2000).contains(&v) {
                            bail!("port_scan_concurrency must be between 1 and 2000");
                        }
                        settings.port_scan_concurrency = v as usize;
                    }
                    "use_extended_ports" => {
                        settings.use_extended_ports = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("use_extended_ports must be boolean"))?;
                    }
                    "auto_block_unknown" => {
                        settings.auto_block_unknown = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("auto_block_unknown must be boolean"))?;
                    }
                    "notify_new_devices" => {
                        settings.notify_new_devices = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("notify_new_devices must be boolean"))?;
                    }
                    "notify_device_offline" => {
                        settings.notify_device_offline = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("notify_device_offline must be boolean"))?;
                    }
                    "notify_device_online" => {
                        settings.notify_device_online = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("notify_device_online must be boolean"))?;
                    }
                    "notify_internet_down" => {
                        settings.notify_internet_down = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("notify_internet_down must be boolean"))?;
                    }
                    "auto_speed_test_enabled" => {
                        settings.auto_speed_test_enabled = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("auto_speed_test_enabled must be boolean"))?;
                    }
                    "auto_speed_test_interval_hours" => {
                        let v = value.as_u64().ok_or_else(|| {
                            anyhow!("auto_speed_test_interval_hours must be a number")
                        })?;
                        if !(1..=168).contains(&v) {
                            bail!("auto_speed_test_interval_hours must be between 1 and 168");
                        }
                        settings.auto_speed_test_interval_hours = v;
                    }
                    "webhook_enabled" => {
                        settings.webhook_enabled = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("webhook_enabled must be boolean"))?;
                    }
                    "webhook_url" => {
                        settings.webhook_url = value
                            .as_str()
                            .ok_or_else(|| anyhow!("webhook_url must be a string"))?
                            .trim()
                            .to_string();
                    }
                    "email_enabled" => {
                        settings.email_enabled = value
                            .as_bool()
                            .ok_or_else(|| anyhow!("email_enabled must be boolean"))?;
                    }
                    "daily_time_limit_mins" => {
                        let v = value
                            .as_u64()
                            .ok_or_else(|| anyhow!("daily_time_limit_mins must be a number"))?;
                        if v > 1440 {
                            bail!("daily_time_limit_mins must be at most 1440");
                        }
                        settings.daily_time_limit_mins = v as u32;
                    }
                    "log_level" => {
                        let v = value
                            .as_str()
                            .ok_or_else(|| anyhow!("log_level must be a string"))?;
                        if !matches!(
                            v.to_lowercase().as_str(),
                            "trace" | "debug" | "info" | "warn" | "error"
                        ) {
                            bail!("log_level must be trace, debug, info, warn or error");
                        }
                        settings.log_level = v.to_lowercase();
                    }
                    other => bail!("unsupported setting key: {other}"),
                }
                applied.push(key.clone());
            }
            let settings = settings.sanitized();
            openfing_core::settings::save_settings(&cfg.config_dir, &settings)
                .map_err(|e| anyhow!("failed to save settings: {e}"))?;
            Ok(format!("Updated settings: {}", applied.join(", ")))
        }
        "unblock" => {
            let ip_str = payload
                .get("ip")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .ok_or_else(|| anyhow!("unblock command requires payload.ip"))?;
            let ip: IpAddr = ip_str
                .parse()
                .with_context(|| format!("Invalid IP address: {ip_str}"))?;
            {
                let db_guard = state.db.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(db) = db_guard.as_ref() {
                    db.unblock_device(ip_str)
                        .map_err(|e| anyhow!("failed to unblock device: {e}"))?;
                }
            }
            if let Ok(blocker_guard) = state.blocker.lock() {
                if let Some(blocker) = blocker_guard.as_ref() {
                    blocker.unblock(&ip);
                }
            }
            Ok(format!("Unblocked {ip}"))
        }
        other => bail!("unsupported command action: {other}"),
    }
}

async fn ack(
    client: &Client,
    base: &str,
    token: &str,
    id: i64,
    success: bool,
    result: &str,
) -> Result<()> {
    let resp = client
        .post(format!("{base}/api/v1/agents/commands/{id}/ack"))
        .bearer_auth(token)
        .json(&json!({ "success": success, "result": result }))
        .send()
        .await
        .context("failed to reach hub")?;
    if !resp.status().is_success() {
        return Err(response_error(resp).await);
    }
    Ok(())
}

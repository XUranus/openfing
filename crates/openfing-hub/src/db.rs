//! SQLite storage for the OpenFing Hub.

use crate::error::HubError;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Debug, Clone, Serialize)]
pub struct AgentSummary {
    pub id: String,
    pub name: String,
    pub site: Option<String>,
    pub hostname: Option<String>,
    pub version: Option<String>,
    pub platform: Option<String>,
    pub interface: Option<String>,
    pub scan_interval_secs: Option<u64>,
    pub api_port: Option<u16>,
    pub extended_ports: bool,
    pub auto_block_unknown: bool,
    pub status: String,
    pub first_seen: u64,
    pub last_seen: u64,
    pub last_sync: Option<u64>,
    pub device_count: i64,
    pub online_count: i64,
    pub pending_commands: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct PairingCodeInfo {
    pub code: String,
    pub site: String,
    pub created_at: u64,
    pub expires_at: u64,
    pub used_at: Option<u64>,
    pub used_by: Option<String>,
    pub expired: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct QueuedCommand {
    pub id: i64,
    pub action: String,
    pub payload: Value,
    pub status: String,
    pub created_at: u64,
    pub delivered_at: Option<u64>,
    pub completed_at: Option<u64>,
    pub result: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EnrollInfo {
    pub code: String,
    pub agent_id: String,
    pub name: Option<String>,
    pub hostname: Option<String>,
    pub version: Option<String>,
    pub platform: Option<String>,
    pub interface: Option<String>,
    pub scan_interval_secs: Option<u64>,
    pub api_port: Option<u16>,
}

#[derive(Debug, Default)]
pub struct SyncInfo {
    pub name: Option<String>,
    pub hostname: Option<String>,
    pub version: Option<String>,
    pub platform: Option<String>,
    pub interface: Option<String>,
    pub scan_interval_secs: Option<u64>,
    pub api_port: Option<u16>,
    pub extended_ports: Option<bool>,
    pub auto_block_unknown: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SyncEvent {
    pub timestamp: u64,
    pub event_type: String,
    pub ip: Option<String>,
    pub detail: Option<String>,
}

pub struct SyncOutcome {
    pub commands: Vec<QueuedCommand>,
    pub new_events: Vec<SyncEvent>,
    pub became_online: bool,
}

pub struct HubDb {
    conn: Mutex<Connection>,
}

impl HubDb {
    pub fn open(path: &Path) -> Result<Self, HubError> {
        let conn = Connection::open(path).map_err(HubError::internal)?;
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA journal_mode = WAL;",
        )
        .map_err(HubError::internal)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), HubError> {
        let conn = self.lock();
        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS agents (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                site TEXT,
                hostname TEXT,
                version TEXT,
                platform TEXT,
                token_hash TEXT NOT NULL UNIQUE,
                interface TEXT,
                scan_interval_secs INTEGER,
                api_port INTEGER,
                extended_ports INTEGER NOT NULL DEFAULT 0,
                auto_block_unknown INTEGER NOT NULL DEFAULT 0,
                status TEXT NOT NULL DEFAULT 'online',
                first_seen INTEGER NOT NULL,
                last_seen INTEGER NOT NULL,
                last_sync INTEGER,
                device_count INTEGER NOT NULL DEFAULT 0,
                online_count INTEGER NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS pairing_codes (
                code TEXT PRIMARY KEY,
                site TEXT NOT NULL,
                created_at INTEGER NOT NULL,
                expires_at INTEGER NOT NULL,
                used_at INTEGER,
                used_by TEXT
            );
            CREATE TABLE IF NOT EXISTS devices (
                agent_id TEXT NOT NULL,
                ip TEXT NOT NULL,
                json TEXT NOT NULL,
                updated_at INTEGER NOT NULL,
                PRIMARY KEY (agent_id, ip),
                FOREIGN KEY (agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                agent_id TEXT NOT NULL,
                local_id INTEGER,
                timestamp INTEGER NOT NULL,
                event_type TEXT NOT NULL,
                ip TEXT,
                detail TEXT,
                UNIQUE (agent_id, local_id),
                FOREIGN KEY (agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );
            CREATE TABLE IF NOT EXISTS commands (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                agent_id TEXT NOT NULL,
                action TEXT NOT NULL,
                payload TEXT NOT NULL DEFAULT '{}',
                status TEXT NOT NULL DEFAULT 'pending',
                created_at INTEGER NOT NULL,
                delivered_at INTEGER,
                completed_at INTEGER,
                result TEXT,
                requested_by TEXT,
                FOREIGN KEY (agent_id) REFERENCES agents(id) ON DELETE CASCADE
            );
            CREATE INDEX IF NOT EXISTS idx_events_agent_ts ON events(agent_id, timestamp DESC);
            CREATE INDEX IF NOT EXISTS idx_commands_agent_status ON commands(agent_id, status);
            ",
        )
        .map_err(HubError::internal)?;
        // Migrations for hubs created before these columns existed.
        let _ = conn.execute(
            "ALTER TABLE agents ADD COLUMN extended_ports INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = conn.execute(
            "ALTER TABLE agents ADD COLUMN auto_block_unknown INTEGER NOT NULL DEFAULT 0",
            [],
        );
        Ok(())
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn create_pairing_code(
        &self,
        code: &str,
        site: &str,
        ttl_secs: u64,
    ) -> Result<PairingCodeInfo, HubError> {
        let now = now_epoch();
        let expires_at = now.saturating_add(ttl_secs.max(60));
        let conn = self.lock();
        conn.execute(
            "INSERT INTO pairing_codes (code, site, created_at, expires_at) VALUES (?1, ?2, ?3, ?4)",
            params![code, site, now, expires_at],
        )
        .map_err(|e| match e {
            rusqlite::Error::SqliteFailure(err, _)
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                HubError::Conflict("pairing code collision; retry".into())
            }
            other => HubError::internal(other),
        })?;
        Ok(PairingCodeInfo {
            code: code.to_string(),
            site: site.to_string(),
            created_at: now,
            expires_at,
            used_at: None,
            used_by: None,
            expired: false,
        })
    }

    pub fn list_pairing_codes(&self, limit: usize) -> Result<Vec<PairingCodeInfo>, HubError> {
        let conn = self.lock();
        let now = now_epoch();
        let mut stmt = conn
            .prepare(
                "SELECT code, site, created_at, expires_at, used_at, used_by
                 FROM pairing_codes ORDER BY created_at DESC, code DESC LIMIT ?1",
            )
            .map_err(HubError::internal)?;
        let rows = stmt
            .query_map(params![limit.clamp(1, 200) as i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, u64>(2)?,
                    row.get::<_, u64>(3)?,
                    row.get::<_, Option<u64>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                ))
            })
            .map_err(HubError::internal)?;
        let mut out = Vec::new();
        for row in rows {
            let (code, site, created_at, expires_at, used_at, used_by) =
                row.map_err(HubError::internal)?;
            out.push(PairingCodeInfo {
                code,
                site,
                created_at,
                expires_at,
                used_at,
                used_by,
                expired: used_at.is_none() && now > expires_at,
            });
        }
        Ok(out)
    }

    pub fn enroll_agent(
        &self,
        info: &EnrollInfo,
        token_hash: &str,
    ) -> Result<AgentSummary, HubError> {
        let code = info.code.trim().to_uppercase();
        let agent_id = info.agent_id.trim();
        if agent_id.is_empty() || agent_id.len() > 128 {
            return Err(HubError::BadRequest(
                "agent_id must be 1..=128 characters".into(),
            ));
        }
        let now = now_epoch();
        let mut conn = self.lock();
        let tx = conn.transaction().map_err(HubError::internal)?;
        let entry: Option<(String, u64, Option<u64>)> = tx
            .query_row(
                "SELECT site, expires_at, used_at FROM pairing_codes WHERE code = ?1",
                params![code],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()
            .map_err(HubError::internal)?;
        let Some((site, expires_at, used_at)) = entry else {
            return Err(HubError::BadRequest("invalid pairing code".into()));
        };
        if used_at.is_some() {
            return Err(HubError::Conflict("pairing code already used".into()));
        }
        if now > expires_at {
            return Err(HubError::BadRequest("pairing code expired".into()));
        }
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM agents WHERE id = ?1",
                params![agent_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(HubError::internal)?;
        if existing.is_some() {
            return Err(HubError::Conflict(format!(
                "agent '{agent_id}' is already enrolled"
            )));
        }

        let name = info
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(agent_id)
            .to_string();
        tx.execute(
            "INSERT INTO agents
                (id, name, site, hostname, version, platform, token_hash, interface,
                 scan_interval_secs, api_port, status, first_seen, last_seen)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'online', ?11, ?11)",
            params![
                agent_id,
                name,
                site,
                info.hostname,
                info.version,
                info.platform,
                token_hash,
                info.interface,
                info.scan_interval_secs.map(|v| v as i64),
                info.api_port.map(|v| v as i64),
                now,
            ],
        )
        .map_err(HubError::internal)?;
        tx.execute(
            "UPDATE pairing_codes SET used_at = ?1, used_by = ?2 WHERE code = ?3",
            params![now, agent_id, code],
        )
        .map_err(HubError::internal)?;
        tx.commit().map_err(HubError::internal)?;
        Ok(AgentSummary {
            id: agent_id.to_string(),
            name,
            site: Some(site),
            hostname: info.hostname.clone(),
            version: info.version.clone(),
            platform: info.platform.clone(),
            interface: info.interface.clone(),
            scan_interval_secs: info.scan_interval_secs,
            api_port: info.api_port,
            extended_ports: false,
            auto_block_unknown: false,
            status: "online".to_string(),
            first_seen: now,
            last_seen: now,
            last_sync: None,
            device_count: 0,
            online_count: 0,
            pending_commands: 0,
        })
    }

    pub fn agent_id_for_token_hash(&self, token_hash: &str) -> Result<Option<String>, HubError> {
        let conn = self.lock();
        conn.query_row(
            "SELECT id FROM agents WHERE token_hash = ?1",
            params![token_hash],
            |row| row.get(0),
        )
        .optional()
        .map_err(HubError::internal)
    }

    pub fn sync_agent(
        &self,
        agent_id: &str,
        info: &SyncInfo,
        devices: &[Value],
        events: &[Value],
    ) -> Result<SyncOutcome, HubError> {
        let now = now_epoch();
        let mut online_count = 0i64;
        for device in devices {
            if device.get("status").and_then(Value::as_str) == Some("online") {
                online_count += 1;
            }
        }
        let mut conn = self.lock();
        let tx = conn.transaction().map_err(HubError::internal)?;
        let previous: Option<(String, Option<u64>)> = tx
            .query_row(
                "SELECT status, last_sync FROM agents WHERE id = ?1",
                params![agent_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(HubError::internal)?;
        let Some((previous_status, previous_sync)) = previous else {
            return Err(HubError::NotFound("agent not found".into()));
        };
        // First sync after enrollment also counts as coming online.
        let became_online = previous_status != "online" || previous_sync.is_none();
        tx.execute(
            "UPDATE agents SET
                name = COALESCE(?2, name),
                hostname = COALESCE(?3, hostname),
                version = COALESCE(?4, version),
                platform = COALESCE(?5, platform),
                interface = COALESCE(?6, interface),
                scan_interval_secs = COALESCE(?7, scan_interval_secs),
                api_port = COALESCE(?8, api_port),
                extended_ports = COALESCE(?9, extended_ports),
                auto_block_unknown = COALESCE(?10, auto_block_unknown),
                status = 'online',
                last_seen = ?11,
                last_sync = ?11,
                device_count = ?12,
                online_count = ?13
             WHERE id = ?1",
            params![
                agent_id,
                info.name,
                info.hostname,
                info.version,
                info.platform,
                info.interface,
                info.scan_interval_secs.map(|v| v as i64),
                info.api_port.map(|v| v as i64),
                info.extended_ports.map(|v| v as i64),
                info.auto_block_unknown.map(|v| v as i64),
                now,
                devices.len() as i64,
                online_count,
            ],
        )
        .map_err(HubError::internal)?;

        tx.execute("DELETE FROM devices WHERE agent_id = ?1", params![agent_id])
            .map_err(HubError::internal)?;
        for device in devices {
            let Some(ip) = device.get("ip").and_then(Value::as_str) else {
                continue;
            };
            tx.execute(
                "INSERT INTO devices (agent_id, ip, json, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![agent_id, ip, device.to_string(), now],
            )
            .map_err(HubError::internal)?;
        }
        let mut new_events = Vec::new();
        for event in events {
            let local_id = event.get("id").and_then(Value::as_i64);
            let timestamp = event
                .get("timestamp")
                .and_then(Value::as_u64)
                .unwrap_or(now);
            let event_type = event
                .get("event_type")
                .and_then(Value::as_str)
                .unwrap_or("event");
            let ip = event.get("ip").and_then(Value::as_str).or_else(|| {
                // Backwards-compatible nested shape if an older agent sends `ip` nested.
                event.pointer("/event/ip").and_then(Value::as_str)
            });
            let detail = event.get("detail").and_then(Value::as_str);
            let inserted = tx
                .execute(
                    "INSERT OR IGNORE INTO events (agent_id, local_id, timestamp, event_type, ip, detail)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![agent_id, local_id, timestamp, event_type, ip, detail],
                )
                .map_err(HubError::internal)?;
            if inserted > 0 {
                new_events.push(SyncEvent {
                    timestamp,
                    event_type: event_type.to_string(),
                    ip: ip.map(str::to_string),
                    detail: detail.map(str::to_string),
                });
            }
        }

        let mut stmt = tx
            .prepare(
                "SELECT id, action, payload, created_at FROM commands
                 WHERE agent_id = ?1 AND status = 'pending' ORDER BY id LIMIT 20",
            )
            .map_err(HubError::internal)?;
        let rows = stmt
            .query_map(params![agent_id], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, u64>(3)?,
                ))
            })
            .map_err(HubError::internal)?;
        let mut raw_commands = Vec::new();
        for row in rows {
            raw_commands.push(row.map_err(HubError::internal)?);
        }
        drop(stmt);
        let mut commands = Vec::new();
        for (id, action, payload, created_at) in raw_commands {
            tx.execute(
                "UPDATE commands SET status = 'delivered', delivered_at = ?1 WHERE id = ?2",
                params![now, id],
            )
            .map_err(HubError::internal)?;
            commands.push(QueuedCommand {
                id,
                action,
                payload: serde_json::from_str(&payload)
                    .unwrap_or(Value::Object(Default::default())),
                status: "delivered".to_string(),
                created_at,
                delivered_at: Some(now),
                completed_at: None,
                result: None,
            });
        }
        tx.commit().map_err(HubError::internal)?;
        Ok(SyncOutcome {
            commands,
            new_events,
            became_online,
        })
    }

    pub fn ack_command(
        &self,
        agent_id: &str,
        command_id: i64,
        success: bool,
        result: Option<&str>,
    ) -> Result<(), HubError> {
        let now = now_epoch();
        let status = if success { "done" } else { "failed" };
        let conn = self.lock();
        let changed = conn
            .execute(
                "UPDATE commands SET status = ?1, completed_at = ?2, result = ?3
                 WHERE id = ?4 AND agent_id = ?5 AND status IN ('pending', 'delivered')",
                params![status, now, result, command_id, agent_id],
            )
            .map_err(HubError::internal)?;
        if changed == 0 {
            return Err(HubError::NotFound(
                "command not found or already completed".into(),
            ));
        }
        Ok(())
    }

    pub fn list_agents(&self) -> Result<Vec<AgentSummary>, HubError> {
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT a.id, a.name, a.site, a.hostname, a.version, a.platform, a.interface,
                        a.scan_interval_secs, a.api_port, a.extended_ports, a.auto_block_unknown,
                        a.status, a.first_seen, a.last_seen,
                        a.last_sync, a.device_count, a.online_count,
                        (SELECT COUNT(*) FROM commands c
                         WHERE c.agent_id = a.id AND c.status IN ('pending', 'delivered')) AS pending
                 FROM agents a ORDER BY a.site, a.name, a.id",
            )
            .map_err(HubError::internal)?;
        let rows = stmt
            .query_map([], |row| {
                Ok(AgentSummary {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    site: row.get(2)?,
                    hostname: row.get(3)?,
                    version: row.get(4)?,
                    platform: row.get(5)?,
                    interface: row.get(6)?,
                    scan_interval_secs: row.get::<_, Option<i64>>(7)?.map(|v| v as u64),
                    api_port: row.get::<_, Option<i64>>(8)?.map(|v| v as u16),
                    extended_ports: row.get::<_, i64>(9)? != 0,
                    auto_block_unknown: row.get::<_, i64>(10)? != 0,
                    status: row.get(11)?,
                    first_seen: row.get(12)?,
                    last_seen: row.get(13)?,
                    last_sync: row.get(14)?,
                    device_count: row.get(15)?,
                    online_count: row.get(16)?,
                    pending_commands: row.get(17)?,
                })
            })
            .map_err(HubError::internal)?;
        let mut out = Vec::new();
        let now = now_epoch();
        for row in rows {
            let mut agent = row.map_err(HubError::internal)?;
            if agent.status == "online" && now.saturating_sub(agent.last_seen) > 120 {
                agent.status = "offline".to_string();
            }
            out.push(agent);
        }
        Ok(out)
    }

    pub fn agent_summary(&self, agent_id: &str) -> Result<Option<AgentSummary>, HubError> {
        Ok(self
            .list_agents()?
            .into_iter()
            .find(|agent| agent.id == agent_id))
    }

    /// Mark agents offline when their last sync is older than `offline_after_secs`.
    /// Returns only the agents that transitioned from online to offline.
    pub fn mark_stale_agents_offline(
        &self,
        offline_after_secs: u64,
    ) -> Result<Vec<AgentSummary>, HubError> {
        let now = now_epoch();
        let cutoff = now.saturating_sub(offline_after_secs.max(10));
        let conn = self.lock();
        let ids: Vec<String> = {
            let mut stmt = conn
                .prepare("SELECT id FROM agents WHERE status = 'online' AND last_seen < ?1")
                .map_err(HubError::internal)?;
            let rows = stmt
                .query_map(params![cutoff], |row| row.get::<_, String>(0))
                .map_err(HubError::internal)?;
            rows.filter_map(Result::ok).collect()
        };
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        for id in &ids {
            conn.execute(
                "UPDATE agents SET status = 'offline' WHERE id = ?1",
                params![id],
            )
            .map_err(HubError::internal)?;
        }
        drop(conn);
        let agents = self.list_agents()?;
        Ok(agents
            .into_iter()
            .filter(|agent| ids.contains(&agent.id))
            .map(|mut agent| {
                agent.status = "offline".to_string();
                agent
            })
            .collect())
    }

    pub fn agent_exists(&self, agent_id: &str) -> Result<bool, HubError> {
        let conn = self.lock();
        let exists: Option<String> = conn
            .query_row(
                "SELECT id FROM agents WHERE id = ?1",
                params![agent_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(HubError::internal)?;
        Ok(exists.is_some())
    }

    pub fn agent_devices(&self, agent_id: &str) -> Result<Vec<Value>, HubError> {
        if !self.agent_exists(agent_id)? {
            return Err(HubError::NotFound("agent not found".into()));
        }
        let conn = self.lock();
        let mut stmt = conn
            .prepare("SELECT json FROM devices WHERE agent_id = ?1 ORDER BY ip")
            .map_err(HubError::internal)?;
        let rows = stmt
            .query_map(params![agent_id], |row| row.get::<_, String>(0))
            .map_err(HubError::internal)?;
        let mut out = Vec::new();
        for row in rows {
            let text = row.map_err(HubError::internal)?;
            if let Ok(value) = serde_json::from_str::<Value>(&text) {
                out.push(value);
            }
        }
        Ok(out)
    }

    pub fn agent_events(&self, agent_id: &str, limit: usize) -> Result<Vec<Value>, HubError> {
        if !self.agent_exists(agent_id)? {
            return Err(HubError::NotFound("agent not found".into()));
        }
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT local_id, timestamp, event_type, ip, detail FROM events
                 WHERE agent_id = ?1 ORDER BY timestamp DESC, id DESC LIMIT ?2",
            )
            .map_err(HubError::internal)?;
        let rows = stmt
            .query_map(params![agent_id, limit.clamp(1, 1000) as i64], |row| {
                let local_id: Option<i64> = row.get(0)?;
                Ok(serde_json::json!({
                    "id": local_id,
                    "timestamp": row.get::<_, u64>(1)?,
                    "event_type": row.get::<_, String>(2)?,
                    "ip": row.get::<_, Option<String>>(3)?,
                    "detail": row.get::<_, Option<String>>(4)?,
                }))
            })
            .map_err(HubError::internal)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(HubError::internal)?);
        }
        Ok(out)
    }

    pub fn agent_commands(
        &self,
        agent_id: &str,
        limit: usize,
    ) -> Result<Vec<QueuedCommand>, HubError> {
        if !self.agent_exists(agent_id)? {
            return Err(HubError::NotFound("agent not found".into()));
        }
        let conn = self.lock();
        let mut stmt = conn
            .prepare(
                "SELECT id, action, payload, status, created_at, delivered_at, completed_at, result
                 FROM commands WHERE agent_id = ?1 ORDER BY id DESC LIMIT ?2",
            )
            .map_err(HubError::internal)?;
        let rows = stmt
            .query_map(params![agent_id, limit.clamp(1, 500) as i64], |row| {
                let payload: String = row.get(2)?;
                Ok(QueuedCommand {
                    id: row.get(0)?,
                    action: row.get(1)?,
                    payload: serde_json::from_str(&payload)
                        .unwrap_or(Value::Object(Default::default())),
                    status: row.get(3)?,
                    created_at: row.get(4)?,
                    delivered_at: row.get(5)?,
                    completed_at: row.get(6)?,
                    result: row.get(7)?,
                })
            })
            .map_err(HubError::internal)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(HubError::internal)?);
        }
        Ok(out)
    }

    pub fn enqueue_command(
        &self,
        agent_id: &str,
        action: &str,
        payload: &Value,
    ) -> Result<QueuedCommand, HubError> {
        let action = action.trim().to_lowercase();
        if !matches!(
            action.as_str(),
            "scan" | "block" | "unblock" | "update_settings"
        ) {
            return Err(HubError::BadRequest(
                "action must be one of: scan, block, unblock, update_settings".into(),
            ));
        }
        let missing_ip = payload
            .get("ip")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .is_empty();
        if matches!(action.as_str(), "block" | "unblock") && missing_ip {
            return Err(HubError::BadRequest(format!(
                "'{action}' requires payload.ip"
            )));
        }
        if action == "update_settings" && payload.as_object().map(|o| o.is_empty()).unwrap_or(true)
        {
            return Err(HubError::BadRequest(
                "update_settings requires a non-empty payload object".into(),
            ));
        }
        if !self.agent_exists(agent_id)? {
            return Err(HubError::NotFound("agent not found".into()));
        }
        let now = now_epoch();
        let payload_text = serde_json::to_string(payload).map_err(HubError::internal)?;
        let conn = self.lock();
        conn.execute(
            "INSERT INTO commands (agent_id, action, payload, status, created_at)
             VALUES (?1, ?2, ?3, 'pending', ?4)",
            params![agent_id, action, payload_text, now],
        )
        .map_err(HubError::internal)?;
        let id = conn.last_insert_rowid();
        Ok(QueuedCommand {
            id,
            action,
            payload: payload.clone(),
            status: "pending".to_string(),
            created_at: now,
            delivered_at: None,
            completed_at: None,
            result: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_db() -> (HubDb, String) {
        let path = std::env::temp_dir().join(format!(
            "openfing-hub-test-{}-{}.db",
            std::process::id(),
            now_epoch()
        ));
        let _ = std::fs::remove_file(&path);
        let db = HubDb::open(&path).unwrap();
        (db, path.to_string_lossy().to_string())
    }

    #[test]
    fn enroll_sync_and_commands_round_trip() {
        let (db, path) = test_db();
        let code = db.create_pairing_code("TESTCODE", "home", 900).unwrap();
        assert_eq!(code.site, "home");
        let agent = db
            .enroll_agent(
                &EnrollInfo {
                    code: "testcode".into(),
                    agent_id: "agent-1".into(),
                    name: Some("RPi".into()),
                    hostname: Some("raspberrypi".into()),
                    version: Some("0.1.0".into()),
                    platform: Some("linux-aarch64".into()),
                    interface: Some("eth0".into()),
                    scan_interval_secs: Some(60),
                    api_port: Some(9821),
                },
                "hash-1",
            )
            .unwrap();
        assert_eq!(agent.id, "agent-1");
        assert_eq!(
            db.agent_id_for_token_hash("hash-1").unwrap().as_deref(),
            Some("agent-1")
        );
        assert_eq!(db.agent_id_for_token_hash("other").unwrap(), None);
        // Reusing a pairing code must fail.
        assert!(db
            .enroll_agent(
                &EnrollInfo {
                    code: "TESTCODE".into(),
                    agent_id: "agent-2".into(),
                    ..EnrollInfo {
                        code: String::new(),
                        agent_id: String::new(),
                        name: None,
                        hostname: None,
                        version: None,
                        platform: None,
                        interface: None,
                        scan_interval_secs: None,
                        api_port: None,
                    }
                },
                "hash-2",
            )
            .is_err());

        let command = db
            .enqueue_command("agent-1", "scan", &serde_json::json!({}))
            .unwrap();
        assert_eq!(command.status, "pending");
        let devices = vec![serde_json::json!({
            "ip": "192.168.1.10",
            "status": "online",
            "vendor": "Apple",
        })];
        let events = vec![serde_json::json!({
            "id": 7,
            "timestamp": 1700000000,
            "event_type": "new_device",
            "ip": "192.168.1.10",
            "detail": "New device",
        })];
        let outcome = db
            .sync_agent("agent-1", &SyncInfo::default(), &devices, &events)
            .unwrap();
        assert_eq!(outcome.commands.len(), 1);
        assert_eq!(outcome.commands[0].action, "scan");
        assert_eq!(outcome.new_events.len(), 1);
        assert!(outcome.became_online);
        db.ack_command("agent-1", outcome.commands[0].id, true, Some("ok"))
            .unwrap();
        let again = db
            .sync_agent("agent-1", &SyncInfo::default(), &devices, &events)
            .unwrap();
        assert!(again.new_events.is_empty());
        assert!(!again.became_online);
        let all = db.agent_commands("agent-1", 10).unwrap();
        assert_eq!(all[0].status, "done");
        let agents = db.list_agents().unwrap();
        assert_eq!(agents.len(), 1);
        assert_eq!(agents[0].online_count, 1);
        assert_eq!(db.agent_devices("agent-1").unwrap().len(), 1);
        assert_eq!(db.agent_events("agent-1", 10).unwrap().len(), 1);
        let _ = std::fs::remove_file(path);
    }
}

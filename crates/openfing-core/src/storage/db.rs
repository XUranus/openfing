use crate::model::*;
use crate::scanner::port;
use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::info;

/// SQLite storage for device history
pub struct Database {
    conn: Connection,
}

impl Database {
    /// Open or create a database at the given path
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.configure()?;
        db.init_tables()?;
        info!("Database opened at {}", path.display());
        Ok(db)
    }

    /// Create an in-memory database (for testing)
    pub fn open_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.configure()?;
        db.init_tables()?;
        Ok(db)
    }

    /// Apply connection pragmas (foreign keys, WAL and busy timeout).
    fn configure(&self) -> Result<()> {
        self.conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;
             PRAGMA journal_mode = WAL;",
        )?;
        Ok(())
    }

    /// Initialize database tables
    fn init_tables(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS devices (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                ip TEXT NOT NULL,
                mac TEXT,
                hostname TEXT,
                vendor TEXT,
                device_type TEXT NOT NULL DEFAULT 'unknown',
                os_guess TEXT,
                status TEXT NOT NULL DEFAULT 'unknown',
                first_seen INTEGER NOT NULL,
                last_seen INTEGER NOT NULL,
                rtt_ms REAL,
                is_gateway INTEGER NOT NULL DEFAULT 0,
                is_local INTEGER NOT NULL DEFAULT 0,
                netbios_name TEXT,
                snmp_sys_descr TEXT,
                upnp_friendly_name TEXT,
                upnp_model_name TEXT,
                upnp_device_type TEXT,
                http_server TEXT,
                http_title TEXT,
                device_model TEXT,
                is_openfing_agent INTEGER NOT NULL DEFAULT 0,
                agent_id TEXT,
                agent_version TEXT,
                UNIQUE(ip)
            );

            CREATE TABLE IF NOT EXISTS ports (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                device_id INTEGER NOT NULL,
                number INTEGER NOT NULL,
                protocol TEXT NOT NULL,
                state TEXT NOT NULL,
                service TEXT,
                banner TEXT,
                FOREIGN KEY (device_id) REFERENCES devices(id) ON DELETE CASCADE,
                UNIQUE(device_id, number, protocol)
            );

            CREATE TABLE IF NOT EXISTS scan_history (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                device_count INTEGER NOT NULL,
                duration_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                event_type TEXT NOT NULL,
                ip TEXT,
                detail TEXT
            );

            CREATE TABLE IF NOT EXISTS speed_tests (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                download_mbps REAL NOT NULL,
                upload_mbps REAL NOT NULL,
                ping_ms REAL NOT NULL,
                jitter_ms REAL NOT NULL,
                server TEXT
            );

            CREATE TABLE IF NOT EXISTS presence_events (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                device_ip TEXT NOT NULL,
                mac TEXT,
                hostname TEXT,
                event_type TEXT NOT NULL,
                timestamp INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS blocked_devices (
                ip TEXT PRIMARY KEY,
                mac TEXT,
                blocked_at INTEGER NOT NULL,
                reason TEXT
            );

            CREATE TABLE IF NOT EXISTS schedule_rules (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                device_ip TEXT NOT NULL,
                block_start_hour INTEGER NOT NULL,
                block_end_hour INTEGER NOT NULL,
                days_of_week TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS isp_records (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                timestamp INTEGER NOT NULL,
                download_mbps REAL NOT NULL,
                upload_mbps REAL NOT NULL,
                ping_ms REAL NOT NULL,
                jitter_ms REAL NOT NULL,
                public_ip TEXT,
                isp_name TEXT,
                server TEXT
            );

            CREATE TABLE IF NOT EXISTS automation_rules (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL,
                enabled INTEGER NOT NULL DEFAULT 1,
                trigger_json TEXT NOT NULL,
                condition_json TEXT NOT NULL,
                action_json TEXT NOT NULL,
                created_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_devices_ip ON devices(ip);
            CREATE INDEX IF NOT EXISTS idx_devices_mac ON devices(mac);
            CREATE INDEX IF NOT EXISTS idx_devices_last_seen ON devices(last_seen);
            CREATE INDEX IF NOT EXISTS idx_ports_device_id ON ports(device_id);
            CREATE INDEX IF NOT EXISTS idx_events_timestamp ON events(timestamp);
            CREATE INDEX IF NOT EXISTS idx_speed_tests_timestamp ON speed_tests(timestamp);
            CREATE INDEX IF NOT EXISTS idx_presence_ip ON presence_events(device_ip);
            CREATE INDEX IF NOT EXISTS idx_schedule_ip ON schedule_rules(device_ip);
            CREATE INDEX IF NOT EXISTS idx_isp_timestamp ON isp_records(timestamp);

            CREATE TABLE IF NOT EXISTS daily_usage (
                device_ip TEXT NOT NULL,
                day TEXT NOT NULL,
                seconds INTEGER NOT NULL DEFAULT 0,
                PRIMARY KEY (device_ip, day)
            );

            CREATE TABLE IF NOT EXISTS bandwidth_samples (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                device_ip TEXT NOT NULL,
                timestamp INTEGER NOT NULL,
                rx_bytes_per_sec REAL NOT NULL,
                tx_bytes_per_sec REAL NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_bandwidth_ip ON bandwidth_samples(device_ip);
            ",
        )?;

        // Migration: add probe columns for existing databases that predate them
        let migration_cols = [
            "netbios_name",
            "snmp_sys_descr",
            "upnp_friendly_name",
            "upnp_model_name",
            "upnp_device_type",
            "http_server",
            "http_title",
            "device_model",
            "custom_name",
            "notes",
        ];
        for col in migration_cols {
            let sql = format!("ALTER TABLE devices ADD COLUMN {col} TEXT");
            // Ignore "duplicate column" errors — the column already exists
            let _ = self.conn.execute(&sql, []);
        }
        let _ = self.conn.execute(
            "ALTER TABLE devices ADD COLUMN is_openfing_agent INTEGER NOT NULL DEFAULT 0",
            [],
        );
        let _ = self
            .conn
            .execute("ALTER TABLE devices ADD COLUMN agent_id TEXT", []);
        let _ = self
            .conn
            .execute("ALTER TABLE devices ADD COLUMN agent_version TEXT", []);

        Ok(())
    }

    /// Upsert a device (insert or update)
    pub fn upsert_device(&self, device: &Device) -> Result<i64> {
        let ip_str = device.ip.to_string();
        let mac_str = device.mac.as_ref().map(|m| m.to_string());
        let type_str = device_type_str(&device.device_type);
        let status_str = device_status_str(&device.status);
        let first_seen = duration_since_epoch(device.first_seen);
        let last_seen = duration_since_epoch(device.last_seen);

        self.conn.execute(
            "
            INSERT INTO devices (ip, mac, hostname, vendor, device_type, os_guess, status,
                                 first_seen, last_seen, rtt_ms, is_gateway, is_local,
                                 netbios_name, snmp_sys_descr, upnp_friendly_name,
                                 upnp_model_name, upnp_device_type, http_server,
                                 http_title, device_model, is_openfing_agent, agent_id,
                                 agent_version)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                    ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)
            ON CONFLICT(ip) DO UPDATE SET
                mac = COALESCE(excluded.mac, mac),
                hostname = COALESCE(excluded.hostname, hostname),
                vendor = COALESCE(excluded.vendor, vendor),
                device_type = CASE WHEN excluded.device_type != 'unknown' THEN excluded.device_type ELSE device_type END,
                os_guess = COALESCE(excluded.os_guess, os_guess),
                status = excluded.status,
                last_seen = excluded.last_seen,
                rtt_ms = COALESCE(excluded.rtt_ms, rtt_ms),
                is_gateway = excluded.is_gateway,
                netbios_name = COALESCE(excluded.netbios_name, netbios_name),
                snmp_sys_descr = COALESCE(excluded.snmp_sys_descr, snmp_sys_descr),
                upnp_friendly_name = COALESCE(excluded.upnp_friendly_name, upnp_friendly_name),
                upnp_model_name = COALESCE(excluded.upnp_model_name, upnp_model_name),
                upnp_device_type = COALESCE(excluded.upnp_device_type, upnp_device_type),
                http_server = COALESCE(excluded.http_server, http_server),
                http_title = COALESCE(excluded.http_title, http_title),
                device_model = COALESCE(excluded.device_model, device_model),
                is_openfing_agent = excluded.is_openfing_agent,
                agent_id = COALESCE(excluded.agent_id, agent_id),
                agent_version = COALESCE(excluded.agent_version, agent_version)
            ",
            params![
                ip_str,
                mac_str,
                device.hostname,
                device.vendor,
                type_str,
                device.os_guess,
                status_str,
                first_seen,
                last_seen,
                device.rtt_ms,
                device.is_gateway as i32,
                device.is_local as i32,
                device.netbios_name,
                device.snmp_sys_descr,
                device.upnp_friendly_name,
                device.upnp_model_name,
                device.upnp_device_type,
                device.http_server,
                device.http_title,
                device.device_model,
                device.is_openfing_agent as i32,
                device.agent_id,
                device.agent_version,
            ],
        )?;

        // Query the actual device ID (last_insert_rowid is unreliable on UPDATE)
        let device_id: i64 = self.conn.query_row(
            "SELECT id FROM devices WHERE ip = ?1",
            params![ip_str],
            |row| row.get(0),
        )?;

        // Upsert ports and remove stale rows that are no longer reported.
        let keep: std::collections::HashSet<(u16, &'static str)> = device
            .open_ports
            .iter()
            .map(|p| (p.number, protocol_str(&p.protocol)))
            .collect();

        let existing_ports: Vec<(u16, String)> = {
            let mut stmt = self
                .conn
                .prepare("SELECT number, protocol FROM ports WHERE device_id = ?1")?;
            let rows = stmt.query_map(params![device_id], |row| {
                Ok((row.get::<_, u16>(0)?, row.get::<_, String>(1)?))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        for (number, protocol) in existing_ports {
            let keep_proto = match protocol.as_str() {
                "TCP" => "TCP",
                "UDP" => "UDP",
                _ => "TCP",
            };
            if !keep.contains(&(number, keep_proto)) {
                self.conn.execute(
                    "DELETE FROM ports WHERE device_id = ?1 AND number = ?2 AND protocol = ?3",
                    params![device_id, number, protocol],
                )?;
            }
        }

        for port in &device.open_ports {
            self.conn.execute(
                "
                INSERT INTO ports (device_id, number, protocol, state, service, banner)
                VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                ON CONFLICT(device_id, number, protocol) DO UPDATE SET
                    state = excluded.state,
                    service = COALESCE(excluded.service, service),
                    banner = COALESCE(excluded.banner, banner)
                ",
                params![
                    device_id,
                    port.number,
                    protocol_str(&port.protocol),
                    port_state_str(&port.state),
                    port.service,
                    port.banner,
                ],
            )?;
        }

        Ok(device_id)
    }

    /// Save a list of devices in a single transaction
    pub fn save_devices(&self, devices: &[Device]) -> Result<()> {
        let tx = self.conn.unchecked_transaction()?;
        for device in devices {
            self.upsert_device(device)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Update user-editable fields (custom name and notes) for a device.
    pub fn update_device_custom_fields(
        &self,
        ip: &str,
        custom_name: Option<&str>,
        notes: Option<&str>,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE devices SET custom_name = ?1, notes = ?2 WHERE ip = ?3",
            params![custom_name, notes, ip],
        )?;
        Ok(())
    }

    /// Get all known devices with their ports
    pub fn get_all_devices(&self) -> Result<Vec<Device>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ip, mac, hostname, vendor, device_type, os_guess, status,
                    first_seen, last_seen, rtt_ms, is_gateway, is_local,
                    netbios_name, snmp_sys_descr, upnp_friendly_name,
                    upnp_model_name, upnp_device_type, http_server,
                    http_title, device_model, custom_name, notes,
                    is_openfing_agent, agent_id, agent_version
             FROM devices ORDER BY last_seen DESC",
        )?;

        // Load devices with their DB IDs
        let rows = stmt.query_map([], |row| {
            let device_id: i64 = row.get(0)?;
            let ip_str: String = row.get(1)?;
            let mac_str: Option<String> = row.get(2)?;
            let type_str: String = row.get(5)?;
            let status_str: String = row.get(7)?;
            let first_seen_secs: u64 = row.get(8)?;
            let last_seen_secs: u64 = row.get(9)?;

            Ok((
                device_id,
                Device {
                    ip: ip_str
                        .parse()
                        .unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)),
                    mac: mac_str.map(|s| MacAddress::new(&s)),
                    hostname: row.get(3)?,
                    vendor: row.get(4)?,
                    device_type: parse_device_type(&type_str),
                    os_guess: row.get(6)?,
                    open_ports: vec![],
                    services: vec![],
                    status: parse_device_status(&status_str),
                    first_seen: UNIX_EPOCH + Duration::from_secs(first_seen_secs),
                    last_seen: UNIX_EPOCH + Duration::from_secs(last_seen_secs),
                    rtt_ms: row.get(10)?,
                    is_gateway: row.get::<_, i32>(11)? != 0,
                    is_local: row.get::<_, i32>(12)? != 0,
                    netbios_name: row.get(13)?,
                    snmp_sys_descr: row.get(14)?,
                    upnp_friendly_name: row.get(15)?,
                    upnp_model_name: row.get(16)?,
                    upnp_device_type: row.get(17)?,
                    http_server: row.get(18)?,
                    http_title: row.get(19)?,
                    device_model: row.get(20)?,
                    custom_name: row.get(21)?,
                    notes: row.get(22)?,
                    is_openfing_agent: row.get::<_, i32>(23)? != 0,
                    agent_id: row.get(24)?,
                    agent_version: row.get(25)?,
                },
            ))
        })?;

        let mut pairs: Vec<(i64, Device)> = rows.collect::<Result<Vec<_>, _>>()?;

        // Load all ports in one query
        let mut port_stmt = self
            .conn
            .prepare("SELECT device_id, number, protocol, state, service, banner FROM ports")?;

        let port_rows = port_stmt.query_map([], |row| {
            let device_id: i64 = row.get(0)?;
            let protocol_str: String = row.get(2)?;
            let state_str: String = row.get(3)?;
            Ok((
                device_id,
                Port {
                    number: row.get::<_, u16>(1)?,
                    protocol: parse_protocol(&protocol_str),
                    state: parse_port_state(&state_str),
                    service: row.get(4)?,
                    banner: row.get(5)?,
                },
            ))
        })?;

        let ports: Vec<(i64, Port)> = port_rows.collect::<Result<Vec<_>, _>>()?;
        let mut ports_by_device: std::collections::HashMap<i64, Vec<Port>> =
            std::collections::HashMap::new();
        for (device_id, port) in ports {
            ports_by_device.entry(device_id).or_default().push(port);
        }

        // Assign grouped ports to devices
        for (device_id, device) in &mut pairs {
            let device_ports = ports_by_device.remove(device_id).unwrap_or_default();
            device.services = port::identify_services(&device_ports);
            device.open_ports = device_ports;
        }

        Ok(pairs.into_iter().map(|(_, d)| d).collect())
    }

    /// Record a scan in history
    pub fn record_scan(&self, device_count: usize, duration_ms: u64) -> Result<()> {
        let now = crate::utils::now_epoch();

        self.conn.execute(
            "INSERT INTO scan_history (timestamp, device_count, duration_ms) VALUES (?1, ?2, ?3)",
            params![now, device_count as i64, duration_ms as i64],
        )?;
        Ok(())
    }

    /// Get recent scan history entries
    pub fn get_scan_history(&self, limit: usize) -> Result<Vec<ScanHistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, device_count, duration_ms FROM scan_history ORDER BY id DESC LIMIT ?1"
        )?;

        let entries = stmt
            .query_map(params![limit as i64], |row| {
                Ok(ScanHistoryEntry {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    device_count: row.get::<_, i64>(2)? as usize,
                    duration_ms: row.get::<_, i64>(3)? as u64,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        Ok(entries)
    }

    // ── Events (Timeline) ─────────────────────────────────

    pub fn record_event(
        &self,
        event_type: &str,
        ip: Option<&str>,
        detail: Option<&str>,
    ) -> Result<()> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT INTO events (timestamp, event_type, ip, detail) VALUES (?1, ?2, ?3, ?4)",
            params![now, event_type, ip, detail],
        )?;
        Ok(())
    }

    pub fn get_events(&self, limit: usize, offset: usize) -> Result<Vec<TimelineEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, event_type, ip, detail FROM events ORDER BY id DESC LIMIT ?1 OFFSET ?2"
        )?;
        let entries = stmt
            .query_map(params![limit as i64, offset as i64], |row| {
                Ok(TimelineEvent {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    event_type: row.get(2)?,
                    ip: row.get(3)?,
                    detail: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    pub fn get_events_since(&self, timestamp: u64) -> Result<Vec<TimelineEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, event_type, ip, detail FROM events WHERE timestamp > ?1 ORDER BY id DESC"
        )?;
        let entries = stmt
            .query_map(params![timestamp], |row| {
                Ok(TimelineEvent {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    event_type: row.get(2)?,
                    ip: row.get(3)?,
                    detail: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    /// Get internet outage history by pairing internet_down/internet_up events
    pub fn get_outage_history(&self, limit: usize) -> Result<Vec<OutageRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT timestamp, event_type FROM events WHERE event_type IN ('internet_down', 'internet_up') ORDER BY id DESC LIMIT ?1"
        )?;
        let rows: Vec<(u64, String)> = stmt
            .query_map(params![limit as i64 * 2], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<Result<Vec<_>, _>>()?;

        let mut outages = Vec::new();
        let mut pending_down: Option<u64> = None;

        // Events are in reverse chronological order; pair down→up
        for (ts, etype) in rows.into_iter().rev() {
            match etype.as_str() {
                "internet_down" => {
                    if pending_down.is_some() {
                        // Previous down was never resolved
                        outages.push(OutageRecord {
                            down_timestamp: pending_down.take().unwrap(),
                            up_timestamp: None,
                            duration_secs: None,
                        });
                    }
                    pending_down = Some(ts);
                }
                "internet_up" => {
                    if let Some(down_ts) = pending_down.take() {
                        let duration = ts.saturating_sub(down_ts);
                        outages.push(OutageRecord {
                            down_timestamp: down_ts,
                            up_timestamp: Some(ts),
                            duration_secs: Some(duration),
                        });
                    }
                }
                _ => {}
            }
        }
        // If there's a pending unresolved down
        if let Some(down_ts) = pending_down {
            outages.push(OutageRecord {
                down_timestamp: down_ts,
                up_timestamp: None,
                duration_secs: None,
            });
        }

        outages.reverse(); // most recent first
        outages.truncate(limit);
        Ok(outages)
    }

    // ── Speed Test History ─────────────────────────────────

    pub fn record_speed_test(
        &self,
        download_mbps: f64,
        upload_mbps: f64,
        ping_ms: f64,
        jitter_ms: f64,
        server: &str,
    ) -> Result<()> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT INTO speed_tests (timestamp, download_mbps, upload_mbps, ping_ms, jitter_ms, server) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![now, download_mbps, upload_mbps, ping_ms, jitter_ms, server],
        )?;
        Ok(())
    }

    pub fn get_speed_history(&self, limit: usize) -> Result<Vec<SpeedTestEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, download_mbps, upload_mbps, ping_ms, jitter_ms, server FROM speed_tests ORDER BY id DESC LIMIT ?1"
        )?;
        let entries = stmt
            .query_map(params![limit as i64], |row| {
                Ok(SpeedTestEntry {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    download_mbps: row.get(2)?,
                    upload_mbps: row.get(3)?,
                    ping_ms: row.get(4)?,
                    jitter_ms: row.get(5)?,
                    server: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    /// Get the timestamp of the most recent speed test, if any
    pub fn get_last_speed_test_timestamp(&self) -> Result<Option<u64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT timestamp FROM speed_tests ORDER BY id DESC LIMIT 1")?;
        let mut rows = stmt.query_map([], |row| row.get::<_, u64>(0))?;
        match rows.next() {
            Some(Ok(ts)) => Ok(Some(ts)),
            _ => Ok(None),
        }
    }

    // ── Presence Tracking ──────────────────────────────────

    pub fn record_presence(
        &self,
        device_ip: &str,
        mac: Option<&str>,
        hostname: Option<&str>,
        event_type: &str,
    ) -> Result<()> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT INTO presence_events (device_ip, mac, hostname, event_type, timestamp) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![device_ip, mac, hostname, event_type, now],
        )?;
        Ok(())
    }

    pub fn get_presence_history(
        &self,
        device_ip: &str,
        limit: usize,
    ) -> Result<Vec<PresenceEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, device_ip, mac, hostname, event_type, timestamp FROM presence_events WHERE device_ip = ?1 ORDER BY id DESC LIMIT ?2"
        )?;
        let entries = stmt
            .query_map(params![device_ip, limit as i64], |row| {
                Ok(PresenceEvent {
                    id: row.get(0)?,
                    device_ip: row.get(1)?,
                    mac: row.get(2)?,
                    hostname: row.get(3)?,
                    event_type: row.get(4)?,
                    timestamp: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    pub fn get_last_presence_event(&self, device_ip: &str) -> Result<Option<PresenceEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, device_ip, mac, hostname, event_type, timestamp FROM presence_events WHERE device_ip = ?1 ORDER BY id DESC LIMIT 1"
        )?;
        let mut rows = stmt.query_map(params![device_ip], |row| {
            Ok(PresenceEvent {
                id: row.get(0)?,
                device_ip: row.get(1)?,
                mac: row.get(2)?,
                hostname: row.get(3)?,
                event_type: row.get(4)?,
                timestamp: row.get(5)?,
            })
        })?;
        match rows.next() {
            Some(Ok(e)) => Ok(Some(e)),
            _ => Ok(None),
        }
    }

    /// Get the most recent presence event for every device (single query).
    pub fn get_latest_presence_by_device(
        &self,
    ) -> Result<std::collections::HashMap<String, PresenceEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, device_ip, mac, hostname, event_type, timestamp \
             FROM presence_events p \
             WHERE id = (SELECT MAX(id) FROM presence_events q WHERE q.device_ip = p.device_ip)",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(PresenceEvent {
                id: row.get(0)?,
                device_ip: row.get(1)?,
                mac: row.get(2)?,
                hostname: row.get(3)?,
                event_type: row.get(4)?,
                timestamp: row.get(5)?,
            })
        })?;
        let mut map = std::collections::HashMap::new();
        for event in rows {
            let event = event?;
            map.insert(event.device_ip.clone(), event);
        }
        Ok(map)
    }

    /// Get all presence events across all devices (for flapping detection)
    pub fn get_all_presence_events(&self, limit: usize) -> Result<Vec<PresenceEvent>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, device_ip, mac, hostname, event_type, timestamp FROM presence_events ORDER BY id DESC LIMIT ?1"
        )?;
        let entries = stmt
            .query_map(params![limit as i64], |row| {
                Ok(PresenceEvent {
                    id: row.get(0)?,
                    device_ip: row.get(1)?,
                    mac: row.get(2)?,
                    hostname: row.get(3)?,
                    event_type: row.get(4)?,
                    timestamp: row.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    // ── Blocked Devices ────────────────────────────────────

    pub fn block_device(&self, ip: &str, mac: Option<&str>, reason: &str) -> Result<()> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT OR REPLACE INTO blocked_devices (ip, mac, blocked_at, reason) VALUES (?1, ?2, ?3, ?4)",
            params![ip, mac, now, reason],
        )?;
        Ok(())
    }

    pub fn unblock_device(&self, ip: &str) -> Result<()> {
        self.conn
            .execute("DELETE FROM blocked_devices WHERE ip = ?1", params![ip])?;
        Ok(())
    }

    pub fn get_blocked_devices(&self) -> Result<Vec<BlockedDevice>> {
        let mut stmt = self.conn.prepare(
            "SELECT ip, mac, blocked_at, reason FROM blocked_devices ORDER BY blocked_at DESC",
        )?;
        let entries = stmt
            .query_map([], |row| {
                Ok(BlockedDevice {
                    ip: row.get(0)?,
                    mac: row.get(1)?,
                    blocked_at: row.get(2)?,
                    reason: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    // ── Schedule Rules (Parental Controls) ────────────────

    pub fn add_schedule_rule(
        &self,
        device_ip: &str,
        start_hour: i32,
        end_hour: i32,
        days: &str,
    ) -> Result<i64> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT INTO schedule_rules (device_ip, block_start_hour, block_end_hour, days_of_week, enabled, created_at) VALUES (?1, ?2, ?3, ?4, 1, ?5)",
            params![device_ip, start_hour, end_hour, days, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn remove_schedule_rule(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM schedule_rules WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_schedule_rules(&self) -> Result<Vec<ScheduleRule>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, device_ip, block_start_hour, block_end_hour, days_of_week, enabled, created_at FROM schedule_rules ORDER BY created_at DESC"
        )?;
        let entries = stmt
            .query_map([], |row| {
                Ok(ScheduleRule {
                    id: row.get(0)?,
                    device_ip: row.get(1)?,
                    block_start_hour: row.get(2)?,
                    block_end_hour: row.get(3)?,
                    days_of_week: row.get(4)?,
                    enabled: row.get::<_, i32>(5)? != 0,
                    created_at: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    pub fn get_active_schedule_rules(
        &self,
        hour: i32,
        day_of_week: &str,
    ) -> Result<Vec<ScheduleRule>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, device_ip, block_start_hour, block_end_hour, days_of_week, enabled, created_at \
             FROM schedule_rules WHERE enabled = 1"
        )?;
        let entries: Vec<ScheduleRule> = stmt
            .query_map([], |row| {
                Ok(ScheduleRule {
                    id: row.get(0)?,
                    device_ip: row.get(1)?,
                    block_start_hour: row.get(2)?,
                    block_end_hour: row.get(3)?,
                    days_of_week: row.get(4)?,
                    enabled: row.get::<_, i32>(5)? != 0,
                    created_at: row.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;

        // Filter by current hour and day
        let active = entries
            .into_iter()
            .filter(|r| {
                if !r.days_of_week.contains(day_of_week) {
                    return false;
                }
                if r.block_start_hour <= r.block_end_hour {
                    hour >= r.block_start_hour && hour < r.block_end_hour
                } else {
                    // Overnight rule (e.g. 22:00 - 06:00)
                    hour >= r.block_start_hour || hour < r.block_end_hour
                }
            })
            .collect();
        Ok(active)
    }

    // ── ISP Records ───────────────────────────────────────

    #[allow(clippy::too_many_arguments)]
    pub fn record_isp_benchmark(
        &self,
        download: f64,
        upload: f64,
        ping: f64,
        jitter: f64,
        public_ip: Option<&str>,
        isp: Option<&str>,
        server: &str,
    ) -> Result<()> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT INTO isp_records (timestamp, download_mbps, upload_mbps, ping_ms, jitter_ms, public_ip, isp_name, server) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![now, download, upload, ping, jitter, public_ip, isp, server],
        )?;
        Ok(())
    }

    pub fn get_isp_history(&self, limit: usize) -> Result<Vec<IspRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, timestamp, download_mbps, upload_mbps, ping_ms, jitter_ms, public_ip, isp_name, server FROM isp_records ORDER BY id DESC LIMIT ?1"
        )?;
        let entries = stmt
            .query_map(params![limit as i64], |row| {
                Ok(IspRecord {
                    id: row.get(0)?,
                    timestamp: row.get(1)?,
                    download_mbps: row.get(2)?,
                    upload_mbps: row.get(3)?,
                    ping_ms: row.get(4)?,
                    jitter_ms: row.get(5)?,
                    public_ip: row.get(6)?,
                    isp_name: row.get(7)?,
                    server: row.get(8)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    // ── Bandwidth Samples ────────────────────────────────────

    pub fn record_bandwidth_sample(&self, device_ip: &str, rx_bps: f64, tx_bps: f64) -> Result<()> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT INTO bandwidth_samples (device_ip, timestamp, rx_bytes_per_sec, tx_bytes_per_sec) VALUES (?1, ?2, ?3, ?4)",
            params![device_ip, now, rx_bps, tx_bps],
        )?;
        Ok(())
    }

    pub fn get_bandwidth_history(
        &self,
        device_ip: &str,
        limit: usize,
    ) -> Result<Vec<BandwidthHistoryEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, device_ip, timestamp, rx_bytes_per_sec, tx_bytes_per_sec FROM bandwidth_samples WHERE device_ip = ?1 ORDER BY id DESC LIMIT ?2"
        )?;
        let entries = stmt
            .query_map(params![device_ip, limit as i64], |row| {
                Ok(BandwidthHistoryEntry {
                    id: row.get(0)?,
                    device_ip: row.get(1)?,
                    timestamp: row.get(2)?,
                    rx_bytes_per_sec: row.get(3)?,
                    tx_bytes_per_sec: row.get(4)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(entries)
    }

    // ── Daily Usage (parental time limits) ──────────────────

    pub fn add_daily_usage(&self, device_ip: &str, day: &str, seconds: u64) -> Result<()> {
        if seconds == 0 {
            return Ok(());
        }
        self.conn.execute(
            "INSERT INTO daily_usage (device_ip, day, seconds) VALUES (?1, ?2, ?3)
             ON CONFLICT(device_ip, day) DO UPDATE SET seconds = seconds + excluded.seconds",
            params![device_ip, day, seconds as i64],
        )?;
        Ok(())
    }

    pub fn get_daily_usage_map(&self, day: &str) -> Result<std::collections::HashMap<String, u64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT device_ip, seconds FROM daily_usage WHERE day = ?1")?;
        let rows = stmt.query_map(params![day], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)? as u64))
        })?;
        let mut map = std::collections::HashMap::new();
        for row in rows {
            let (ip, secs) = row?;
            map.insert(ip, secs);
        }
        Ok(map)
    }

    // ── Automation Rules ────────────────────────────────────

    pub fn add_automation_rule(
        &self,
        name: &str,
        trigger_json: &str,
        condition_json: &str,
        action_json: &str,
    ) -> Result<i64> {
        let now = crate::utils::now_epoch();
        self.conn.execute(
            "INSERT INTO automation_rules (name, enabled, trigger_json, condition_json, action_json, created_at) VALUES (?1, 1, ?2, ?3, ?4, ?5)",
            params![name, trigger_json, condition_json, action_json, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn update_automation_rule(
        &self,
        id: i64,
        name: &str,
        trigger_json: &str,
        condition_json: &str,
        action_json: &str,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE automation_rules SET name = ?1, trigger_json = ?2, condition_json = ?3, action_json = ?4 WHERE id = ?5",
            params![name, trigger_json, condition_json, action_json, id],
        )?;
        Ok(())
    }

    pub fn toggle_automation_rule(&self, id: i64, enabled: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE automation_rules SET enabled = ?1 WHERE id = ?2",
            params![enabled as i32, id],
        )?;
        Ok(())
    }

    pub fn remove_automation_rule(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM automation_rules WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn get_automation_rules(&self) -> Result<Vec<crate::automation::AutomationRule>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, enabled, trigger_json, condition_json, action_json, created_at FROM automation_rules ORDER BY created_at DESC"
        )?;
        let mut rules = Vec::new();
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i32>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, u64>(6)?,
            ))
        })?;
        for row in rows {
            let (id, name, enabled, trigger_json, condition_json, action_json, created_at) = row?;
            let trigger = match serde_json::from_str(&trigger_json) {
                Ok(t) => t,
                Err(e) => {
                    tracing::warn!("Automation rule {}: invalid trigger_json: {}", id, e);
                    continue;
                }
            };
            let condition = match serde_json::from_str(&condition_json) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("Automation rule {}: invalid condition_json: {}", id, e);
                    continue;
                }
            };
            let action = match serde_json::from_str(&action_json) {
                Ok(a) => a,
                Err(e) => {
                    tracing::warn!("Automation rule {}: invalid action_json: {}", id, e);
                    continue;
                }
            };
            rules.push(crate::automation::AutomationRule {
                id,
                name,
                enabled: enabled != 0,
                trigger,
                condition,
                action,
                created_at,
            });
        }
        Ok(rules)
    }
}

/// A single scan history entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanHistoryEntry {
    pub id: i64,
    pub timestamp: u64,
    pub device_count: usize,
    pub duration_ms: u64,
}

/// A timeline event stored in the database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub id: i64,
    pub timestamp: u64,
    pub event_type: String,
    pub ip: Option<String>,
    pub detail: Option<String>,
}

/// A speed test result stored in the database
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedTestEntry {
    pub id: i64,
    pub timestamp: u64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub server: Option<String>,
}

/// A presence event (device arrived/left)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresenceEvent {
    pub id: i64,
    pub device_ip: String,
    pub mac: Option<String>,
    pub hostname: Option<String>,
    pub event_type: String,
    pub timestamp: u64,
}

/// A blocked device entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BlockedDevice {
    pub ip: String,
    pub mac: Option<String>,
    pub blocked_at: u64,
    pub reason: Option<String>,
}

/// An internet outage record (paired down/up events)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutageRecord {
    pub down_timestamp: u64,
    pub up_timestamp: Option<u64>,
    pub duration_secs: Option<u64>,
}

/// A parental control schedule rule
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleRule {
    pub id: i64,
    pub device_ip: String,
    pub block_start_hour: i32,
    pub block_end_hour: i32,
    pub days_of_week: String,
    pub enabled: bool,
    pub created_at: u64,
}

/// An ISP benchmark record
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IspRecord {
    pub id: i64,
    pub timestamp: u64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub public_ip: Option<String>,
    pub isp_name: Option<String>,
    pub server: Option<String>,
}

/// A bandwidth history entry
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BandwidthHistoryEntry {
    pub id: i64,
    pub device_ip: String,
    pub timestamp: u64,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
}

fn duration_since_epoch(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn parse_device_type(s: &str) -> DeviceType {
    match s {
        "router" => DeviceType::Router,
        "desktop" => DeviceType::Desktop,
        "laptop" => DeviceType::Laptop,
        "smartphone" => DeviceType::Smartphone,
        "tablet" => DeviceType::Tablet,
        "smarttv" | "smart tv" | "smart_tv" => DeviceType::SmartTV,
        "printer" => DeviceType::Printer,
        "iot" => DeviceType::IoT,
        "camera" => DeviceType::Camera,
        "gameconsole" | "game console" | "game_console" => DeviceType::GameConsole,
        "server" => DeviceType::Server,
        "networkdevice" | "network device" | "network_device" => DeviceType::NetworkDevice,
        "wearable" => DeviceType::Wearable,
        "speaker" => DeviceType::Speaker,
        "nas" => DeviceType::NAS,
        _ => DeviceType::Unknown,
    }
}

fn parse_device_status(s: &str) -> DeviceStatus {
    match s {
        "online" => DeviceStatus::Online,
        "offline" => DeviceStatus::Offline,
        _ => DeviceStatus::Unknown,
    }
}

fn parse_protocol(s: &str) -> Protocol {
    match s {
        "TCP" => Protocol::TCP,
        "UDP" => Protocol::UDP,
        _ => Protocol::TCP,
    }
}

fn parse_port_state(s: &str) -> PortState {
    match s {
        "Open" => PortState::Open,
        "Closed" => PortState::Closed,
        "Filtered" => PortState::Filtered,
        "OpenFiltered" => PortState::OpenFiltered,
        _ => PortState::Open,
    }
}

fn device_type_str(dt: &DeviceType) -> &'static str {
    match dt {
        DeviceType::Router => "router",
        DeviceType::Desktop => "desktop",
        DeviceType::Laptop => "laptop",
        DeviceType::Smartphone => "smartphone",
        DeviceType::Tablet => "tablet",
        DeviceType::SmartTV => "smarttv",
        DeviceType::Printer => "printer",
        DeviceType::IoT => "iot",
        DeviceType::Camera => "camera",
        DeviceType::GameConsole => "gameconsole",
        DeviceType::Server => "server",
        DeviceType::NetworkDevice => "networkdevice",
        DeviceType::Wearable => "wearable",
        DeviceType::Speaker => "speaker",
        DeviceType::NAS => "nas",
        DeviceType::Unknown => "unknown",
    }
}

fn device_status_str(ds: &DeviceStatus) -> &'static str {
    match ds {
        DeviceStatus::Online => "online",
        DeviceStatus::Offline => "offline",
        DeviceStatus::Unknown => "unknown",
    }
}

fn protocol_str(p: &Protocol) -> &'static str {
    match p {
        Protocol::TCP => "TCP",
        Protocol::UDP => "UDP",
    }
}

fn port_state_str(ps: &PortState) -> &'static str {
    match ps {
        PortState::Open => "Open",
        PortState::Closed => "Closed",
        PortState::Filtered => "Filtered",
        PortState::OpenFiltered => "OpenFiltered",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn persists_openfing_agent_metadata() {
        let db = Database::open_memory().unwrap();
        let mut device = Device::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)));
        device.mac = Some(MacAddress::new("AA:BB:CC:DD:EE:FF"));
        device.status = DeviceStatus::Online;
        device.is_openfing_agent = true;
        device.agent_id = Some("agent-12345678".into());
        device.agent_version = Some("0.1.0".into());
        db.upsert_device(&device).unwrap();

        let loaded = db.get_all_devices().unwrap();
        assert_eq!(loaded.len(), 1);
        assert!(loaded[0].is_openfing_agent);
        assert_eq!(loaded[0].agent_id.as_deref(), Some("agent-12345678"));
        assert_eq!(loaded[0].agent_version.as_deref(), Some("0.1.0"));
    }
}

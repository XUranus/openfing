use crate::model::*;
use crate::scanner::port;
use anyhow::Result;
use rusqlite::{params, Connection};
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
        db.init_tables()?;
        info!("Database opened at {}", path.display());
        Ok(db)
    }

    /// Create an in-memory database (for testing)
    pub fn open_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_tables()?;
        Ok(db)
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

            CREATE INDEX IF NOT EXISTS idx_devices_ip ON devices(ip);
            CREATE INDEX IF NOT EXISTS idx_devices_mac ON devices(mac);
            CREATE INDEX IF NOT EXISTS idx_devices_last_seen ON devices(last_seen);
            CREATE INDEX IF NOT EXISTS idx_ports_device_id ON ports(device_id);
            ",
        )?;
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
                                 first_seen, last_seen, rtt_ms, is_gateway, is_local)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(ip) DO UPDATE SET
                mac = COALESCE(excluded.mac, mac),
                hostname = COALESCE(excluded.hostname, hostname),
                vendor = COALESCE(excluded.vendor, vendor),
                device_type = CASE WHEN excluded.device_type != 'unknown' THEN excluded.device_type ELSE device_type END,
                os_guess = COALESCE(excluded.os_guess, os_guess),
                status = excluded.status,
                last_seen = excluded.last_seen,
                rtt_ms = COALESCE(excluded.rtt_ms, rtt_ms),
                is_gateway = excluded.is_gateway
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
            ],
        )?;

        // Query the actual device ID (last_insert_rowid is unreliable on UPDATE)
        let device_id: i64 = self.conn.query_row(
            "SELECT id FROM devices WHERE ip = ?1",
            params![ip_str],
            |row| row.get(0),
        )?;

        // Upsert ports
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

    /// Get all known devices with their ports
    pub fn get_all_devices(&self) -> Result<Vec<Device>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, ip, mac, hostname, vendor, device_type, os_guess, status,
                    first_seen, last_seen, rtt_ms, is_gateway, is_local
             FROM devices ORDER BY last_seen DESC",
        )?;

        // Load devices with their DB IDs
        let _device_ids: Vec<i64> = Vec::new();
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
                    ip: ip_str.parse().unwrap_or(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)),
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
                },
            ))
        })?;

        let mut pairs: Vec<(i64, Device)> = rows.collect::<Result<Vec<_>, _>>()?;

        // Load all ports in one query
        let mut port_stmt = self.conn.prepare(
            "SELECT device_id, number, protocol, state, service, banner FROM ports",
        )?;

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

        // Group ports by device_id and assign to devices
        for (device_id, device) in &mut pairs {
            let device_ports: Vec<Port> = ports
                .iter()
                .filter(|(pid, _)| pid == device_id)
                .map(|(_, p)| p.clone())
                .collect();
            device.services = port::identify_services(&device_ports);
            device.open_ports = device_ports;
        }

        Ok(pairs.into_iter().map(|(_, d)| d).collect())
    }

    /// Record a scan in history
    pub fn record_scan(&self, device_count: usize, duration_ms: u64) -> Result<()> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        self.conn.execute(
            "INSERT INTO scan_history (timestamp, device_count, duration_ms) VALUES (?1, ?2, ?3)",
            params![now, device_count as i64, duration_ms as i64],
        )?;
        Ok(())
    }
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

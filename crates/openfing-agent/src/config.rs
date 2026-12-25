//! CLI, environment and persisted configuration for `openfing-agent`.

use anyhow::{anyhow, bail, Context, Result};
use openfing_core::model::NetworkInterface;
use openfing_core::platform;
use openfing_core::settings::{self, AppSettings};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::DefaultHasher;
use std::fmt::Display;
use std::hash::{Hash, Hasher};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const HELP: &str = r#"OpenFing Agent — headless 24/7 network monitoring daemon

USAGE:
    openfing-agent [OPTIONS]

OPTIONS:
    --config-dir <DIR>      Config and data directory
                            [env: OPENFING_AGENT_CONFIG_DIR]
                            [default: $XDG_CONFIG_HOME/openfing-agent or ~/.config/openfing-agent]
    --interface <NAME|IP>   Interface to scan; default first non-loopback active interface
                            [env: OPENFING_AGENT_INTERFACE]
    --interval <SECONDS>    Scan interval in seconds (minimum 10, default 60)
                            [env: OPENFING_AGENT_INTERVAL]
    --db <PATH>             SQLite database path, relative to config-dir unless absolute
                            [env: OPENFING_AGENT_DB]
    --api-bind <ADDR>       REST API/dashboard bind address (default 127.0.0.1)
                            [env: OPENFING_AGENT_API_BIND]
    --api-port <PORT>       REST API/dashboard port (default 9821)
                            [env: OPENFING_AGENT_API_PORT]
    --api-key <KEY>         Optional X-API-Key authentication value
                            [env: OPENFING_AGENT_API_KEY]
    --no-api                Disable the local REST API and dashboard
                            [env: OPENFING_AGENT_NO_API]
    --hub-url <URL>         OpenFing Hub base URL for remote sync/control
                            [env: OPENFING_AGENT_HUB_URL]
    --pairing-code <CODE>   One-time pairing code for first hub enrollment
                            [env: OPENFING_AGENT_PAIRING_CODE]
    --hub-sync-secs <SECS>  Hub sync interval in seconds (default 15, min 5)
                            [env: OPENFING_AGENT_HUB_SYNC_SECS]
    --log-level <LEVEL>     trace|debug|info|warn|error (default info)
                            [env: OPENFING_AGENT_LOG_LEVEL]
    --once                  Run a single scan, persist it, print results, and exit
    --json                  With --once, print devices as JSON
    --print-config          Print effective configuration as JSON and exit
    -h, --help              Show this help
    -V, --version           Show version
"#;

#[derive(Debug, Default)]
pub struct Cli {
    pub help: bool,
    pub version: bool,
    pub config_dir: Option<PathBuf>,
    pub interface: Option<String>,
    pub interval: Option<u64>,
    pub db: Option<String>,
    pub api_bind: Option<IpAddr>,
    pub api_port: Option<u16>,
    pub api_key: Option<String>,
    pub no_api: bool,
    pub once: bool,
    pub json: bool,
    pub log_level: Option<String>,
    pub print_config: bool,
    pub hub_url: Option<String>,
    pub pairing_code: Option<String>,
    pub hub_sync_secs: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
struct AgentMeta {
    interface: Option<String>,
    api_bind: Option<String>,
    hub_url: Option<String>,
    hub_sync_secs: Option<u64>,
}

#[derive(Clone)]
pub struct EffectiveConfig {
    pub config_dir: PathBuf,
    pub settings: AppSettings,
    pub settings_path: PathBuf,
    pub meta_path: PathBuf,
    pub interface: Option<String>,
    pub api_bind: IpAddr,
    pub db_path: PathBuf,
    pub agent_id: String,
    pub once: bool,
    pub json: bool,
    pub print_config: bool,
    pub hub_url: Option<String>,
    pub hub_sync_secs: u64,
    pub hub_token_path: PathBuf,
    pub pairing_code: Option<String>,
}

impl EffectiveConfig {
    pub fn db_path_string(&self) -> String {
        self.db_path.to_string_lossy().to_string()
    }

    pub fn api_enabled(&self) -> bool {
        self.settings.api_enabled
    }

    pub fn api_key(&self) -> Option<String> {
        if self.settings.api_key.trim().is_empty() {
            None
        } else {
            Some(self.settings.api_key.clone())
        }
    }

    pub fn printable(&self) -> serde_json::Value {
        serde_json::json!({
            "name": "OpenFing Agent",
            "version": VERSION,
            "agent_id": self.agent_id,
            "config_dir": self.config_dir,
            "settings_path": self.settings_path,
            "meta_path": self.meta_path,
            "db_path": self.db_path,
            "interface": self.interface,
            "scan_interval_secs": self.settings.auto_scan_interval_secs,
            "scan_timeout_ms": self.settings.scan_timeout_ms,
            "port_scan_concurrency": self.settings.port_scan_concurrency,
            "extended_ports": self.settings.use_extended_ports,
            "auto_block_unknown": self.settings.auto_block_unknown,
            "auto_speed_test_enabled": self.settings.auto_speed_test_enabled,
            "api_enabled": self.settings.api_enabled,
            "api_bind": self.api_bind,
            "api_port": self.settings.api_port,
            "api_key_set": !self.settings.api_key.trim().is_empty(),
            "log_level": self.settings.log_level,
            "hub_url": self.hub_url,
            "hub_sync_secs": self.hub_sync_secs,
            "hub_token_set": self.hub_token_path.exists(),
            "once": self.once,
        })
    }
}

pub fn parse_args<I>(args: I) -> Result<Cli>
where
    I: IntoIterator<Item = String>,
{
    let args: Vec<String> = args.into_iter().collect();
    let mut cli = Cli::default();
    let mut i = 0usize;
    while i < args.len() {
        let raw = &args[i];
        let (key, inline) = match raw.split_once('=') {
            Some((k, v)) if k.starts_with("--") => (k, Some(v.to_string())),
            _ => (raw.as_str(), None),
        };
        match key {
            "-h" | "--help" => cli.help = true,
            "-V" | "--version" => cli.version = true,
            "--once" => cli.once = true,
            "--json" => cli.json = true,
            "--print-config" => cli.print_config = true,
            "--no-api" => cli.no_api = true,
            "--hub-url" => cli.hub_url = Some(next_value(&args, &mut i, inline, key)?),
            "--pairing-code" => cli.pairing_code = Some(next_value(&args, &mut i, inline, key)?),
            "--hub-sync-secs" => {
                let value = next_value(&args, &mut i, inline, key)?;
                cli.hub_sync_secs = Some(
                    value
                        .parse()
                        .with_context(|| format!("Invalid --hub-sync-secs value: {value}"))?,
                );
            }
            "--config-dir" => {
                cli.config_dir = Some(PathBuf::from(next_value(&args, &mut i, inline, key)?));
            }
            "--interface" => cli.interface = Some(next_value(&args, &mut i, inline, key)?),
            "--interval" => {
                let value = next_value(&args, &mut i, inline, key)?;
                cli.interval = Some(
                    value
                        .parse()
                        .with_context(|| format!("Invalid --interval value: {value}"))?,
                );
            }
            "--db" => cli.db = Some(next_value(&args, &mut i, inline, key)?),
            "--api-bind" => {
                let value = next_value(&args, &mut i, inline, key)?;
                cli.api_bind = Some(
                    value
                        .parse()
                        .with_context(|| format!("Invalid --api-bind value: {value}"))?,
                );
            }
            "--api-port" => {
                let value = next_value(&args, &mut i, inline, key)?;
                cli.api_port = Some(
                    value
                        .parse()
                        .with_context(|| format!("Invalid --api-port value: {value}"))?,
                );
            }
            "--api-key" => cli.api_key = Some(next_value(&args, &mut i, inline, key)?),
            "--log-level" => cli.log_level = Some(next_value(&args, &mut i, inline, key)?),
            other => bail!("Unknown argument: {other}\nRun `openfing-agent --help` for usage."),
        }
        i += 1;
    }
    Ok(cli)
}

fn next_value(
    args: &[String],
    index: &mut usize,
    inline: Option<String>,
    option: &str,
) -> Result<String> {
    if let Some(value) = inline {
        return Ok(value);
    }
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| anyhow!("{option} requires a value"))
}

fn env_string(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

fn env_parse<T>(name: &str) -> Result<Option<T>>
where
    T: FromStr,
    T::Err: Display,
{
    match env_string(name) {
        Some(s) => s
            .parse::<T>()
            .map(Some)
            .map_err(|e| anyhow!("Invalid {name} value '{s}': {e}")),
        None => Ok(None),
    }
}

fn env_bool(name: &str) -> Result<Option<bool>> {
    match env_string(name) {
        Some(s) => match s.to_ascii_lowercase().as_str() {
            "1" | "true" | "yes" | "on" => Ok(Some(true)),
            "0" | "false" | "no" | "off" => Ok(Some(false)),
            _ => bail!("Invalid {name} boolean value '{s}'"),
        },
        None => Ok(None),
    }
}

fn default_config_dir() -> PathBuf {
    if let Some(xdg) = env_string("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("openfing-agent");
    }
    if let Some(home) = env_string("HOME") {
        return PathBuf::from(home).join(".config").join("openfing-agent");
    }
    PathBuf::from("/var/lib/openfing-agent")
}

pub fn load(cli: Cli) -> Result<EffectiveConfig> {
    let config_dir = cli
        .config_dir
        .clone()
        .or_else(|| env_string("OPENFING_AGENT_CONFIG_DIR").map(PathBuf::from))
        .unwrap_or_else(default_config_dir);
    std::fs::create_dir_all(&config_dir)
        .with_context(|| format!("Failed to create config directory {}", config_dir.display()))?;

    let meta_path = config_dir.join("agent.json");
    let meta: AgentMeta = if meta_path.exists() {
        std::fs::read_to_string(&meta_path)
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default()
    } else {
        AgentMeta::default()
    };

    let cli_interface = cli
        .interface
        .clone()
        .or_else(|| env_string("OPENFING_AGENT_INTERFACE"));
    let interface = cli_interface.clone().or_else(|| meta.interface.clone());

    let bind_string = cli
        .api_bind
        .map(|ip| ip.to_string())
        .or_else(|| env_string("OPENFING_AGENT_API_BIND"))
        .or_else(|| meta.api_bind.clone());
    let api_bind: IpAddr = match bind_string {
        Some(value) => value
            .parse()
            .with_context(|| format!("Invalid API bind address: {value}"))?,
        None => IpAddr::V4(Ipv4Addr::LOCALHOST),
    };

    let settings_path = settings::settings_path(&config_dir);
    let settings_existed = settings_path.exists();
    let mut app_settings = settings::load_settings(&config_dir);
    if !settings_existed {
        // Agent defaults: continuous monitoring + local API/dashboard enabled.
        app_settings.auto_scan_interval_secs = 60;
        app_settings.api_enabled = true;
        app_settings.api_port = 9821;
        app_settings.scan_timeout_ms = 3000;
    }

    if let Some(interval) = cli
        .interval
        .or(env_parse::<u64>("OPENFING_AGENT_INTERVAL")?)
    {
        app_settings.auto_scan_interval_secs = interval;
    }
    if let Some(port) = cli
        .api_port
        .or(env_parse::<u16>("OPENFING_AGENT_API_PORT")?)
    {
        app_settings.api_port = port;
    }
    if let Some(key) = cli
        .api_key
        .clone()
        .or_else(|| env_string("OPENFING_AGENT_API_KEY"))
    {
        app_settings.api_key = key;
    }
    if let Some(db) = cli.db.clone().or_else(|| env_string("OPENFING_AGENT_DB")) {
        app_settings.db_path = db;
    }
    if let Some(level) = cli
        .log_level
        .clone()
        .or_else(|| env_string("OPENFING_AGENT_LOG_LEVEL"))
    {
        app_settings.log_level = level;
    }
    let no_api = cli.no_api || env_bool("OPENFING_AGENT_NO_API")?.unwrap_or(false);
    if no_api {
        app_settings.api_enabled = false;
    }

    // The headless agent is meant to run continuously; do not leave scanning
    // disabled when an existing settings file had interval 0.
    if app_settings.auto_scan_interval_secs == 0 {
        app_settings.auto_scan_interval_secs = 60;
    }
    let app_settings = app_settings.sanitized();

    if !cli.print_config {
        settings::save_settings(&config_dir, &app_settings)
            .map_err(|e| anyhow!("Failed to save agent settings: {e}"))?;
    }

    let raw_db = app_settings.db_path.trim();
    let db_path = if raw_db.is_empty() {
        config_dir.join("openfing.db")
    } else {
        let configured = PathBuf::from(raw_db);
        if configured.is_absolute() {
            configured
        } else {
            config_dir.join(configured)
        }
    };
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create database directory {}", parent.display()))?;
    }

    let agent_id = load_or_create_agent_id(&config_dir);

    let cli_hub_url = cli
        .hub_url
        .clone()
        .or_else(|| env_string("OPENFING_AGENT_HUB_URL"));
    let hub_url = cli_hub_url
        .clone()
        .or_else(|| meta.hub_url.clone())
        .map(|u| u.trim().trim_end_matches('/').to_string())
        .filter(|u| !u.is_empty());
    let hub_sync_secs = cli
        .hub_sync_secs
        .or(env_parse::<u64>("OPENFING_AGENT_HUB_SYNC_SECS")?)
        .or(meta.hub_sync_secs)
        .unwrap_or(15)
        .clamp(5, 3600);
    let pairing_code = cli
        .pairing_code
        .clone()
        .or_else(|| env_string("OPENFING_AGENT_PAIRING_CODE"))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty());

    if !cli.print_config {
        let meta_to_write = AgentMeta {
            interface: interface.clone(),
            api_bind: Some(api_bind.to_string()),
            hub_url: hub_url.clone(),
            hub_sync_secs: Some(hub_sync_secs),
        };
        if let Ok(content) = serde_json::to_string_pretty(&meta_to_write) {
            let _ = std::fs::write(&meta_path, format!("{content}\n"));
        }
    }

    let hub_token_path = config_dir.join("hub-token");
    Ok(EffectiveConfig {
        config_dir,
        settings: app_settings,
        settings_path,
        meta_path,
        interface,
        api_bind,
        db_path,
        agent_id,
        once: cli.once,
        json: cli.json,
        print_config: cli.print_config,
        hub_url,
        hub_sync_secs,
        hub_token_path,
        pairing_code,
    })
}

fn load_or_create_agent_id(config_dir: &Path) -> String {
    let path = config_dir.join("agent-id");
    if let Ok(content) = std::fs::read_to_string(&path) {
        let id = content.trim();
        if id.len() >= 6
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return id.to_string();
        }
    }
    let id = generate_agent_id(config_dir);
    let _ = std::fs::write(&path, format!("{id}\n"));
    id
}

fn generate_agent_id(config_dir: &Path) -> String {
    let mut hasher = DefaultHasher::new();
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
        .hash(&mut hasher);
    std::process::id().hash(&mut hasher);
    config_dir.hash(&mut hasher);
    if let Ok(hostname) = std::fs::read_to_string("/etc/hostname") {
        hostname.trim().hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

/// Resolve a user-supplied interface name/IP (or auto-select the first active
/// non-loopback interface) into a concrete `NetworkInterface`.
pub fn resolve_interface(selector: Option<&str>) -> Result<NetworkInterface> {
    let interfaces =
        platform::get_interfaces().context("Failed to enumerate network interfaces")?;
    if interfaces.is_empty() {
        bail!("No usable network interfaces found");
    }
    if let Some(selector) = selector {
        let selector = selector.trim();
        interfaces
            .iter()
            .find(|i| i.name == selector || i.ip.to_string() == selector)
            .cloned()
            .ok_or_else(|| {
                anyhow!(
                    "Interface '{}' not found. Available: {}",
                    selector,
                    interfaces
                        .iter()
                        .map(|i| format!("{} ({})", i.name, i.ip))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            })
    } else {
        interfaces
            .iter()
            .find(|i| !i.is_loopback && i.is_up)
            .cloned()
            .context("No active non-loopback network interface found")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cli_options() {
        let cli = parse_args([
            "--interface".to_string(),
            "eth0".to_string(),
            "--interval=120".to_string(),
            "--api-port".to_string(),
            "9900".to_string(),
            "--no-api".to_string(),
            "--once".to_string(),
        ])
        .unwrap();
        assert_eq!(cli.interface.as_deref(), Some("eth0"));
        assert_eq!(cli.interval, Some(120));
        assert_eq!(cli.api_port, Some(9900));
        assert!(cli.no_api);
        assert!(cli.once);
    }

    #[test]
    fn rejects_unknown_options() {
        let err = parse_args(["--nope".to_string()]).unwrap_err().to_string();
        assert!(err.contains("Unknown argument"));
    }
}

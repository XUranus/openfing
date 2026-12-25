//! CLI, environment and persisted configuration for `openfing-hub`.

use anyhow::{anyhow, bail, Context, Result};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr};
use std::path::{Path, PathBuf};
use std::str::FromStr;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub const HELP: &str = r#"OpenFing Hub — self-hosted agent sync and remote control server

USAGE:
    openfing-hub [OPTIONS]

OPTIONS:
    --config-dir <DIR>      Config/state directory
                            [env: OPENFING_HUB_CONFIG_DIR]
                            [default: $XDG_CONFIG_HOME/openfing-hub or ~/.config/openfing-hub]
    --bind <ADDR>           Listen address (default 127.0.0.1)
                            [env: OPENFING_HUB_BIND]
    --port <PORT>           Listen port (default 8787)
                            [env: OPENFING_HUB_PORT]
    --admin-token <TOKEN>   Admin API/dashboard token (generated if omitted on first start)
                            [env: OPENFING_HUB_ADMIN_TOKEN]
    --db <PATH>             SQLite database path, relative to config-dir unless absolute
                            [env: OPENFING_HUB_DB]
    --tls-cert <PEM>        TLS certificate chain (enables HTTPS together with --tls-key)
                            [env: OPENFING_HUB_TLS_CERT]
    --tls-key <PEM>         TLS private key
                            [env: OPENFING_HUB_TLS_KEY]
    --webhook-url <URL>     POST alerts (new events, agent online/offline) to this URL
                            [env: OPENFING_HUB_WEBHOOK_URL]
    --offline-after-secs <N> Mark agents offline after N seconds without sync (default 120)
                            [env: OPENFING_HUB_OFFLINE_AFTER_SECS]
    --print-config          Print effective configuration (token redacted) and exit
    -h, --help              Show this help
    -V, --version           Show version
"#;

#[derive(Debug, Default)]
pub struct Cli {
    pub help: bool,
    pub version: bool,
    pub config_dir: Option<PathBuf>,
    pub bind: Option<IpAddr>,
    pub port: Option<u16>,
    pub admin_token: Option<String>,
    pub db: Option<String>,
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
    pub webhook_url: Option<String>,
    pub offline_after_secs: Option<u64>,
    pub print_config: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
struct HubFile {
    bind: String,
    port: u16,
    db_path: String,
    admin_token: String,
    tls_cert: Option<String>,
    tls_key: Option<String>,
    webhook_url: Option<String>,
    offline_after_secs: u64,
    pairing_ttl_secs: u64,
}

impl Default for HubFile {
    fn default() -> Self {
        Self {
            bind: "127.0.0.1".to_string(),
            port: 8787,
            db_path: "openfing-hub.db".to_string(),
            admin_token: String::new(),
            tls_cert: None,
            tls_key: None,
            webhook_url: None,
            offline_after_secs: 120,
            pairing_ttl_secs: 900,
        }
    }
}

#[derive(Clone)]
pub struct EffectiveConfig {
    pub config_dir: PathBuf,
    pub config_path: PathBuf,
    pub bind: IpAddr,
    pub port: u16,
    pub db_path: PathBuf,
    pub admin_token: String,
    pub tls_cert: Option<PathBuf>,
    pub tls_key: Option<PathBuf>,
    pub webhook_url: Option<String>,
    pub offline_after_secs: u64,
    pub pairing_ttl_secs: u64,
    pub print_config: bool,
}

impl EffectiveConfig {
    pub fn public_url(&self, https: bool) -> String {
        let scheme = if https { "https" } else { "http" };
        let host = if self.bind.is_unspecified() {
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        } else {
            self.bind
        };
        if host.is_ipv6() {
            format!("{scheme}://[{host}]:{}", self.port)
        } else {
            format!("{scheme}://{host}:{}", self.port)
        }
    }

    pub fn printable(&self) -> serde_json::Value {
        serde_json::json!({
            "name": "OpenFing Hub",
            "version": VERSION,
            "config_dir": self.config_dir,
            "config_path": self.config_path,
            "bind": self.bind,
            "port": self.port,
            "db_path": self.db_path,
            "admin_token_set": !self.admin_token.is_empty(),
            "tls_enabled": self.tls_cert.is_some() && self.tls_key.is_some(),
            "tls_cert": self.tls_cert,
            "tls_key": self.tls_key,
            "webhook_configured": self.webhook_url.is_some(),
            "offline_after_secs": self.offline_after_secs,
            "pairing_ttl_secs": self.pairing_ttl_secs,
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
            "--print-config" => cli.print_config = true,
            "--config-dir" => {
                cli.config_dir = Some(PathBuf::from(next_value(&args, &mut i, inline, key)?));
            }
            "--bind" => {
                let v = next_value(&args, &mut i, inline, key)?;
                cli.bind = Some(
                    v.parse()
                        .with_context(|| format!("Invalid --bind value: {v}"))?,
                );
            }
            "--port" => {
                let v = next_value(&args, &mut i, inline, key)?;
                cli.port = Some(
                    v.parse()
                        .with_context(|| format!("Invalid --port value: {v}"))?,
                );
            }
            "--admin-token" => {
                cli.admin_token = Some(next_value(&args, &mut i, inline, key)?);
            }
            "--db" => cli.db = Some(next_value(&args, &mut i, inline, key)?),
            "--tls-cert" => {
                cli.tls_cert = Some(PathBuf::from(next_value(&args, &mut i, inline, key)?));
            }
            "--tls-key" => {
                cli.tls_key = Some(PathBuf::from(next_value(&args, &mut i, inline, key)?));
            }
            "--webhook-url" => {
                cli.webhook_url = Some(next_value(&args, &mut i, inline, key)?);
            }
            "--offline-after-secs" => {
                let v = next_value(&args, &mut i, inline, key)?;
                cli.offline_after_secs = Some(
                    v.parse()
                        .with_context(|| format!("Invalid --offline-after-secs value: {v}"))?,
                );
            }
            other => bail!("Unknown argument: {other}\nRun `openfing-hub --help` for usage."),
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
    T::Err: std::fmt::Display,
{
    match env_string(name) {
        Some(s) => s
            .parse::<T>()
            .map(Some)
            .map_err(|e| anyhow!("Invalid {name} value '{s}': {e}")),
        None => Ok(None),
    }
}

fn default_config_dir() -> PathBuf {
    if let Some(xdg) = env_string("XDG_CONFIG_HOME") {
        return PathBuf::from(xdg).join("openfing-hub");
    }
    if let Some(home) = env_string("HOME") {
        return PathBuf::from(home).join(".config").join("openfing-hub");
    }
    PathBuf::from("/var/lib/openfing-hub")
}

pub fn generate_token(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

pub fn save_hub_config(path: &Path, cfg: &EffectiveConfig) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = HubFile {
        bind: cfg.bind.to_string(),
        port: cfg.port,
        db_path: cfg.db_path.to_string_lossy().to_string(),
        admin_token: cfg.admin_token.clone(),
        tls_cert: cfg
            .tls_cert
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        tls_key: cfg
            .tls_key
            .as_ref()
            .map(|p| p.to_string_lossy().to_string()),
        webhook_url: cfg.webhook_url.clone(),
        offline_after_secs: cfg.offline_after_secs,
        pairing_ttl_secs: cfg.pairing_ttl_secs,
    };
    let json = serde_json::to_string_pretty(&file)?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, json)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
    }
    std::fs::rename(&tmp, path)?;
    Ok(())
}

pub fn load(cli: Cli) -> Result<EffectiveConfig> {
    let config_dir = cli
        .config_dir
        .clone()
        .or_else(|| env_string("OPENFING_HUB_CONFIG_DIR").map(PathBuf::from))
        .unwrap_or_else(default_config_dir);
    std::fs::create_dir_all(&config_dir)
        .with_context(|| format!("Failed to create config directory {}", config_dir.display()))?;
    let config_path = config_dir.join("hub.json");

    let mut file: HubFile = if config_path.exists() {
        std::fs::read_to_string(&config_path)
            .ok()
            .and_then(|content| serde_json::from_str(&content).ok())
            .unwrap_or_default()
    } else {
        HubFile::default()
    };
    if file.port == 0 {
        file.port = 8787;
    }
    if file.pairing_ttl_secs == 0 {
        file.pairing_ttl_secs = 900;
    }
    if file.offline_after_secs == 0 {
        file.offline_after_secs = 120;
    }

    let bind_str = cli
        .bind
        .map(|ip| ip.to_string())
        .or_else(|| env_string("OPENFING_HUB_BIND"))
        .unwrap_or_else(|| file.bind.clone());
    let bind: IpAddr = bind_str
        .parse()
        .with_context(|| format!("Invalid hub bind address: {bind_str}"))?;

    let port = cli
        .port
        .or(env_parse::<u16>("OPENFING_HUB_PORT")?)
        .unwrap_or(file.port);
    if port == 0 {
        bail!("Hub port must be between 1 and 65535");
    }

    let mut admin_token = file.admin_token.trim().to_string();
    if admin_token.is_empty() {
        admin_token = generate_token(32);
    }
    if let Some(token) = cli
        .admin_token
        .clone()
        .or_else(|| env_string("OPENFING_HUB_ADMIN_TOKEN"))
    {
        if token.trim().len() < 8 {
            bail!("Admin token must be at least 8 characters");
        }
        admin_token = token.trim().to_string();
    }

    if let Some(db) = cli.db.clone().or_else(|| env_string("OPENFING_HUB_DB")) {
        file.db_path = db;
    }
    if let Some(cert) = cli
        .tls_cert
        .clone()
        .or_else(|| env_string("OPENFING_HUB_TLS_CERT").map(PathBuf::from))
    {
        file.tls_cert = Some(cert.to_string_lossy().to_string());
    }
    if let Some(key) = cli
        .tls_key
        .clone()
        .or_else(|| env_string("OPENFING_HUB_TLS_KEY").map(PathBuf::from))
    {
        file.tls_key = Some(key.to_string_lossy().to_string());
    }
    if let Some(url) = cli
        .webhook_url
        .clone()
        .or_else(|| env_string("OPENFING_HUB_WEBHOOK_URL"))
    {
        let url = url.trim().to_string();
        if url.is_empty() {
            file.webhook_url = None;
        } else {
            if !(url.starts_with("http://") || url.starts_with("https://")) {
                bail!("Webhook URL must start with http:// or https://");
            }
            file.webhook_url = Some(url);
        }
    }
    let offline_after_secs = cli
        .offline_after_secs
        .or(env_parse::<u64>("OPENFING_HUB_OFFLINE_AFTER_SECS")?)
        .unwrap_or(file.offline_after_secs)
        .clamp(10, 3600);

    let tls_cert = file
        .tls_cert
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    let tls_key = file
        .tls_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);
    if tls_cert.is_some() != tls_key.is_some() {
        bail!("--tls-cert and --tls-key must be provided together");
    }
    if let Some(cert) = &tls_cert {
        if !cert.exists() {
            bail!("TLS certificate file not found: {}", cert.display());
        }
    }
    if let Some(key) = &tls_key {
        if !key.exists() {
            bail!("TLS private key file not found: {}", key.display());
        }
    }

    let raw_db = file.db_path.trim();
    let db_path = if raw_db.is_empty() {
        config_dir.join("openfing-hub.db")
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
            .with_context(|| format!("Failed to create database dir {}", parent.display()))?;
    }

    let effective = EffectiveConfig {
        config_dir,
        config_path,
        bind,
        port,
        db_path,
        admin_token,
        tls_cert,
        tls_key,
        webhook_url: file
            .webhook_url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        offline_after_secs,
        pairing_ttl_secs: file.pairing_ttl_secs.clamp(60, 86_400),
        print_config: cli.print_config,
    };
    if !cli.print_config {
        save_hub_config(&effective.config_path, &effective)?;
    }
    Ok(effective)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_options() {
        let cli = parse_args([
            "--bind".to_string(),
            "0.0.0.0".to_string(),
            "--port=9000".to_string(),
            "--print-config".to_string(),
        ])
        .unwrap();
        assert_eq!(cli.bind, Some(IpAddr::V4(Ipv4Addr::UNSPECIFIED)));
        assert_eq!(cli.port, Some(9000));
        assert!(cli.print_config);
    }

    #[test]
    fn tokens_are_random_hex() {
        let a = generate_token(32);
        let b = generate_token(32);
        assert_eq!(a.len(), 64);
        assert_ne!(a, b);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    }
}

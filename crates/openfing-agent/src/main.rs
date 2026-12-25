//! OpenFing Agent — headless network discovery and monitoring daemon.

mod config;
mod hub;

use anyhow::Result;
use config::{resolve_interface, EffectiveConfig, VERSION};
use openfing_core::api::{self, ApiConfig};
use openfing_core::model::{Device, DeviceStatus, NetworkInterface};
use openfing_core::monitor;
use openfing_core::scanner::agent::{AgentAdvertiser, AGENT_IDENTITY_PATH};
use openfing_core::state::{self, ScannerState};
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};
use tracing::{error, info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("openfing-agent: error: {err:#}");
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let cli = config::parse_args(std::env::args().skip(1))?;
    if cli.help {
        print!("{}", config::HELP);
        return Ok(());
    }
    if cli.version {
        println!("openfing-agent {VERSION}");
        return Ok(());
    }

    let cfg = config::load(cli)?;
    if cfg.print_config {
        println!("{}", serde_json::to_string_pretty(&cfg.printable())?);
        return Ok(());
    }

    init_logging(&cfg.settings.log_level);

    if cfg.once {
        run_once(&cfg).await
    } else {
        run_daemon(cfg).await
    }
}

fn init_logging(level: &str) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_writer(std::io::stderr)
        .try_init();
}

async fn run_once(cfg: &EffectiveConfig) -> Result<()> {
    let iface = resolve_interface(cfg.interface.as_deref())?;
    info!("Running single scan on {} ({})", iface.name, iface.ip);
    let state = ScannerState::new_with_config_dir(&cfg.db_path_string(), &cfg.config_dir);
    let devices = state::scan_network_inner(iface.clone(), &state)
        .await
        .map_err(anyhow::Error::msg)?;
    state::clear_progress(&state);

    if cfg.json {
        println!("{}", serde_json::to_string_pretty(&devices)?);
    } else {
        print_scan_summary(&iface, &devices);
    }
    Ok(())
}

fn print_scan_summary(iface: &NetworkInterface, devices: &[Device]) {
    let online = devices
        .iter()
        .filter(|d| d.status == DeviceStatus::Online)
        .count();
    println!("OpenFing Agent {}", VERSION);
    println!("Interface: {} ({})", iface.name, iface.ip);
    println!("Devices: {} ({} online)", devices.len(), online);
    if devices.is_empty() {
        return;
    }
    println!(
        "{:<16} {:<18} {:<26} {:<28} {:<14} PORTS",
        "IP", "MAC", "VENDOR", "HOSTNAME", "TYPE"
    );
    let mut sorted: Vec<&Device> = devices.iter().collect();
    sorted.sort_by_key(|d| d.ip);
    for device in sorted {
        let mac = device
            .mac
            .as_ref()
            .map(|m| m.to_string())
            .unwrap_or_else(|| "-".to_string());
        let vendor = device.vendor.as_deref().unwrap_or("-");
        let hostname = device
            .custom_name
            .as_deref()
            .or(device.hostname.as_deref())
            .or(device.device_model.as_deref())
            .unwrap_or("-");
        println!(
            "{:<16} {:<18} {:<26} {:<28} {:<14} {}",
            device.ip,
            mac,
            vendor,
            hostname,
            format!("{:?}", device.device_type),
            device.open_ports.len()
        );
    }
}

async fn run_daemon(cfg: EffectiveConfig) -> Result<()> {
    let daemon_iface = if cfg.interface.is_some() {
        // Validate an explicitly configured interface at startup.
        let iface = resolve_interface(cfg.interface.as_deref())?;
        info!("Configured interface: {} ({})", iface.name, iface.ip);
        Some(iface)
    } else if let Ok(iface) = resolve_interface(None) {
        info!("Auto-selected interface: {} ({})", iface.name, iface.ip);
        Some(iface)
    } else {
        None
    };

    let state = ScannerState::new_with_config_dir(&cfg.db_path_string(), &cfg.config_dir);
    let api_enabled = cfg.api_enabled();
    let api_key = cfg.api_key();
    if api_enabled && !cfg.api_bind.is_loopback() && api_key.is_none() {
        warn!(
            "API/dashboard is bound to {} without an API key; use --api-key or restrict the bind address",
            cfg.api_bind
        );
    }

    let mut api_handle = if api_enabled {
        let api_cfg = ApiConfig {
            bind: cfg.api_bind,
            port: cfg.settings.api_port,
            api_key: api_key.clone(),
            agent_id: Some(cfg.agent_id.clone()),
            interface: cfg.interface.clone(),
        };
        let scanner = state.clone();
        Some(tokio::spawn(async move {
            if let Err(e) = api::start_api_server(scanner, api_cfg).await {
                error!("REST API server failed: {e:#}");
            }
        }))
    } else {
        None
    };

    // Advertise the agent via mDNS so LAN scanners (including Android) can
    // discover it and consume its public identity endpoint.
    let _advertiser = if api_enabled {
        daemon_iface.as_ref().and_then(|iface| {
            let hostname = local_hostname();
            let host_label = sanitize_dns_label(&hostname);
            let host_name = format!("{host_label}.local.");
            let instance = format!(
                "openfing-agent-{}",
                cfg.agent_id.chars().take(12).collect::<String>()
            );
            let mut props = HashMap::new();
            props.insert("agent_id".to_string(), cfg.agent_id.clone());
            props.insert("version".to_string(), VERSION.to_string());
            props.insert("name".to_string(), "OpenFing Agent".to_string());
            props.insert(
                "platform".to_string(),
                format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
            );
            props.insert("interface".to_string(), iface.name.clone());
            props.insert("api_port".to_string(), cfg.settings.api_port.to_string());
            props.insert("path".to_string(), AGENT_IDENTITY_PATH.to_string());
            match AgentAdvertiser::start(
                &instance,
                &host_name,
                iface.ip,
                cfg.settings.api_port,
                props,
            ) {
                Ok(advertiser) => {
                    info!(
                        "mDNS advertisement: {}._openfing-agent._tcp.local. ({}:{})",
                        instance, iface.ip, cfg.settings.api_port
                    );
                    Some(advertiser)
                }
                Err(e) => {
                    warn!("mDNS advertisement failed: {e:#}");
                    None
                }
            }
        })
    } else {
        None
    };

    let mut monitor_handle = tokio::spawn(monitor::run_with_interface(
        state.clone(),
        cfg.interface.clone(),
    ));
    let mut hub_handle = if cfg.hub_url.is_some() {
        Some(hub::spawn(state.clone(), cfg.clone()))
    } else {
        None
    };

    info!("OpenFing Agent {} started", VERSION);
    info!("Agent ID: {}", cfg.agent_id);
    info!("Config: {}", cfg.settings_path.display());
    info!("Database: {}", cfg.db_path.display());
    info!(
        "Interface: {} | Scan interval: {}s",
        cfg.interface.as_deref().unwrap_or("auto"),
        cfg.settings.auto_scan_interval_secs
    );
    if api_enabled {
        let port = cfg.settings.api_port;
        let host = display_host(cfg.api_bind);
        info!("Dashboard: http://{host}:{port}/");
        info!("REST API:  http://{host}:{port}/api/v1");
        if api_key.is_some() {
            info!("API key authentication: enabled (X-API-Key)");
        }
    } else {
        info!("Local REST API/dashboard: disabled");
    }

    let permissions = state::check_scan_permissions();
    if permissions.has_permission {
        info!("Raw socket access: available");
    } else {
        warn!(
            "Raw socket access: limited — using rootless probes (grant CAP_NET_RAW/CAP_NET_ADMIN for full ARP scanning)"
        );
    }

    let unexpected_exit = tokio::select! {
        _ = wait_for_shutdown() => None,
        result = &mut monitor_handle => Some(result),
    };

    monitor_handle.abort();
    if let Some(handle) = api_handle.take() {
        handle.abort();
    }
    if let Some(handle) = hub_handle.take() {
        handle.abort();
    }
    match unexpected_exit {
        Some(Ok(())) => warn!("Monitor loop exited unexpectedly"),
        Some(Err(e)) => error!("Monitor task stopped: {e}"),
        None => info!("Shutdown signal received, stopping OpenFing Agent"),
    }
    Ok(())
}

fn display_host(bind: IpAddr) -> String {
    let ip = if bind.is_unspecified() {
        IpAddr::V4(Ipv4Addr::LOCALHOST)
    } else {
        bind
    };
    if ip.is_ipv6() {
        format!("[{ip}]")
    } else {
        ip.to_string()
    }
}

fn local_hostname() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            std::env::var("HOSTNAME")
                .ok()
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| "openfing-agent".to_string())
}

fn sanitize_dns_label(name: &str) -> String {
    let mut label: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    while label.starts_with('-') {
        label.remove(0);
    }
    while label.ends_with('-') {
        label.pop();
    }
    if label.is_empty() {
        label = "openfing-agent".to_string();
    }
    label.truncate(63);
    label
}

async fn wait_for_shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut terminate = signal(SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = async {
                match terminate.as_mut() {
                    Some(signal) => { signal.recv().await; }
                    None => std::future::pending::<()>().await,
                }
            } => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

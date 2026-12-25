//! OpenFing Hub — self-hosted multi-agent sync and remote control server.

mod alerts;
mod api;
mod config;
mod db;
mod error;

use alerts::AlertService;
use anyhow::{anyhow, Context, Result};
use axum_server::tls_rustls::RustlsConfig;
use config::VERSION;
use db::HubDb;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    if let Err(err) = run().await {
        eprintln!("openfing-hub: error: {err:#}");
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
        println!("openfing-hub {VERSION}");
        return Ok(());
    }
    let cfg = config::load(cli)?;
    if cfg.print_config {
        println!("{}", serde_json::to_string_pretty(&cfg.printable())?);
        return Ok(());
    }

    init_logging();
    let db = HubDb::open(&cfg.db_path)?;
    let alerts = AlertService::new(cfg.webhook_url.clone());
    if alerts.enabled() {
        info!("Webhook alerts enabled");
    }
    let state = api::HubState::new(
        db,
        &cfg.admin_token,
        cfg.pairing_ttl_secs,
        alerts,
        cfg.offline_after_secs,
    );
    spawn_offline_monitor(state.clone());
    let app = api::router(state);
    let addr = SocketAddr::new(cfg.bind, cfg.port);

    info!("OpenFing Hub {} starting", VERSION);
    info!("Config: {}", cfg.config_path.display());
    info!("Database: {}", cfg.db_path.display());
    if cfg.admin_token.len() < 16 {
        warn!("Admin token is short; prefer a generated token or at least 32 random characters");
    }

    if let (Some(cert), Some(key)) = (cfg.tls_cert.as_ref(), cfg.tls_key.as_ref()) {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let tls = RustlsConfig::from_pem_file(cert, key)
            .await
            .with_context(|| {
                format!(
                    "Failed to load TLS cert/key ({}, {})",
                    cert.display(),
                    key.display()
                )
            })?;
        info!("Dashboard: {}/", cfg.public_url(true));
        info!("API: {}/api/v1", cfg.public_url(true));
        let server = axum_server::from_tcp_rustls(
            std::net::TcpListener::bind(addr).with_context(|| format!("Failed to bind {addr}"))?,
            tls,
        )
        .serve(app.into_make_service());
        tokio::pin!(server);
        tokio::select! {
            result = &mut server => result.map_err(|e| anyhow!("Hub TLS server error: {e}"))?,
            _ = wait_for_shutdown() => info!("Shutdown signal received"),
        }
    } else {
        info!("Dashboard: {}/", cfg.public_url(false));
        info!("API: {}/api/v1", cfg.public_url(false));
        if !cfg.bind.is_loopback() && cfg.bind != IpAddr::V4(Ipv4Addr::UNSPECIFIED) {
            warn!("Hub is listening on a non-loopback address without TLS; use a TLS reverse proxy or --tls-cert/--tls-key");
        }
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .with_context(|| format!("Failed to bind {addr}"))?;
        axum::serve(listener, app)
            .with_graceful_shutdown(wait_for_shutdown())
            .await
            .map_err(|e| anyhow!("Hub HTTP server error: {e}"))?;
        info!("Shutdown complete");
    }
    Ok(())
}

fn spawn_offline_monitor(state: api::HubState) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(20)).await;
            match state.db.mark_stale_agents_offline(state.offline_after_secs) {
                Ok(agents) => {
                    for agent in agents {
                        warn!(
                            "Agent {} ({}) went offline",
                            agent.name,
                            agent.site.as_deref().unwrap_or("default")
                        );
                        state.alerts.agent_offline(&agent).await;
                    }
                }
                Err(e) => warn!("Offline monitor check failed: {e}"),
            }
        }
    });
}

fn init_logging() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .with_writer(std::io::stderr)
        .try_init();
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

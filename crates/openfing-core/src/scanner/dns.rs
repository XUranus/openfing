use anyhow::Result;
use std::net::IpAddr;
use tokio::sync::OnceCell;
use trust_dns_resolver::TokioAsyncResolver;
use tracing::debug;

/// Cached DNS resolver — created once, reused for all lookups
static RESOLVER: OnceCell<TokioAsyncResolver> = OnceCell::const_new();

async fn get_resolver() -> Result<&'static TokioAsyncResolver> {
    RESOLVER
        .get_or_try_init(|| async { TokioAsyncResolver::tokio_from_system_conf() })
        .await
        .map_err(|e| anyhow::anyhow!("Failed to create DNS resolver: {}", e))
}

/// Perform a reverse DNS lookup (IP → hostname)
pub async fn reverse_lookup(ip: IpAddr) -> Result<String> {
    let resolver = get_resolver().await?;
    let response = resolver.reverse_lookup(ip).await?;

    let hostname = response
        .iter()
        .next()
        .map(|name| name.to_string().trim_end_matches('.').to_string())
        .ok_or_else(|| anyhow::anyhow!("No PTR record found"))?;

    debug!("Reverse DNS: {} → {}", ip, hostname);
    Ok(hostname)
}

/// Forward DNS lookup (hostname → IP)
pub async fn forward_lookup(hostname: &str) -> Result<Vec<IpAddr>> {
    let resolver = get_resolver().await?;
    let response = resolver.lookup_ip(hostname).await?;

    let ips: Vec<IpAddr> = response.iter().collect();
    debug!("Forward DNS: {} → {:?}", hostname, ips);
    Ok(ips)
}

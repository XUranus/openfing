use anyhow::Result;
use std::net::IpAddr;
use trust_dns_resolver::TokioAsyncResolver;
use tracing::debug;

/// Perform a reverse DNS lookup (IP → hostname)
pub async fn reverse_lookup(ip: IpAddr) -> Result<String> {
    let resolver = TokioAsyncResolver::tokio_from_system_conf()?;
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
    let resolver = TokioAsyncResolver::tokio_from_system_conf()?;
    let response = resolver.lookup_ip(hostname).await?;

    let ips: Vec<IpAddr> = response.iter().collect();
    debug!("Forward DNS: {} → {:?}", hostname, ips);
    Ok(ips)
}

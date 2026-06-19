use crate::model::NetworkInterface;
use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr};
use surge_ping::{Client, Config as PingConfig};
use tracing::{debug, info};

const PING_TIMEOUT_MS: u64 = 1500;
const PING_COUNT: u32 = 2;

/// Ping a single host, return RTT in milliseconds
pub async fn ping(host: IpAddr) -> Result<f64> {
    let client = Client::new(&PingConfig::default())?;
    let mut pinger = client.pinger(host, surge_ping::PingIdentifier(0)).await;
    pinger.timeout(std::time::Duration::from_millis(PING_TIMEOUT_MS));

    let mut total_rtt = 0.0;
    let mut received = 0;

    for i in 0..PING_COUNT {
        match pinger.ping(surge_ping::PingSequence(i as u16), &[]).await {
            Ok((_packet, rtt)) => {
                total_rtt += rtt.as_secs_f64() * 1000.0;
                received += 1;
            }
            Err(e) => {
                debug!("Ping to {} failed: {}", host, e);
            }
        }
    }

    if received == 0 {
        anyhow::bail!("Host {} unreachable", host);
    }

    Ok(total_rtt / received as f64)
}

/// ICMP ping sweep across the subnet
pub async fn ping_sweep(iface: &NetworkInterface) -> Result<Vec<(IpAddr, f64)>> {
    let (network_ip, prefix_len) = match (iface.ip, iface.netmask) {
        (IpAddr::V4(ip), IpAddr::V4(mask)) => {
            let net = Ipv4Addr::from(u32::from(ip) & u32::from(mask));
            (net, u32::from(mask).count_ones())
        }
        _ => anyhow::bail!("IPv4 required for ping sweep"),
    };

    let host_count = 2u32.pow(32 - prefix_len) - 2;
    if host_count > 65536 {
        anyhow::bail!("Subnet too large for ping sweep");
    }

    info!("Starting ICMP ping sweep on {}/{}", network_ip, prefix_len);

    let net_u32 = u32::from(network_ip);
    let iface_ip = match iface.ip {
        IpAddr::V4(ip) => ip,
        _ => anyhow::bail!("IPv4 required"),
    };

    let mut results = Vec::new();

    // Ping all hosts concurrently with a semaphore limit
    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(100));
    let mut handles = Vec::new();

    for i in 1..=host_count {
        let target = IpAddr::V4(Ipv4Addr::from(net_u32 + i));
        if target == iface_ip {
            continue;
        }

        let sem = sem.clone();
        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await?;
            let result = ping(target).await.ok().map(|rtt| (target, rtt));
            Ok::<_, anyhow::Error>(result)
        });
        handles.push(handle);
    }

    for handle in handles {
        match handle.await {
            Ok(Ok(Some(entry))) => {
                debug!("Ping reply: {} ({}ms)", entry.0, entry.1);
                results.push(entry);
            }
            Ok(Ok(None)) => {}
            Ok(Err(e)) => tracing::warn!("Ping task error: {}", e),
            Err(e) => tracing::warn!("Ping task panicked: {}", e),
        }
    }

    info!("ICMP sweep complete: {} hosts responded", results.len());
    Ok(results)
}

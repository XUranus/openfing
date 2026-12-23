use crate::model::NetworkInterface;
use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr};
use surge_ping::{Client, Config as PingConfig};
use tracing::{debug, info};

const PING_TIMEOUT_MS: u64 = 1500;
const PING_COUNT: u32 = 2;

/// Ping a single host, return RTT in milliseconds
pub async fn ping(host: IpAddr) -> Result<f64> {
    let (rtt, _ttl) = ping_with_ttl(host).await?;
    Ok(rtt)
}

/// Ping a single host, return (RTT in ms, TTL from reply)
pub async fn ping_with_ttl(host: IpAddr) -> Result<(f64, u8)> {
    ping_with_ttl_and_timeout(host, PING_TIMEOUT_MS).await
}

/// Ping a single host with custom timeout, return (RTT in ms, TTL from reply)
async fn ping_with_ttl_and_timeout(host: IpAddr, timeout_ms: u64) -> Result<(f64, u8)> {
    let client = Client::new(&PingConfig::default())?;
    let mut pinger = client.pinger(host, surge_ping::PingIdentifier(0)).await;
    pinger.timeout(std::time::Duration::from_millis(timeout_ms));

    let mut total_rtt = 0.0;
    let mut received = 0;
    let mut last_ttl: u8 = 0;

    for i in 0..PING_COUNT {
        match pinger.ping(surge_ping::PingSequence(i as u16), &[]).await {
            Ok((packet, rtt)) => {
                total_rtt += rtt.as_secs_f64() * 1000.0;
                received += 1;
                if let surge_ping::IcmpPacket::V4(ref v4) = packet {
                    last_ttl = v4.get_ttl().unwrap_or(0);
                }
            }
            Err(e) => {
                debug!("Ping to {} failed: {}", host, e);
            }
        }
    }

    if received == 0 {
        anyhow::bail!("Host {} unreachable", host);
    }

    Ok((total_rtt / received as f64, last_ttl))
}

/// Guess OS from TTL value
pub fn guess_os_from_ttl(ttl: u8) -> Option<String> {
    match ttl {
        // Windows default TTL
        120..=128 => Some("Windows".to_string()),
        // Linux/macOS/Android default TTL
        56..=64 => Some("Linux/macOS".to_string()),
        // Cisco/Network devices
        248..=255 => Some("Network Device".to_string()),
        // Solaris/AIX
        240..=247 => Some("Unix/Solaris".to_string()),
        // Too low or too high, not useful
        _ => None,
    }
}

/// ICMP ping sweep across the subnet with configurable timeout, returns (ip, rtt, ttl)
pub async fn ping_sweep_with_timeout(iface: &NetworkInterface, timeout_ms: u64) -> Result<Vec<(IpAddr, f64, u8)>> {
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

    info!("Starting ICMP ping sweep on {}/{} (timeout={}ms)", network_ip, prefix_len, timeout_ms);

    let net_u32 = u32::from(network_ip);
    let iface_ip = match iface.ip {
        IpAddr::V4(ip) => ip,
        _ => anyhow::bail!("IPv4 required"),
    };

    let mut results = Vec::new();

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(100));
    let mut handles: Vec<tokio::task::JoinHandle<Result<Option<(IpAddr, f64, u8)>>>> = Vec::new();

    for i in 1..=host_count {
        let target = IpAddr::V4(Ipv4Addr::from(net_u32 + i));
        if target == iface_ip {
            continue;
        }

        let sem = sem.clone();
        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await.map_err(|e| anyhow::anyhow!("Semaphore closed: {}", e))?;
            match ping_with_ttl_and_timeout(target, timeout_ms).await {
                Ok((rtt, ttl)) => Ok::<Option<(IpAddr, f64, u8)>, anyhow::Error>(Some((target, rtt, ttl))),
                Err(_) => Ok::<Option<(IpAddr, f64, u8)>, anyhow::Error>(None),
            }
        });
        handles.push(handle);
    }

    for handle in handles {
        match handle.await {
            Ok(Ok(Some(entry))) => {
                debug!("Ping reply: {} ({}ms, ttl={})", entry.0, entry.1, entry.2);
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

/// ICMP ping sweep across the subnet (default timeout)
pub async fn ping_sweep(iface: &NetworkInterface) -> Result<Vec<(IpAddr, f64, u8)>> {
    ping_sweep_with_timeout(iface, PING_TIMEOUT_MS).await
}

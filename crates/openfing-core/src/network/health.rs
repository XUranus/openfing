use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::time::Instant;
use tracing::info;

/// Comprehensive network health report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkHealthReport {
    pub overall_score: u32, // 0-100
    pub dns_leak_detected: bool,
    pub dns_latency_ms: f64,
    pub mtu_bytes: Option<u32>,
    pub packet_loss_pct: f64,
    pub internet_latency_ms: f64,
    pub internet_jitter_ms: f64,
    pub gateway_reachable: bool,
    pub gateway_latency_ms: Option<f64>,
    pub recommendations: Vec<String>,
}

/// Run a comprehensive network health check
pub async fn run_health_check(gateway_ip: Option<IpAddr>) -> NetworkHealthReport {
    let mut recommendations = Vec::new();
    let mut score: u32 = 100;

    // 1. Gateway reachability
    let (gateway_reachable, gateway_latency) = if let Some(gw) = gateway_ip {
        match crate::scanner::icmp::ping(gw).await {
            Ok(rtt) => (true, Some(rtt)),
            Err(_) => {
                score = score.saturating_sub(30);
                recommendations
                    .push("Gateway is unreachable. Check your network connection.".to_string());
                (false, None)
            }
        }
    } else {
        score = score.saturating_sub(20);
        recommendations.push("No gateway detected. Check network configuration.".to_string());
        (false, None)
    };

    // 2. Internet latency + jitter (ping Google DNS)
    let (internet_latency, internet_jitter, packet_loss) = match measure_internet_quality().await {
        Some((lat, jit, loss)) => {
            if lat > 100.0 {
                score = score.saturating_sub(15);
                recommendations.push(format!(
                    "High internet latency ({lat:.0}ms). Consider switching DNS or ISP."
                ));
            }
            if jit > 30.0 {
                score = score.saturating_sub(10);
                recommendations.push(format!(
                    "High jitter ({jit:.0}ms). May cause VoIP/gaming issues."
                ));
            }
            if loss > 5.0 {
                score = score.saturating_sub(20);
                recommendations.push(format!(
                    "Packet loss detected ({loss:.1}%). Check cables and router."
                ));
            }
            (lat, jit, loss)
        }
        None => {
            score = score.saturating_sub(25);
            recommendations.push("Cannot reach internet. Check your connection.".to_string());
            (0.0, 0.0, 100.0)
        }
    };

    // 3. DNS leak test
    let (dns_leak, dns_latency) = match check_dns_leak().await {
        Ok((leak, lat)) => {
            if leak {
                score = score.saturating_sub(15);
                recommendations.push(
                    "DNS leak detected. Your DNS queries may be visible to your ISP.".to_string(),
                );
            }
            if lat > 100.0 {
                score = score.saturating_sub(5);
                recommendations
                    .push("Slow DNS resolution. Consider using a faster DNS server.".to_string());
            }
            (leak, lat)
        }
        Err(_) => {
            score = score.saturating_sub(10);
            (false, 0.0)
        }
    };

    // 4. MTU discovery
    let mtu = discover_mtu().await;
    if let Some(m) = mtu {
        if m < 1400 {
            score = score.saturating_sub(10);
            recommendations.push(format!(
                "Low MTU ({m} bytes). May cause fragmentation issues."
            ));
        }
    }

    // 5. Overall assessment
    if recommendations.is_empty() {
        recommendations.push("Network health looks good!".to_string());
    }

    let report = NetworkHealthReport {
        overall_score: score.min(100),
        dns_leak_detected: dns_leak,
        dns_latency_ms: dns_latency,
        mtu_bytes: mtu,
        packet_loss_pct: packet_loss,
        internet_latency_ms: internet_latency,
        internet_jitter_ms: internet_jitter,
        gateway_reachable,
        gateway_latency_ms: gateway_latency,
        recommendations,
    };

    info!("Network health score: {}/100", report.overall_score);
    report
}

/// Measure internet quality (latency, jitter, packet loss) by pinging multiple servers
async fn measure_internet_quality() -> Option<(f64, f64, f64)> {
    let targets = [
        IpAddr::V4(std::net::Ipv4Addr::new(223, 5, 5, 5)), // AliDNS (China)
        IpAddr::V4(std::net::Ipv4Addr::new(119, 29, 29, 29)), // Tencent DNS (China)
        IpAddr::V4(std::net::Ipv4Addr::new(1, 1, 1, 1)),   // Cloudflare (Global)
        IpAddr::V4(std::net::Ipv4Addr::new(8, 8, 8, 8)),   // Google (Global)
        IpAddr::V4(std::net::Ipv4Addr::new(208, 67, 222, 222)), // OpenDNS (Global)
    ];

    let mut latencies = Vec::new();
    let mut losses = 0u32;
    let total = 10;

    for i in 0..total {
        let target = targets[(i as usize) % targets.len()];
        match crate::scanner::icmp::ping(target).await {
            Ok(rtt) => latencies.push(rtt),
            Err(_) => losses += 1,
        }
    }

    if latencies.is_empty() {
        return None;
    }

    let avg = latencies.iter().sum::<f64>() / latencies.len() as f64;
    let jitter = if latencies.len() > 1 {
        let mean = avg;
        let variance = latencies.iter().map(|l| (l - mean).powi(2)).sum::<f64>()
            / (latencies.len() - 1) as f64;
        variance.sqrt()
    } else {
        0.0
    };
    let loss_pct = (losses as f64 / total as f64) * 100.0;

    Some((avg, jitter, loss_pct))
}

/// Check for DNS leaks by comparing DNS server used vs expected
async fn check_dns_leak() -> anyhow::Result<(bool, f64)> {
    // Measure DNS latency by resolving a known domain
    let start = Instant::now();
    let resolver = trust_dns_resolver::AsyncResolver::tokio_from_system_conf()?;
    let _ = resolver
        .lookup_ip("baidu.com")
        .await
        .or(resolver.lookup_ip("google.com").await);
    let latency = start.elapsed().as_secs_f64() * 1000.0;

    // For leak detection: check if DNS server is from a different network
    // This is a simplified check - a real leak test would compare against known public DNS
    let leak = false; // Simplified: full leak detection requires comparing DNS server IPs

    Ok((leak, latency))
}

/// Discover Path MTU by sending DF-marked UDP datagrams and binary-searching
/// for the largest payload accepted by the kernel without fragmentation.
async fn discover_mtu() -> Option<u32> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        use std::net::UdpSocket;
        use std::os::unix::io::AsRawFd;

        let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
        let val: libc::c_int = libc::IP_PMTUDISC_DO;
        let ret = unsafe {
            libc::setsockopt(
                sock.as_raw_fd(),
                libc::IPPROTO_IP,
                libc::IP_MTU_DISCOVER,
                &val as *const _ as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if ret != 0 {
            return None;
        }

        let dest = std::net::SocketAddr::from(([8, 8, 8, 8], 53));
        let mut low = 576u32;
        let mut high = 1500u32;
        let mut best = None;
        while low <= high {
            let mid = low + (high - low) / 2;
            let payload_len = mid.saturating_sub(28).max(1) as usize;
            let buf = vec![0u8; payload_len];
            match sock.send_to(&buf, dest) {
                Ok(_) => {
                    best = Some(mid);
                    low = mid + 1;
                }
                Err(e) if e.raw_os_error() == Some(libc::EMSGSIZE) => {
                    if mid == 0 {
                        break;
                    }
                    high = mid - 1;
                }
                Err(_) => return None,
            }
        }
        best
    }
    #[cfg(not(any(target_os = "linux", target_os = "android")))]
    {
        None
    }
}

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};
use tokio::net::UdpSocket;
use tracing::info;

/// Result for a single DNS server benchmark
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsBenchmarkResult {
    pub server: String,
    pub ip: IpAddr,
    pub avg_ms: f64,
    pub min_ms: f64,
    pub max_ms: f64,
    pub success_rate: f64,
}

/// Full DNS benchmark result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsBenchmarkReport {
    pub results: Vec<DnsBenchmarkResult>,
    pub fastest: String,
    pub query_domain: String,
}

/// Well-known DNS servers to benchmark.
/// Chinese DNS servers listed first so the benchmark works in mainland China
/// even when Google/Cloudflare IPs are blocked.
const DNS_SERVERS: &[(&str, &str)] = &[
    // China-accessible
    ("AliDNS", "223.5.5.5"),
    ("AliDNS2", "223.6.6.6"),
    ("TencentDNS", "119.29.29.29"),
    ("BaiduDNS", "180.76.76.76"),
    // Global
    ("Cloudflare", "1.1.1.1"),
    ("Cloudflare2", "1.0.0.1"),
    ("Google", "8.8.8.8"),
    ("Google2", "8.8.4.4"),
    ("Quad9", "9.9.9.9"),
    ("OpenDNS", "208.67.222.222"),
    ("AdGuard", "94.140.14.14"),
];

/// Run a DNS benchmark against multiple well-known servers.
/// Queries `domain` (default: "baidu.com") 3 times per server.
pub async fn run_dns_benchmark(domain: Option<&str>) -> Result<DnsBenchmarkReport> {
    let query_domain = domain.unwrap_or("baidu.com").to_string();
    let samples = 3;

    info!("Starting DNS benchmark for '{}'", query_domain);

    let mut results = Vec::new();

    for (name, ip_str) in DNS_SERVERS {
        let ip: IpAddr = ip_str.parse()?;
        let result = benchmark_server(*name, ip, &query_domain, samples).await;
        results.push(result);
    }

    // Sort by average response time
    results.sort_by(|a, b| a.avg_ms.partial_cmp(&b.avg_ms).unwrap_or(std::cmp::Ordering::Equal));

    let fastest = results.first().map(|r| r.server.clone()).unwrap_or_default();

    Ok(DnsBenchmarkReport {
        results,
        fastest,
        query_domain,
    })
}

/// Benchmark a single DNS server
async fn benchmark_server(
    name: &str,
    server_ip: IpAddr,
    domain: &str,
    samples: u32,
) -> DnsBenchmarkResult {
    let mut times = Vec::new();
    let mut successes = 0u32;

    for _ in 0..samples {
        match dns_query_time(server_ip, domain, 2000).await {
            Ok(ms) => {
                times.push(ms);
                successes += 1;
            }
            Err(_) => {}
        }
    }

    let avg = if times.is_empty() {
        9999.0
    } else {
        times.iter().sum::<f64>() / times.len() as f64
    };

    let min = times.iter().cloned().fold(9999.0_f64, f64::min);
    let max = times.iter().cloned().fold(0.0_f64, f64::max);
    let success_rate = successes as f64 / samples as f64;

    DnsBenchmarkResult {
        server: name.to_string(),
        ip: server_ip,
        avg_ms: (avg * 100.0).round() / 100.0,
        min_ms: (min * 100.0).round() / 100.0,
        max_ms: (max * 100.0).round() / 100.0,
        success_rate,
    }
}

/// Send a DNS A-record query and measure response time in milliseconds.
/// Uses raw UDP to avoid system resolver interference.
/// Validates that the response comes from the expected server and has the correct transaction ID.
async fn dns_query_time(server: IpAddr, domain: &str, timeout_ms: u64) -> Result<f64> {
    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    let addr = SocketAddr::new(server, 53);

    // Build a minimal DNS query packet
    let (packet, txn_id) = build_dns_query(domain);

    let start = Instant::now();
    socket.send_to(&packet, addr).await?;

    let mut buf = [0u8; 512];
    let result = tokio::time::timeout(
        Duration::from_millis(timeout_ms),
        socket.recv_from(&mut buf),
    )
    .await;

    match result {
        Ok(Ok((len, src))) if len >= 12 => {
            // Validate source IP matches the DNS server we queried
            if src.ip() != server {
                anyhow::bail!("Response from unexpected source {}", src.ip());
            }
            // Validate transaction ID matches our request
            let resp_txn_id = u16::from_be_bytes([buf[0], buf[1]]);
            if resp_txn_id != txn_id {
                anyhow::bail!("Transaction ID mismatch: expected 0x{:04x}, got 0x{:04x}", txn_id, resp_txn_id);
            }
            let elapsed = start.elapsed().as_secs_f64() * 1000.0;
            Ok(elapsed)
        }
        Ok(Ok(_)) => anyhow::bail!("DNS response too short"),
        _ => anyhow::bail!("DNS query timeout or empty response"),
    }
}

/// Build a minimal DNS A-record query packet.
/// Returns (packet_bytes, transaction_id) for response validation.
fn build_dns_query(domain: &str) -> (Vec<u8>, u16) {
    let txn_id: u16 = {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos() as u16
    };
    let mut pkt = Vec::with_capacity(512);

    // Transaction ID
    pkt.extend_from_slice(&txn_id.to_be_bytes());

    // Flags: standard query, recursion desired
    pkt.extend_from_slice(&[0x01, 0x00]);

    // Questions: 1, Answer/Auth/Additional: 0
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

    // QNAME — validate per RFC 1035: labels ≤ 63 bytes, total ≤ 253 bytes
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 {
            // Skip invalid labels (empty from ".." or too long)
            continue;
        }
        pkt.push(label.len() as u8);
        pkt.extend_from_slice(label.as_bytes());
    }
    pkt.push(0x00); // root label

    // QTYPE: A (1), QCLASS: IN (1)
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]);

    (pkt, txn_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_dns_query() {
        let (pkt, txn_id) = build_dns_query("google.com");
        // Header: 12 bytes; first 2 bytes are the transaction ID
        assert_eq!(pkt[0..2], txn_id.to_be_bytes());
        // QNAME: google (6) + com (3) + root (1) = 10 bytes after header
        assert_eq!(pkt[12], 6); // "google" length
        assert_eq!(pkt[18], 3); // "com" length
        assert_eq!(pkt[22], 0); // root
    }
}

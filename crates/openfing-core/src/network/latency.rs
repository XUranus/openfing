use crate::model::network::LatencyMeasurement;
use anyhow::Result;
use std::net::IpAddr;
use surge_ping::{Client, Config as PingConfig};
use tracing::info;

const PING_COUNT: u32 = 10;
const PING_TIMEOUT_MS: u64 = 2000;

/// Measure detailed latency to a host
pub async fn measure_latency(host: IpAddr) -> Result<LatencyMeasurement> {
    info!("Measuring latency to {} ({} pings)", host, PING_COUNT);

    let client = Client::new(&PingConfig::default())?;
    let mut pinger = client.pinger(host, surge_ping::PingIdentifier(0)).await;
    pinger.timeout(std::time::Duration::from_millis(PING_TIMEOUT_MS));

    let mut rtts = Vec::new();
    let mut lost = 0u32;

    for i in 0..PING_COUNT {
        match pinger.ping(surge_ping::PingSequence(i as u16), &[]).await {
            Ok((_packet, rtt)) => {
                rtts.push(rtt.as_secs_f64() * 1000.0);
            }
            Err(_) => {
                lost += 1;
            }
        }
    }

    let packet_loss = lost as f64 / PING_COUNT as f64;

    if rtts.is_empty() {
        return Ok(LatencyMeasurement {
            host,
            rtt_ms: 0.0,
            packet_loss: 1.0,
            jitter_ms: 0.0,
            samples: PING_COUNT,
        });
    }

    let rtt_mean = rtts.iter().sum::<f64>() / rtts.len() as f64;

    // RFC 3550 jitter: mean absolute difference between consecutive RTT samples
    let jitter = if rtts.len() >= 2 {
        rtts.windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .sum::<f64>()
            / (rtts.len() - 1) as f64
    } else {
        0.0
    };

    Ok(LatencyMeasurement {
        host,
        rtt_ms: rtt_mean,
        packet_loss,
        jitter_ms: jitter,
        samples: PING_COUNT,
    })
}

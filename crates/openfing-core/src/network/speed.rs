use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;
use std::time::{Duration, Instant};
use tracing::info;

/// Speed test result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedTestResult {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub server: String,
}

/// Shared reqwest client — connection pool + TLS cache reused across all requests
static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("Failed to create HTTP client")
});

/// Run a network speed test
pub async fn run_speed_test() -> Result<SpeedTestResult> {
    info!("Starting speed test");

    // 1. Measure latency
    let ping = measure_latency("https://www.google.com").await?;
    let jitter = measure_jitter("https://www.google.com", 5).await?;

    // 2. Download test
    let download = measure_download("https://speed.cloudflare.com/__down?bytes=10000000").await?;

    // 3. Upload test
    let upload = measure_upload("https://speed.cloudflare.com/__up").await?;

    let result = SpeedTestResult {
        download_mbps: download,
        upload_mbps: upload,
        ping_ms: ping,
        jitter_ms: jitter,
        server: "Cloudflare".to_string(),
    };

    info!(
        "Speed test complete: ↓{:.1} Mbps ↑{:.1} Mbps ping {:.1}ms",
        result.download_mbps, result.upload_mbps, result.ping_ms
    );

    Ok(result)
}

/// Measure download speed from a URL
async fn measure_download(url: &str) -> Result<f64> {
    let start = Instant::now();
    let response = CLIENT.get(url).send().await?;
    let bytes = response.bytes().await?;
    let elapsed = start.elapsed();

    let bits = bytes.len() as f64 * 8.0;
    let seconds = elapsed.as_secs_f64();
    Ok(bits / seconds / 1_000_000.0)
}

/// Measure upload speed
async fn measure_upload(url: &str) -> Result<f64> {
    let data = vec![0u8; 5_000_000]; // 5MB
    let data_len = data.len();

    let start = Instant::now();
    let _response = CLIENT.post(url).body(data).send().await?;
    let elapsed = start.elapsed();

    let bits = data_len as f64 * 8.0;
    let seconds = elapsed.as_secs_f64();
    Ok(bits / seconds / 1_000_000.0)
}

/// Measure HTTP latency
async fn measure_latency(url: &str) -> Result<f64> {
    let start = Instant::now();
    let _response = CLIENT.get(url).send().await?;
    let elapsed = start.elapsed();
    Ok(elapsed.as_secs_f64() * 1000.0)
}

/// Measure jitter (RFC 3550: mean consecutive RTT difference)
async fn measure_jitter(url: &str, samples: u32) -> Result<f64> {
    let mut latencies = Vec::new();

    for _ in 0..samples {
        if let Ok(latency) = measure_latency(url).await {
            latencies.push(latency);
        }
    }

    if latencies.len() < 2 {
        return Ok(0.0);
    }

    // RFC 3550 jitter
    let jitter = latencies
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .sum::<f64>()
        / (latencies.len() - 1) as f64;

    Ok(jitter)
}

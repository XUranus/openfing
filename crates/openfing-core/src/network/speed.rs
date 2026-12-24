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

/// Latency probe endpoints — ordered by global reachability.
/// Tries each until one succeeds so the test works in regions where
/// Google is blocked (e.g. mainland China).
const LATENCY_URLS: &[&str] = &[
    "https://speed.cloudflare.com", // Same host as the speed test (Global)
    "https://www.baidu.com",        // China fallback
    "https://www.apple.com",        // Global
    "https://www.microsoft.com",    // Global
    "https://www.google.com",       // US / unrestricted regions
];

/// Cloudflare speed-test endpoints (CDN-backed, accessible in most regions
/// including China via Anycast).
const CF_DOWNLOAD_URL: &str = "https://speed.cloudflare.com/__down?bytes=10000000";
const CF_UPLOAD_URL: &str = "https://speed.cloudflare.com/__up";

/// Reusable 5 MB zero-filled buffer for upload tests (avoids re-allocation).
static UPLOAD_BUFFER: LazyLock<Vec<u8>> = LazyLock::new(|| vec![0u8; 5_000_000]);

/// Run a network speed test
pub async fn run_speed_test() -> Result<SpeedTestResult> {
    info!("Starting speed test");

    // 1. Measure latency — try multiple endpoints, use first reachable
    let (ping, latency_url) = measure_latency_with_fallback().await?;
    let jitter = measure_jitter(&latency_url, 5).await?;

    // 2. Download test
    let download = measure_download(CF_DOWNLOAD_URL).await?;

    // 3. Upload test
    let upload = measure_upload(CF_UPLOAD_URL).await?;

    // Report the host that actually served the download/upload measurement.
    let server = CF_DOWNLOAD_URL
        .split("://")
        .nth(1)
        .and_then(|s| s.split('/').next())
        .unwrap_or("speed.cloudflare.com")
        .to_string();
    let _ = latency_url;

    let result = SpeedTestResult {
        download_mbps: download,
        upload_mbps: upload,
        ping_ms: ping,
        jitter_ms: jitter,
        server,
    };

    info!(
        "Speed test complete: ↓{:.1} Mbps ↑{:.1} Mbps ping {:.1}ms (via {})",
        result.download_mbps, result.upload_mbps, result.ping_ms, result.server
    );

    Ok(result)
}

/// Try latency probes against multiple URLs, return the first that succeeds.
async fn measure_latency_with_fallback() -> Result<(f64, String)> {
    for url in LATENCY_URLS {
        match measure_latency(url).await {
            Ok(ping) => {
                info!("Latency probe OK: {} ({:.1}ms)", url, ping);
                return Ok((ping, url.to_string()));
            }
            Err(e) => {
                info!("Latency probe failed for {}: {}", url, e);
            }
        }
    }
    anyhow::bail!("All latency probe endpoints unreachable");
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
    let data_len = UPLOAD_BUFFER.len();

    let start = Instant::now();
    let body = reqwest::Body::from(UPLOAD_BUFFER.as_slice().to_vec());
    let _response = CLIENT.post(url).body(body).send().await?;
    let elapsed = start.elapsed();

    let bits = data_len as f64 * 8.0;
    let seconds = elapsed.as_secs_f64();
    Ok(bits / seconds / 1_000_000.0)
}

/// Measure HTTP time-to-first-byte latency (connection/TLS setup included).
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

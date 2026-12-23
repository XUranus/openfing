use serde::{Deserialize, Serialize};
use tracing::info;

/// ISP benchmark result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IspBenchResult {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub ping_ms: f64,
    pub jitter_ms: f64,
    pub public_ip: Option<String>,
    pub isp_name: Option<String>,
    pub server: String,
}

/// ISP rating against baselines
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IspRating {
    pub download_rating: IspGrade,
    pub upload_rating: IspGrade,
    pub ping_rating: IspGrade,
    pub overall_grade: IspGrade,
    pub download_vs_baseline: f64, // percentage vs baseline
    pub upload_vs_baseline: f64,
    pub ping_vs_baseline: f64,
    pub baseline_region: String,
}

/// ISP performance grade
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum IspGrade {
    Excellent, // >150% of baseline
    Good,      // 100-150% of baseline
    Average,   // 70-100% of baseline
    Below,     // 40-70% of baseline
    Poor,      // <40% of baseline
}

/// Regional baseline speeds (download_mbps, upload_mbps, ping_ms)
/// These are approximate global averages for residential broadband
struct RegionalBaseline {
    name: &'static str,
    download_mbps: f64,
    upload_mbps: f64,
    ping_ms: f64,
}

/// Known ISP baseline data (approximate averages)
const ISP_BASELINES: &[(&str, f64, f64, f64)] = &[
    // (ISP name pattern, download_mbps, upload_mbps, ping_ms)
    ("comcast", 200.0, 20.0, 15.0),
    ("xfinity", 200.0, 20.0, 15.0),
    ("at&t", 150.0, 20.0, 18.0),
    ("att", 150.0, 20.0, 18.0),
    ("verizon", 300.0, 30.0, 10.0),
    ("spectrum", 200.0, 15.0, 20.0),
    ("charter", 200.0, 15.0, 20.0),
    ("cox", 150.0, 15.0, 18.0),
    ("centurylink", 100.0, 20.0, 25.0),
    ("frontier", 100.0, 15.0, 25.0),
    ("windstream", 80.0, 10.0, 28.0),
    ("google fiber", 500.0, 500.0, 5.0),
    ("google", 500.0, 500.0, 5.0),
    ("bt", 100.0, 20.0, 12.0),
    ("virgin", 100.0, 20.0, 15.0),
    ("sky", 100.0, 20.0, 14.0),
    ("plusnet", 80.0, 20.0, 15.0),
    ("vodafone", 100.0, 20.0, 20.0),
    ("telefonica", 100.0, 15.0, 20.0),
    ("orange", 100.0, 15.0, 20.0),
    ("deutsche telekom", 100.0, 20.0, 18.0),
    ("telekom", 100.0, 20.0, 18.0),
    ("swisscom", 200.0, 50.0, 10.0),
    ("kddi", 100.0, 50.0, 12.0),
    ("softbank", 100.0, 50.0, 15.0),
    ("ntt", 100.0, 50.0, 12.0),
    ("china telecom", 200.0, 50.0, 10.0),
    ("china unicom", 200.0, 50.0, 12.0),
    ("china mobile", 150.0, 30.0, 15.0),
    ("telecom", 100.0, 20.0, 15.0),
    ("cable", 100.0, 15.0, 20.0),
    ("fiber", 300.0, 100.0, 8.0),
    ("dsl", 30.0, 5.0, 30.0),
];

/// Global average baseline for unknown ISPs
const GLOBAL_BASELINE: RegionalBaseline = RegionalBaseline {
    name: "Global Average",
    download_mbps: 100.0,
    upload_mbps: 20.0,
    ping_ms: 18.0,
};

/// Rate ISP performance against baselines
pub fn rate_isp(result: &IspBenchResult) -> IspRating {
    let baseline = find_baseline(result.isp_name.as_deref());

    let dl_pct = if baseline.download_mbps > 0.0 {
        (result.download_mbps / baseline.download_mbps) * 100.0
    } else {
        100.0
    };
    let ul_pct = if baseline.upload_mbps > 0.0 {
        (result.upload_mbps / baseline.upload_mbps) * 100.0
    } else {
        100.0
    };
    // For ping, lower is better, so invert the comparison
    let ping_pct = if result.ping_ms > 0.0 {
        (baseline.ping_ms / result.ping_ms) * 100.0
    } else {
        200.0
    };

    let dl_grade = grade_from_pct(dl_pct);
    let ul_grade = grade_from_pct(ul_pct);
    let ping_grade = grade_from_pct(ping_pct);

    // Overall grade = weighted average (download 40%, upload 30%, ping 30%)
    let overall_pct = dl_pct * 0.4 + ul_pct * 0.3 + ping_pct * 0.3;
    let overall_grade = grade_from_pct(overall_pct);

    IspRating {
        download_rating: dl_grade,
        upload_rating: ul_grade,
        ping_rating: ping_grade,
        overall_grade,
        download_vs_baseline: dl_pct,
        upload_vs_baseline: ul_pct,
        ping_vs_baseline: ping_pct,
        baseline_region: baseline.name.to_string(),
    }
}

fn grade_from_pct(pct: f64) -> IspGrade {
    if pct >= 150.0 {
        IspGrade::Excellent
    } else if pct >= 100.0 {
        IspGrade::Good
    } else if pct >= 70.0 {
        IspGrade::Average
    } else if pct >= 40.0 {
        IspGrade::Below
    } else {
        IspGrade::Poor
    }
}

fn find_baseline(isp_name: Option<&str>) -> RegionalBaseline {
    if let Some(name) = isp_name {
        let name_lower = name.to_lowercase();
        // Sort indices by pattern length descending so longer/more specific patterns match first
        let mut indices: Vec<usize> = (0..ISP_BASELINES.len()).collect();
        indices.sort_by(|&a, &b| ISP_BASELINES[b].0.len().cmp(&ISP_BASELINES[a].0.len()));
        for &i in &indices {
            let (pattern, dl, ul, ping) = ISP_BASELINES[i];
            if name_lower.contains(pattern) {
                return RegionalBaseline {
                    name: pattern,
                    download_mbps: dl,
                    upload_mbps: ul,
                    ping_ms: ping,
                };
            }
        }
    }
    GLOBAL_BASELINE
}

/// ISP info from external service
#[derive(Debug, Clone, Serialize, Deserialize)]
struct IpInfoResponse {
    ip: Option<String>,
    org: Option<String>,
}

/// Run a full ISP benchmark: speed test + ISP detection
pub async fn run_isp_benchmark() -> anyhow::Result<IspBenchResult> {
    // Run speed test
    let speed = super::speed::run_speed_test().await?;

    // Detect public IP and ISP
    let (public_ip, isp_name) = detect_isp_info().await;

    info!(
        "ISP benchmark: {:.1} Mbps down, {:.1} Mbps up, ISP: {:?}",
        speed.download_mbps, speed.upload_mbps, isp_name
    );

    Ok(IspBenchResult {
        download_mbps: speed.download_mbps,
        upload_mbps: speed.upload_mbps,
        ping_ms: speed.ping_ms,
        jitter_ms: speed.jitter_ms,
        public_ip,
        isp_name,
        server: speed.server,
    })
}

/// ISP info source — tried in order until one succeeds
struct IspSource {
    url: &'static str,
    /// Parse the response and return (ip, isp_name)
    parse: fn(&str) -> (Option<String>, Option<String>),
}

const ISP_SOURCES: &[IspSource] = &[
    // ipinfo.io — rich data (ip + org), works outside China
    IspSource {
        url: "https://ipinfo.io/json",
        parse: |text| {
            if let Ok(info) = serde_json::from_str::<IpInfoResponse>(text) {
                let isp = info.org.map(|o| {
                    o.split_once(' ')
                        .map(|x| x.1)
                        .unwrap_or(&o)
                        .trim()
                        .to_string()
                });
                return (info.ip, isp);
            }
            (None, None)
        },
    },
    // ip-api.com — accessible in China, returns ISP name
    IspSource {
        url: "http://ip-api.com/json/?fields=query,isp,org",
        parse: |text| {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
                let ip = v.get("query").and_then(|v| v.as_str()).map(String::from);
                let isp = v
                    .get("isp")
                    .or_else(|| v.get("org"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
                return (ip, isp);
            }
            (None, None)
        },
    },
    // ip.sb — accessible in China
    IspSource {
        url: "https://api.ip.sb/jsonip",
        parse: |text| {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(text) {
                let ip = v.get("ip").and_then(|v| v.as_str()).map(String::from);
                let isp = v
                    .get("organization")
                    .or_else(|| v.get("isp"))
                    .and_then(|v| v.as_str())
                    .map(String::from);
                return (ip, isp);
            }
            (None, None)
        },
    },
    // ipify — IP-only fallback (no ISP name)
    IspSource {
        url: "https://api.ipify.org",
        parse: |text| (Some(text.trim().to_string()), None),
    },
    // ifconfig.me — IP-only fallback
    IspSource {
        url: "https://ifconfig.me/ip",
        parse: |text| (Some(text.trim().to_string()), None),
    },
];

/// Detect ISP name and public IP via external services.
/// Tries multiple sources ordered by reachability (global → China → bare IP).
async fn detect_isp_info() -> (Option<String>, Option<String>) {
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        Ok(c) => c,
        Err(_) => return (None, None),
    };

    for source in ISP_SOURCES {
        match client.get(source.url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(text) = resp.text().await {
                    let (ip, isp) = (source.parse)(&text);
                    if ip.is_some() || isp.is_some() {
                        info!(
                            "ISP detection via {}: ip={:?}, isp={:?}",
                            source.url, ip, isp
                        );
                        return (ip, isp);
                    }
                }
            }
            _ => continue,
        }
    }

    (None, None)
}

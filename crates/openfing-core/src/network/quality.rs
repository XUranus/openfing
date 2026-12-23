use serde::{Deserialize, Serialize};

/// Network quality letter grade
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum QualityGrade {
    A,
    B,
    C,
    D,
    F,
}

impl std::fmt::Display for QualityGrade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::A => write!(f, "A"),
            Self::B => write!(f, "B"),
            Self::C => write!(f, "C"),
            Self::D => write!(f, "D"),
            Self::F => write!(f, "F"),
        }
    }
}

/// Composite network quality score combining latency, jitter, packet loss, and speed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkQualityScore {
    /// Overall score 0-100
    pub score: u32,
    /// Letter grade
    pub grade: QualityGrade,
    /// Individual dimension scores (0-100 each)
    pub latency_score: u32,
    pub jitter_score: u32,
    pub packet_loss_score: u32,
    pub speed_score: u32,
    /// Raw measurements
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub packet_loss_pct: f64,
    pub download_mbps: f64,
    pub upload_mbps: f64,
    /// Actionable recommendations
    pub recommendations: Vec<String>,
}

/// Compute a composite network quality score from raw measurements.
///
/// Scoring weights:
/// - Latency: 30% (lower is better)
/// - Jitter: 20% (lower is better)
/// - Packet loss: 30% (lower is better)
/// - Speed: 20% (higher is better)
pub fn compute_quality_score(
    latency_ms: f64,
    jitter_ms: f64,
    packet_loss_pct: f64,
    download_mbps: f64,
    upload_mbps: f64,
) -> NetworkQualityScore {
    let mut recommendations = Vec::new();

    // Latency score (0-100): <20ms=100, <50ms=80, <100ms=60, <200ms=40, else 20
    let latency_score = match latency_ms {
        x if x < 20.0 => 100,
        x if x < 50.0 => 80,
        x if x < 100.0 => 60,
        x if x < 200.0 => 40,
        _ => 20,
    };
    if latency_ms > 100.0 {
        recommendations.push(format!(
            "High latency ({:.0}ms). Consider switching DNS servers or checking your ISP.",
            latency_ms
        ));
    }

    // Jitter score (0-100): <5ms=100, <15ms=80, <30ms=60, <50ms=40, else 20
    let jitter_score = match jitter_ms {
        x if x < 5.0 => 100,
        x if x < 15.0 => 80,
        x if x < 30.0 => 60,
        x if x < 50.0 => 40,
        _ => 20,
    };
    if jitter_ms > 30.0 {
        recommendations.push(format!(
            "High jitter ({:.0}ms). May cause VoIP and video call quality issues.",
            jitter_ms
        ));
    }

    // Packet loss score (0-100): 0%=100, <1%=90, <3%=70, <5%=50, <10%=30, else 10
    let packet_loss_score = match packet_loss_pct {
        x if x == 0.0 => 100,
        x if x < 1.0 => 90,
        x if x < 3.0 => 70,
        x if x < 5.0 => 50,
        x if x < 10.0 => 30,
        _ => 10,
    };
    if packet_loss_pct > 3.0 {
        recommendations.push(format!(
            "Packet loss detected ({:.1}%). Check cables, WiFi signal, or router.",
            packet_loss_pct
        ));
    }

    // Speed score (0-100): based on download speed
    // >100=100, >50=90, >25=75, >10=60, >5=45, >1=30, else 15
    let speed_score = match download_mbps {
        x if x > 100.0 => 100,
        x if x > 50.0 => 90,
        x if x > 25.0 => 75,
        x if x > 10.0 => 60,
        x if x > 5.0 => 45,
        x if x > 1.0 => 30,
        _ => 15,
    };
    if download_mbps < 10.0 && download_mbps > 0.0 {
        recommendations.push(format!(
            "Low download speed ({:.1} Mbps). Check your internet plan or network congestion.",
            download_mbps
        ));
    }
    if upload_mbps < 5.0 && upload_mbps > 0.0 {
        recommendations.push(format!(
            "Low upload speed ({:.1} Mbps). May affect video calls and cloud backups.",
            upload_mbps
        ));
    }

    // Weighted composite: latency 30%, jitter 20%, packet loss 30%, speed 20%
    let composite = (latency_score as f64 * 0.30)
        + (jitter_score as f64 * 0.20)
        + (packet_loss_score as f64 * 0.30)
        + (speed_score as f64 * 0.20);
    let final_score = (composite as u32).min(100);

    let grade = match final_score {
        90..=100 => QualityGrade::A,
        80..=89 => QualityGrade::B,
        70..=79 => QualityGrade::C,
        60..=69 => QualityGrade::D,
        _ => QualityGrade::F,
    };

    if recommendations.is_empty() {
        recommendations.push("Network quality looks good!".to_string());
    }

    NetworkQualityScore {
        score: final_score,
        grade,
        latency_score,
        jitter_score,
        packet_loss_score,
        speed_score,
        latency_ms,
        jitter_ms,
        packet_loss_pct,
        download_mbps,
        upload_mbps,
        recommendations,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_perfect_network() {
        let score = compute_quality_score(10.0, 2.0, 0.0, 200.0, 50.0);
        assert_eq!(score.score, 100);
        assert_eq!(score.grade, QualityGrade::A);
    }

    #[test]
    fn test_poor_network() {
        let score = compute_quality_score(300.0, 80.0, 15.0, 0.5, 0.1);
        assert!(score.score <= 30);
        assert_eq!(score.grade, QualityGrade::F);
        assert!(!score.recommendations.is_empty());
    }

    #[test]
    fn test_moderate_network() {
        let score = compute_quality_score(60.0, 20.0, 2.0, 30.0, 10.0);
        assert!(score.score >= 50 && score.score <= 80);
    }
}

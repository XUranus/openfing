use crate::model::*;
use crate::storage::Database;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// A personalized network insight
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Insight {
    pub category: InsightCategory,
    pub severity: InsightSeverity,
    /// Stable machine-readable identifier used by clients for localization.
    #[serde(default)]
    pub code: String,
    /// Interpolation parameters for localized title/description/recommendation.
    #[serde(default)]
    pub params: HashMap<String, String>,
    pub title: String,
    pub description: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum InsightCategory {
    Security,
    Performance,
    Reliability,
    Optimization,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum InsightSeverity {
    Info,
    Suggestion,
    Warning,
    Critical,
}

#[allow(clippy::too_many_arguments)]
fn insight(
    category: InsightCategory,
    severity: InsightSeverity,
    code: &str,
    title: String,
    description: impl Into<String>,
    recommendation: &str,
    params: &[(&str, String)],
) -> Insight {
    Insight {
        category,
        severity,
        code: code.to_string(),
        params: params
            .iter()
            .map(|(k, v)| ((*k).to_string(), v.clone()))
            .collect(),
        title,
        description: description.into(),
        recommendation: recommendation.to_string(),
    }
}

/// Generate personalized insights from current device data and history
pub fn generate_insights(devices: &[Device], db: Option<&Database>) -> Vec<Insight> {
    let mut insights = Vec::new();

    // Security insights
    security_insights(devices, &mut insights);

    // Performance insights
    performance_insights(devices, &mut insights);

    // Reliability insights (needs history)
    if let Some(db) = db {
        reliability_insights(devices, db, &mut insights);
        optimization_insights(devices, db, &mut insights);
    }

    // Sort by severity (critical first)
    insights.sort_by(|a, b| severity_order(&b.severity).cmp(&severity_order(&a.severity)));

    insights
}

fn severity_order(s: &InsightSeverity) -> u8 {
    match s {
        InsightSeverity::Critical => 4,
        InsightSeverity::Warning => 3,
        InsightSeverity::Suggestion => 2,
        InsightSeverity::Info => 1,
    }
}

fn security_insights(devices: &[Device], insights: &mut Vec<Insight>) {
    // Check for devices with many open ports
    let risky_devices: Vec<&Device> = devices
        .iter()
        .filter(|d| {
            d.open_ports
                .iter()
                .filter(|p| p.state == PortState::Open)
                .count()
                > 5
        })
        .collect();

    if !risky_devices.is_empty() {
        let count = risky_devices.len();
        insights.push(insight(
            InsightCategory::Security,
            InsightSeverity::Warning,
            "many_open_ports",
            format!("{count} device(s) have many open ports"),
            "Devices with many open ports are more vulnerable to attacks.",
            "Review open ports on these devices and close unnecessary services.",
            &[("count", count.to_string())],
        ));
    }

    // Check for unknown devices
    let unknown_count = devices
        .iter()
        .filter(|d| d.device_type == DeviceType::Unknown && d.status == DeviceStatus::Online)
        .count();

    if unknown_count > 0 {
        insights.push(insight(
            InsightCategory::Security,
            InsightSeverity::Suggestion,
            "unidentified_devices",
            format!("{unknown_count} unidentified device(s) on network"),
            "Some devices couldn't be identified by type or vendor.",
            "Try to identify these devices. Consider enabling auto-block for unknown devices.",
            &[("count", unknown_count.to_string())],
        ));
    }

    // Check for gateway exposure
    let gateways: Vec<&Device> = devices.iter().filter(|d| d.is_gateway).collect();
    for gw in &gateways {
        let risky_ports: Vec<u16> = gw
            .open_ports
            .iter()
            .filter(|p| p.state == PortState::Open && matches!(p.number, 23 | 21 | 80 | 161))
            .map(|p| p.number)
            .collect();

        if !risky_ports.is_empty() {
            let ports = risky_ports
                .iter()
                .map(|p| p.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            insights.push(insight(
                InsightCategory::Security,
                InsightSeverity::Critical,
                "router_risky_services",
                "Router has risky services exposed".to_string(),
                format!(
                    "Router {} has ports {} open. Telnet/FTP/HTTP/SNMP are insecure.",
                    gw.ip, ports
                ),
                "Disable Telnet, FTP, and HTTP management on your router. Use HTTPS and SSH instead.",
                &[("ip", gw.ip.to_string()), ("ports", ports)],
            ));
        }
    }

    // Check for devices without hostnames
    let no_hostname = devices
        .iter()
        .filter(|d| d.hostname.is_none() && d.status == DeviceStatus::Online)
        .count();

    if no_hostname > 2 {
        insights.push(insight(
            InsightCategory::Security,
            InsightSeverity::Info,
            "devices_without_hostname",
            format!("{no_hostname} devices have no hostname"),
            "Devices without hostnames may be IoT devices or misconfigured.",
            "Assign hostnames to your devices on your router for easier identification.",
            &[("count", no_hostname.to_string())],
        ));
    }
}

fn performance_insights(devices: &[Device], insights: &mut Vec<Insight>) {
    // Check for high-latency devices
    let high_latency: Vec<&Device> = devices
        .iter()
        .filter(|d| d.rtt_ms.is_some_and(|rtt| rtt > 100.0) && d.status == DeviceStatus::Online)
        .collect();

    if !high_latency.is_empty() {
        let count = high_latency.len();
        insights.push(insight(
            InsightCategory::Performance,
            InsightSeverity::Suggestion,
            "high_latency_devices",
            format!("{count} device(s) have high latency"),
            "High latency devices may have network issues or be on WiFi with poor signal.",
            "Check WiFi signal strength or consider wired connections for critical devices.",
            &[("count", count.to_string())],
        ));
    }

    // Check total device count
    let online_count = devices
        .iter()
        .filter(|d| d.status == DeviceStatus::Online)
        .count();
    if online_count > 50 {
        insights.push(insight(
            InsightCategory::Performance,
            InsightSeverity::Warning,
            "high_network_load",
            format!("{online_count} devices online — high network load"),
            "Many devices may strain your router and reduce individual device speeds.",
            "Consider upgrading your router or segmenting the network with VLANs.",
            &[("count", online_count.to_string())],
        ));
    }

    // Check for printers exposed to entire network
    let printers: Vec<&Device> = devices
        .iter()
        .filter(|d| d.device_type == DeviceType::Printer)
        .collect();

    if !printers.is_empty() {
        let count = printers.len();
        insights.push(insight(
            InsightCategory::Optimization,
            InsightSeverity::Info,
            "printers_detected",
            "Printer(s) detected on network".to_string(),
            format!("{count} printer(s) found. Ensure they are on a trusted subnet."),
            "Consider isolating printers on a separate VLAN if handling sensitive documents.",
            &[("count", count.to_string())],
        ));
    }
}

fn reliability_insights(_devices: &[Device], db: &Database, insights: &mut Vec<Insight>) {
    // Check scan history for consistency
    let history = db.get_scan_history(10).unwrap_or_default();
    if history.len() >= 3 {
        let recent_counts: Vec<usize> = history.iter().map(|h| h.device_count).collect();
        let avg = recent_counts.iter().sum::<usize>() as f64 / recent_counts.len() as f64;
        let max_deviation = recent_counts
            .iter()
            .map(|c| (*c as f64 - avg).abs())
            .fold(0.0_f64, f64::max);

        if max_deviation > avg * 0.3 {
            let percent = ((max_deviation / avg) * 100.0).round();
            insights.push(insight(
                InsightCategory::Reliability,
                InsightSeverity::Warning,
                "device_count_fluctuates",
                "Device count fluctuates significantly".to_string(),
                format!(
                    "Your device count varies by up to {percent:.0}% between scans. This may indicate unstable connections."
                ),
                "Check WiFi coverage and router stability. Devices dropping off may indicate dead zones.",
                &[("percent", format!("{percent:.0}"))],
            ));
        }
    }

    // Check for devices that appear and disappear frequently
    let presence_events = db.get_all_presence_events(100).unwrap_or_default();
    let mut ip_flip_counts: HashMap<String, usize> = HashMap::new();
    for event in &presence_events {
        *ip_flip_counts.entry(event.device_ip.clone()).or_insert(0) += 1;
    }

    for (ip, count) in &ip_flip_counts {
        if *count >= 6 {
            insights.push(insight(
                InsightCategory::Reliability,
                InsightSeverity::Warning,
                "unstable_device",
                format!("Device {ip} frequently goes online/offline"),
                format!(
                    "This device has changed state {count} times recently. It may have an unstable connection."
                ),
                "Check this device's WiFi signal, cable, or power supply.",
                &[("ip", ip.clone()), ("count", count.to_string())],
            ));
        }
    }
}

fn optimization_insights(devices: &[Device], db: &Database, insights: &mut Vec<Insight>) {
    // Check speed test history for degradation
    let speed_history = db.get_speed_history(10).unwrap_or_default();
    if speed_history.len() >= 4 {
        let recent = &speed_history[0];
        let older_avg_dl = speed_history[3..]
            .iter()
            .map(|s| s.download_mbps)
            .sum::<f64>()
            / (speed_history.len() - 3) as f64;

        if recent.download_mbps < older_avg_dl * 0.7 && older_avg_dl > 10.0 {
            let percent = ((older_avg_dl - recent.download_mbps) / older_avg_dl) * 100.0;
            insights.push(insight(
                InsightCategory::Optimization,
                InsightSeverity::Warning,
                "speed_degraded",
                "Internet speed has degraded recently".to_string(),
                format!(
                    "Recent download speed ({:.1} Mbps) is {:.0}% lower than your average ({:.1} Mbps).",
                    recent.download_mbps, percent, older_avg_dl
                ),
                "Run speed tests at different times. If consistently slow, contact your ISP.",
                &[
                    ("recent", format!("{:.1}", recent.download_mbps)),
                    ("percent", format!("{percent:.0}")),
                    ("avg", format!("{older_avg_dl:.1}")),
                ],
            ));
        }

        // High jitter warning
        if recent.jitter_ms > 30.0 {
            insights.push(insight(
                InsightCategory::Optimization,
                InsightSeverity::Suggestion,
                "high_jitter",
                format!("High jitter detected ({:.0}ms)", recent.jitter_ms),
                "High jitter can cause issues with video calls, gaming, and streaming.",
                "Use QoS settings on your router to prioritize real-time traffic.",
                &[("ms", format!("{:.0}", recent.jitter_ms))],
            ));
        }
    }

    // Suggest extended port scan if many unknowns
    let unknown_ratio = devices
        .iter()
        .filter(|d| d.device_type == DeviceType::Unknown)
        .count() as f64
        / devices.len().max(1) as f64;

    if unknown_ratio > 0.3 && devices.len() > 3 {
        let percent = (unknown_ratio * 100.0).round();
        insights.push(insight(
            InsightCategory::Optimization,
            InsightSeverity::Suggestion,
            "many_unidentified",
            "Many devices are unidentified".to_string(),
            format!(
                "{percent:.0}% of devices are unknown. Extended port scanning may help identify them."
            ),
            "Enable 'Extended Port Scan' in Settings for better device fingerprinting.",
            &[("percent", format!("{percent:.0}"))],
        ));
    }
}

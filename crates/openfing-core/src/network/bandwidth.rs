use serde::{Deserialize, Serialize};
use tracing::warn;

/// Bandwidth sample for a network interface
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BandwidthSample {
    pub interface: String,
    pub rx_bytes: u64,
    pub tx_bytes: u64,
    pub rx_packets: u64,
    pub tx_packets: u64,
    pub timestamp: u64,
}

/// Bandwidth rate (bytes per second)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BandwidthRate {
    pub interface: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub rx_mbps: f64,
    pub tx_mbps: f64,
}

/// Read current interface statistics from the system
pub fn read_interface_stats(interface: &str) -> Option<BandwidthSample> {
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    #[cfg(target_os = "linux")]
    {
        return read_proc_net_dev(interface, timestamp);
    }

    #[cfg(not(target_os = "linux"))]
    {
        // macOS/Windows: placeholder
        None
    }
}

/// Parse /proc/net/dev for interface statistics (Linux)
#[cfg(target_os = "linux")]
fn read_proc_net_dev(interface: &str, timestamp: u64) -> Option<BandwidthSample> {
    let content = std::fs::read_to_string("/proc/net/dev").ok()?;

    for line in content.lines().skip(2) {
        let line = line.trim();
        // Format: iface: rx_bytes rx_packets rx_errs rx_drop ... tx_bytes tx_packets ...
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 17 {
            continue;
        }

        let iface_name = parts[0].trim_end_matches(':');
        if iface_name != interface {
            continue;
        }

        let rx_bytes: u64 = parts[1].parse().ok()?;
        let rx_packets: u64 = parts[2].parse().ok()?;
        let tx_bytes: u64 = parts[9].parse().ok()?;
        let tx_packets: u64 = parts[10].parse().ok()?;

        return Some(BandwidthSample {
            interface: interface.to_string(),
            rx_bytes,
            tx_bytes,
            rx_packets,
            tx_packets,
            timestamp,
        });
    }

    None
}

/// Read stats for all non-loopback interfaces
pub fn read_all_interface_stats() -> Vec<BandwidthSample> {
    let interfaces = match crate::platform::get_interfaces() {
        Ok(ifaces) => ifaces,
        Err(e) => {
            warn!("Failed to get interfaces for bandwidth: {}", e);
            return Vec::new();
        }
    };

    interfaces
        .iter()
        .filter(|i| !i.is_loopback)
        .filter_map(|i| read_interface_stats(&i.name))
        .collect()
}

/// Compute bandwidth rate from two samples taken at different times
pub fn compute_rate(prev: &BandwidthSample, curr: &BandwidthSample) -> Option<BandwidthRate> {
    if prev.interface != curr.interface {
        return None;
    }

    let dt = curr.timestamp.checked_sub(prev.timestamp)?;
    if dt == 0 {
        return None;
    }

    let dt_f = dt as f64;
    let rx_bps = curr.rx_bytes.saturating_sub(prev.rx_bytes) as f64 / dt_f;
    let tx_bps = curr.tx_bytes.saturating_sub(prev.tx_bytes) as f64 / dt_f;

    Some(BandwidthRate {
        interface: curr.interface.clone(),
        rx_bytes_per_sec: rx_bps,
        tx_bytes_per_sec: tx_bps,
        rx_mbps: (rx_bps * 8.0) / 1_000_000.0,
        tx_mbps: (tx_bps * 8.0) / 1_000_000.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_compute_rate() {
        let prev = BandwidthSample {
            interface: "eth0".to_string(),
            rx_bytes: 1000,
            tx_bytes: 500,
            rx_packets: 10,
            tx_packets: 5,
            timestamp: 1000,
        };
        let curr = BandwidthSample {
            interface: "eth0".to_string(),
            rx_bytes: 2000,
            tx_bytes: 1500,
            rx_packets: 20,
            tx_packets: 15,
            timestamp: 1001,
        };
        let rate = compute_rate(&prev, &curr).unwrap();
        assert!((rate.rx_bytes_per_sec - 1000.0).abs() < 0.01);
        assert!((rate.tx_bytes_per_sec - 1000.0).abs() < 0.01);
    }

    #[test]
    fn test_compute_rate_mismatched_interfaces() {
        let prev = BandwidthSample {
            interface: "eth0".to_string(),
            rx_bytes: 1000,
            tx_bytes: 500,
            rx_packets: 10,
            tx_packets: 5,
            timestamp: 1000,
        };
        let curr = BandwidthSample {
            interface: "eth1".to_string(),
            rx_bytes: 2000,
            tx_bytes: 1500,
            rx_packets: 20,
            tx_packets: 15,
            timestamp: 1001,
        };
        assert!(compute_rate(&prev, &curr).is_none());
    }
}

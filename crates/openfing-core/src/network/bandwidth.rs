use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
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

    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        return read_proc_net_dev(interface, timestamp);
    }

    #[cfg(target_os = "macos")]
    {
        return read_netstat_ib(interface, timestamp);
    }

    #[cfg(target_os = "windows")]
    {
        return read_powershell_stats(interface, timestamp);
    }
}

/// Parse /proc/net/dev for interface statistics (Linux/Android)
#[cfg(any(target_os = "linux", target_os = "android"))]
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

/// Parse `netstat -ib` output for interface statistics (macOS)
#[cfg(target_os = "macos")]
fn read_netstat_ib(interface: &str, timestamp: u64) -> Option<BandwidthSample> {
    let output = std::process::Command::new("netstat")
        .args(["-ib"])
        .output()
        .ok()?;
    let stdout = String::from_utf8_lossy(&output.stdout);

    // netstat -ib output columns:
    // Name  Mtu   Network  Address  Ipkts  Ierrs  Ibytes  Opkts  Oerrs  Obytes  Coll
    // We look for lines where the first column matches the interface name
    for line in stdout.lines().skip(1) {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 10 {
            continue;
        }

        // The Name column may have a suffix like "en0*"; match the base name
        let name = parts[0].trim_end_matches('*');
        if name != interface {
            continue;
        }

        let rx_packets: u64 = parts[4].parse().ok()?;
        let rx_bytes: u64 = parts[6].parse().ok()?;
        let tx_packets: u64 = parts[7].parse().ok()?;
        let tx_bytes: u64 = parts[9].parse().ok()?;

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

/// Use PowerShell Get-NetAdapterStatistics for interface statistics (Windows)
#[cfg(target_os = "windows")]
fn read_powershell_stats(interface: &str, timestamp: u64) -> Option<BandwidthSample> {
    let output = std::process::Command::new("powershell")
        .args([
            "-NoProfile", "-Command",
            "Get-NetAdapterStatistics | Select-Object Name, ReceivedBytes, ReceivedUnicastPackets, SentBytes, SentUnicastPackets | ConvertTo-Json"
        ])
        .output()
        .ok()?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let json: serde_json::Value = serde_json::from_str(&stdout).ok()?;

    // May be a single object or an array
    let entries = match &json {
        serde_json::Value::Array(arr) => arr.clone(),
        single => vec![single.clone()],
    };

    for entry in &entries {
        let name = entry.get("Name")?.as_str()?;
        if name != interface {
            continue;
        }

        let rx_bytes = entry.get("ReceivedBytes")?.as_u64()?;
        let rx_packets = entry.get("ReceivedUnicastPackets")?.as_u64()?;
        let tx_bytes = entry.get("SentBytes")?.as_u64()?;
        let tx_packets = entry.get("SentUnicastPackets")?.as_u64()?;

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

/// Per-device bandwidth estimate using /proc/net/dev byte counting
/// and ARP table correlation. This is approximate -- it attributes
/// interface-level traffic proportionally based on device count.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceBandwidth {
    pub ip: String,
    pub rx_bytes_per_sec: f64,
    pub tx_bytes_per_sec: f64,
    pub rx_mbps: f64,
    pub tx_mbps: f64,
}

/// Store the previous bandwidth sample for rate computation
static PREV_SAMPLES: Mutex<Option<HashMap<String, BandwidthSample>>> = Mutex::new(None);

/// Take a bandwidth snapshot and compute per-device rates.
/// This reads /proc/net/dev, computes delta from previous call,
/// and distributes evenly across known devices on that interface.
pub fn measure_device_bandwidth(
    interface: &str,
    devices: &[crate::model::Device],
) -> Vec<DeviceBandwidth> {
    let current = match read_interface_stats(interface) {
        Some(s) => s,
        None => return Vec::new(),
    };

    let mut prev_map = PREV_SAMPLES.lock().unwrap_or_else(|e| e.into_inner());
    let prev = prev_map.as_ref().and_then(|m| m.get(interface));

    let rate = if let Some(prev_sample) = prev {
        compute_rate(prev_sample, &current)
    } else {
        None
    };

    // Update stored sample
    prev_map
        .get_or_insert_with(HashMap::new)
        .insert(interface.to_string(), current);

    // Filter devices on this interface (by subnet match or all non-loopback)
    let active_devices: Vec<_> = devices
        .iter()
        .filter(|d| d.status == crate::model::DeviceStatus::Online && !d.is_local)
        .collect();

    if active_devices.is_empty() {
        return Vec::new();
    }

    let count = active_devices.len() as f64;
    match rate {
        Some(r) => active_devices
            .iter()
            .map(|d| DeviceBandwidth {
                ip: d.ip.to_string(),
                rx_bytes_per_sec: r.rx_bytes_per_sec / count,
                tx_bytes_per_sec: r.tx_bytes_per_sec / count,
                rx_mbps: r.rx_mbps / count,
                tx_mbps: r.tx_mbps / count,
            })
            .collect(),
        None => active_devices
            .iter()
            .map(|d| DeviceBandwidth {
                ip: d.ip.to_string(),
                rx_bytes_per_sec: 0.0,
                tx_bytes_per_sec: 0.0,
                rx_mbps: 0.0,
                tx_mbps: 0.0,
            })
            .collect(),
    }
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

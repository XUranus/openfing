use crate::model::Device;
use crate::utils::now_epoch;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use tracing::info;

/// Network monitoring event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MonitorEvent {
    DeviceOnline {
        ip: IpAddr,
        hostname: Option<String>,
        timestamp: u64,
    },
    DeviceOffline {
        ip: IpAddr,
        hostname: Option<String>,
        timestamp: u64,
    },
    NewDevice {
        ip: IpAddr,
        mac: Option<String>,
        hostname: Option<String>,
        timestamp: u64,
    },
    LatencySpike {
        ip: IpAddr,
        rtt_ms: f64,
        timestamp: u64,
    },
    InternetDown {
        timestamp: u64,
    },
    InternetUp {
        timestamp: u64,
    },
}

impl MonitorEvent {
    /// Get the timestamp of this event
    pub fn timestamp(&self) -> u64 {
        match self {
            Self::DeviceOnline { timestamp, .. } => *timestamp,
            Self::DeviceOffline { timestamp, .. } => *timestamp,
            Self::NewDevice { timestamp, .. } => *timestamp,
            Self::LatencySpike { timestamp, .. } => *timestamp,
            Self::InternetDown { timestamp } => *timestamp,
            Self::InternetUp { timestamp } => *timestamp,
        }
    }

    /// Get a human-readable description of this event
    pub fn description(&self) -> String {
        match self {
            Self::DeviceOnline { ip, hostname, .. } => {
                let name = hostname.as_deref().unwrap_or("Unknown");
                format!("{name} ({ip}) came online")
            }
            Self::DeviceOffline { ip, hostname, .. } => {
                let name = hostname.as_deref().unwrap_or("Unknown");
                format!("{name} ({ip}) went offline")
            }
            Self::NewDevice {
                ip, hostname, mac, ..
            } => {
                let name = hostname.as_deref().unwrap_or("Unknown device");
                let mac_str = mac.as_deref().unwrap_or("unknown MAC");
                format!("New device: {name} ({ip}) [{mac_str}]")
            }
            Self::LatencySpike { ip, rtt_ms, .. } => {
                format!("Latency spike on {ip}: {rtt_ms:.1}ms")
            }
            Self::InternetDown { .. } => "Internet connection lost".to_string(),
            Self::InternetUp { .. } => "Internet connection restored".to_string(),
        }
    }

    /// Get event type string for storage
    pub fn event_type(&self) -> &'static str {
        match self {
            Self::DeviceOnline { .. } => "device_online",
            Self::DeviceOffline { .. } => "device_offline",
            Self::NewDevice { .. } => "new_device",
            Self::LatencySpike { .. } => "latency_spike",
            Self::InternetDown { .. } => "internet_down",
            Self::InternetUp { .. } => "internet_up",
        }
    }

    /// Get the IP address associated with this event (if any)
    pub fn ip(&self) -> Option<IpAddr> {
        match self {
            Self::DeviceOnline { ip, .. } => Some(*ip),
            Self::DeviceOffline { ip, .. } => Some(*ip),
            Self::NewDevice { ip, .. } => Some(*ip),
            Self::LatencySpike { ip, .. } => Some(*ip),
            Self::InternetDown { .. } => None,
            Self::InternetUp { .. } => None,
        }
    }
}

/// Network monitor that continuously watches for changes
pub struct NetworkMonitor {
    devices: Vec<Device>,
    new_devices: Vec<Device>,
    internet_was_up: bool,
}

impl NetworkMonitor {
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
            new_devices: Vec::new(),
            internet_was_up: true,
        }
    }

    /// Seed the monitor with known devices (e.g., from the database).
    /// This prevents the first `update()` call from generating a "NewDevice"
    /// event for every device on the network.
    pub fn seed(&mut self, devices: Vec<Device>) {
        self.devices = devices;
    }

    /// Update the device list and return any events.
    ///
    /// `current_devices` may contain both online and offline entries (the state
    /// merge keeps disappeared devices as offline). Devices missing from the
    /// list are also treated as offline and retained in the monitor's known set.
    pub fn update(&mut self, current_devices: Vec<Device>) -> Vec<MonitorEvent> {
        let now = now_epoch();
        let mut events = Vec::new();

        let prev: std::collections::HashMap<IpAddr, Device> =
            self.devices.drain(..).map(|d| (d.ip, d)).collect();
        let current: std::collections::HashMap<IpAddr, Device> =
            current_devices.iter().map(|d| (d.ip, d.clone())).collect();

        let prev_online_remote = prev
            .values()
            .filter(|d| !d.is_local && d.status == crate::model::DeviceStatus::Online)
            .count();
        let current_online_remote = current
            .values()
            .filter(|d| !d.is_local && d.status == crate::model::DeviceStatus::Online)
            .count();

        // Internet outage: all remote devices that were online are now unreachable.
        if prev_online_remote > 0 && current_online_remote == 0 {
            if self.internet_was_up {
                events.push(MonitorEvent::InternetDown { timestamp: now });
                self.internet_was_up = false;
            }
        } else if !self.internet_was_up && current_online_remote > 0 {
            events.push(MonitorEvent::InternetUp { timestamp: now });
            self.internet_was_up = true;
        }

        let mut next: std::collections::HashMap<IpAddr, Device> = std::collections::HashMap::new();

        for (ip, new_dev) in &current {
            let is_online = new_dev.status == crate::model::DeviceStatus::Online;
            match prev.get(ip) {
                None => {
                    if is_online {
                        events.push(MonitorEvent::NewDevice {
                            ip: *ip,
                            mac: new_dev.mac.as_ref().map(|m| m.to_string()),
                            hostname: new_dev.hostname.clone(),
                            timestamp: now,
                        });
                        self.new_devices.push(new_dev.clone());
                        if self.new_devices.len() > 100 {
                            self.new_devices.drain(..50);
                        }
                    }
                    next.insert(*ip, new_dev.clone());
                }
                Some(old) => {
                    let was_online = old.status == crate::model::DeviceStatus::Online;
                    if was_online && !is_online {
                        events.push(MonitorEvent::DeviceOffline {
                            ip: *ip,
                            hostname: old.hostname.clone(),
                            timestamp: now,
                        });
                    } else if !was_online && is_online {
                        events.push(MonitorEvent::DeviceOnline {
                            ip: *ip,
                            hostname: new_dev.hostname.clone(),
                            timestamp: now,
                        });
                    }
                    next.insert(*ip, new_dev.clone());
                }
            }
        }

        // Devices missing from the current snapshot: mark offline (once).
        for (ip, old) in &prev {
            if current.contains_key(ip) {
                continue;
            }
            if old.status == crate::model::DeviceStatus::Online {
                events.push(MonitorEvent::DeviceOffline {
                    ip: *ip,
                    hostname: old.hostname.clone(),
                    timestamp: now,
                });
            }
            let mut offline = old.clone();
            offline.status = crate::model::DeviceStatus::Offline;
            next.insert(*ip, offline);
        }

        self.devices = next.into_values().collect();

        if !events.is_empty() {
            info!("Network monitor: {} events detected", events.len());
        }

        events
    }

    /// Get list of new devices detected since monitoring started
    pub fn new_devices(&self) -> &[Device] {
        &self.new_devices
    }

    /// Drain and return all accumulated new devices
    pub fn drain_new_devices(&mut self) -> Vec<Device> {
        std::mem::take(&mut self.new_devices)
    }
}

impl Default for NetworkMonitor {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Device, DeviceStatus};
    use std::net::Ipv4Addr;

    fn device(octet: u8, status: DeviceStatus) -> Device {
        let mut d = Device::new(std::net::IpAddr::V4(Ipv4Addr::new(192, 168, 1, octet)));
        d.status = status;
        d
    }

    #[test]
    fn offline_then_online_emits_correct_events() {
        let mut monitor = NetworkMonitor::new();
        monitor.seed(vec![device(10, DeviceStatus::Online)]);

        // Device disappears from scan -> offline event, no NewDevice.
        let events = monitor.update(vec![]);
        assert!(events
            .iter()
            .any(|e| matches!(e, MonitorEvent::DeviceOffline { .. })));
        assert!(!events
            .iter()
            .any(|e| matches!(e, MonitorEvent::NewDevice { .. })));

        // Still absent -> no duplicate event.
        let events = monitor.update(vec![]);
        assert!(events.is_empty());

        // Comes back -> DeviceOnline, not NewDevice.
        let events = monitor.update(vec![device(10, DeviceStatus::Online)]);
        assert!(events
            .iter()
            .any(|e| matches!(e, MonitorEvent::DeviceOnline { .. })));
        assert!(!events
            .iter()
            .any(|e| matches!(e, MonitorEvent::NewDevice { .. })));
    }

    #[test]
    fn new_device_emits_once() {
        let mut monitor = NetworkMonitor::new();
        let events = monitor.update(vec![device(20, DeviceStatus::Online)]);
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], MonitorEvent::NewDevice { .. }));
        assert!(monitor
            .update(vec![device(20, DeviceStatus::Online)])
            .is_empty());
    }

    #[test]
    fn internet_outage_detected_when_remote_devices_vanish() {
        let mut monitor = NetworkMonitor::new();
        monitor.seed(vec![device(30, DeviceStatus::Online)]);
        let events = monitor.update(vec![]);
        assert!(events
            .iter()
            .any(|e| matches!(e, MonitorEvent::InternetDown { .. })));
        let events = monitor.update(vec![device(30, DeviceStatus::Online)]);
        assert!(events
            .iter()
            .any(|e| matches!(e, MonitorEvent::InternetUp { .. })));
    }
}

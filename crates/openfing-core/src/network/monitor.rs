use crate::model::Device;
use crate::utils::now_epoch;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use tracing::info;

/// Network monitoring event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MonitorEvent {
    DeviceOnline { ip: IpAddr, hostname: Option<String>, timestamp: u64 },
    DeviceOffline { ip: IpAddr, hostname: Option<String>, timestamp: u64 },
    NewDevice { ip: IpAddr, mac: Option<String>, hostname: Option<String>, timestamp: u64 },
    LatencySpike { ip: IpAddr, rtt_ms: f64, timestamp: u64 },
    InternetDown { timestamp: u64 },
    InternetUp { timestamp: u64 },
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
                format!("{} ({}) came online", name, ip)
            }
            Self::DeviceOffline { ip, hostname, .. } => {
                let name = hostname.as_deref().unwrap_or("Unknown");
                format!("{} ({}) went offline", name, ip)
            }
            Self::NewDevice { ip, hostname, mac, .. } => {
                let name = hostname.as_deref().unwrap_or("Unknown device");
                let mac_str = mac.as_deref().unwrap_or("unknown MAC");
                format!("New device: {} ({}) [{}]", name, ip, mac_str)
            }
            Self::LatencySpike { ip, rtt_ms, .. } => {
                format!("Latency spike on {}: {:.1}ms", ip, rtt_ms)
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

    /// Update the device list and return any events
    pub fn update(&mut self, current_devices: Vec<Device>) -> Vec<MonitorEvent> {
        let now = now_epoch();
        let mut events = Vec::new();

        // Internet outage detection: if ALL devices went offline at once
        if !self.devices.is_empty() && current_devices.iter().all(|d| d.status == crate::model::DeviceStatus::Offline) {
            if self.internet_was_up {
                events.push(MonitorEvent::InternetDown { timestamp: now });
                self.internet_was_up = false;
            }
        } else if !self.internet_was_up && current_devices.iter().any(|d| d.status == crate::model::DeviceStatus::Online) {
            events.push(MonitorEvent::InternetUp { timestamp: now });
            self.internet_was_up = true;
        }

        // Check for devices that went offline
        for old in &self.devices {
            if !current_devices.iter().any(|d| d.ip == old.ip) {
                events.push(MonitorEvent::DeviceOffline {
                    ip: old.ip,
                    hostname: old.hostname.clone(),
                    timestamp: now,
                });
            }
        }

        // Check for new devices
        for new in &current_devices {
            if !self.devices.iter().any(|d| d.ip == new.ip) {
                events.push(MonitorEvent::NewDevice {
                    ip: new.ip,
                    mac: new.mac.as_ref().map(|m| m.to_string()),
                    hostname: new.hostname.clone(),
                    timestamp: now,
                });
                self.new_devices.push(new.clone());
                // Cap to prevent unbounded growth
                if self.new_devices.len() > 100 {
                    self.new_devices.drain(..50);
                }
            }
        }

        // Check for devices coming back online
        for new in &current_devices {
            if let Some(old) = self.devices.iter().find(|d| d.ip == new.ip) {
                if old.status == crate::model::DeviceStatus::Offline
                    && new.status == crate::model::DeviceStatus::Online
                {
                    events.push(MonitorEvent::DeviceOnline {
                        ip: new.ip,
                        hostname: new.hostname.clone(),
                        timestamp: now,
                    });
                }
            }
        }

        // Update stored devices
        self.devices = current_devices;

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

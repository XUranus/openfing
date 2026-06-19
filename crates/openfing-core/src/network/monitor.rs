use crate::model::Device;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use tracing::info;

/// Network monitoring event
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum MonitorEvent {
    DeviceOnline { ip: IpAddr, hostname: Option<String> },
    DeviceOffline { ip: IpAddr, hostname: Option<String> },
    NewDevice { ip: IpAddr, mac: Option<String>, hostname: Option<String> },
    LatencySpike { ip: IpAddr, rtt_ms: f64 },
}

/// Network monitor that continuously watches for changes
pub struct NetworkMonitor {
    devices: Vec<Device>,
    new_devices: Vec<Device>,
}

impl NetworkMonitor {
    pub fn new() -> Self {
        Self {
            devices: Vec::new(),
            new_devices: Vec::new(),
        }
    }

    /// Update the device list and return any events
    pub fn update(&mut self, current_devices: Vec<Device>) -> Vec<MonitorEvent> {
        let mut events = Vec::new();

        // Check for devices that went offline
        for old in &self.devices {
            if !current_devices.iter().any(|d| d.ip == old.ip) {
                events.push(MonitorEvent::DeviceOffline {
                    ip: old.ip,
                    hostname: old.hostname.clone(),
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
                });
                self.new_devices.push(new.clone());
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

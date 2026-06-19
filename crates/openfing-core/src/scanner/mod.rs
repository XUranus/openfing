pub mod arp;
pub mod icmp;
pub mod port;
pub mod mdns;
pub mod dns;
pub mod security;

use crate::model::*;
use anyhow::Result;
use std::net::IpAddr;

/// Main scanner that orchestrates all discovery methods
pub struct Scanner {
    interface: NetworkInterface,
}

impl Scanner {
    pub fn new(interface: NetworkInterface) -> Self {
        Self { interface }
    }

    /// Perform a full network scan: ARP + ICMP + reverse DNS
    pub async fn full_scan(&self) -> Result<Vec<Device>> {
        // 1. ARP scan for local subnet
        let mut devices = arp::scan_subnet(&self.interface).await?;

        // 2. ICMP ping sweep for any missed hosts
        let ping_results = icmp::ping_sweep(&self.interface).await?;

        // Merge ping results into device list
        for (ip, rtt) in ping_results {
            if !devices.iter().any(|d| d.ip == ip) {
                devices.push(Device {
                    ip,
                    mac: None,
                    hostname: None,
                    vendor: None,
                    device_type: DeviceType::Unknown,
                    os_guess: None,
                    open_ports: vec![],
                    services: vec![],
                    status: DeviceStatus::Online,
                    first_seen: std::time::SystemTime::now(),
                    last_seen: std::time::SystemTime::now(),
                    rtt_ms: Some(rtt),
                    is_gateway: self.interface.gateway == Some(ip),
                    is_local: false,
                });
            }
        }

        // 3. Reverse DNS for hostnames
        for device in &mut devices {
            if device.hostname.is_none() {
                if let Ok(name) = dns::reverse_lookup(device.ip).await {
                    device.hostname = Some(name);
                }
            }
        }

        // 4. mDNS service discovery — enrich existing devices
        if let Ok(mdns_services) = mdns::discover_services().await {
            for svc in &mdns_services {
                if let Some(ip_str) = &svc.ip {
                    if let Ok(ip) = ip_str.parse::<IpAddr>() {
                        if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
                            if device.hostname.is_none() {
                                device.hostname = Some(svc.hostname.clone());
                            }
                        }
                    }
                }
            }
        }

        // Mark gateway
        for device in &mut devices {
            if self.interface.gateway == Some(device.ip) {
                device.is_gateway = true;
            }
        }

        Ok(devices)
    }

    /// Scan a single host: port scan + service detection
    pub async fn scan_host(&self, ip: IpAddr) -> Result<Device> {
        let mut device = Device {
            ip,
            mac: None,
            hostname: None,
            vendor: None,
            device_type: DeviceType::Unknown,
            os_guess: None,
            open_ports: vec![],
            services: vec![],
            status: DeviceStatus::Unknown,
            first_seen: std::time::SystemTime::now(),
            last_seen: std::time::SystemTime::now(),
            rtt_ms: None,
            is_gateway: self.interface.gateway == Some(ip),
            is_local: false,
        };

        // Ping first
        if let Ok(rtt) = icmp::ping(ip).await {
            device.rtt_ms = Some(rtt);
            device.status = DeviceStatus::Online;
        } else {
            device.status = DeviceStatus::Offline;
            return Ok(device);
        }

        // Port scan common ports
        device.open_ports = port::scan_common_ports(ip).await?;

        // Identify services from ports
        device.services = port::identify_services(&device.open_ports);

        // Reverse DNS
        if let Ok(name) = dns::reverse_lookup(ip).await {
            device.hostname = Some(name);
        }

        Ok(device)
    }
}

pub mod arp;
pub mod icmp;
pub mod port;
pub mod mdns;
pub mod dns;
pub mod security;
pub mod router_vuln;
pub mod camera_detect;

use crate::model::*;
use anyhow::Result;
use std::net::IpAddr;

/// Configuration for scan behavior
#[derive(Debug, Clone)]
pub struct ScanConfig {
    /// Timeout for individual probes in milliseconds
    pub scan_timeout_ms: u64,
    /// Max concurrent port scan tasks
    pub port_scan_concurrency: usize,
    /// Use extended port list (72 ports) instead of common (24 ports)
    pub use_extended_ports: bool,
}

impl Default for ScanConfig {
    fn default() -> Self {
        Self {
            scan_timeout_ms: 1000,
            port_scan_concurrency: 200,
            use_extended_ports: false,
        }
    }
}

/// Main scanner that orchestrates all discovery methods
pub struct Scanner {
    interface: NetworkInterface,
    config: ScanConfig,
}

impl Scanner {
    pub fn new(interface: NetworkInterface) -> Self {
        Self { interface, config: ScanConfig::default() }
    }

    pub fn with_config(interface: NetworkInterface, config: ScanConfig) -> Self {
        Self { interface, config }
    }

    /// Perform a full network scan: ARP + ICMP + reverse DNS
    pub async fn full_scan(&self) -> Result<Vec<Device>> {
        // 1. ARP scan for local subnet
        let mut devices = arp::scan_subnet(&self.interface).await?;

        // 2. ICMP ping sweep for any missed hosts
        let ping_results = icmp::ping_sweep_with_timeout(&self.interface, self.config.scan_timeout_ms).await?;

        // Merge ping results into device list
        for (ip, rtt, ttl) in ping_results {
            if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
                // Update existing device with ping RTT and OS guess from TTL
                device.rtt_ms = Some(rtt);
                if device.os_guess.is_none() {
                    device.os_guess = icmp::guess_os_from_ttl(ttl);
                }
            } else {
                devices.push(Device {
                    ip,
                    mac: None,
                    hostname: None,
                    vendor: None,
                    device_type: DeviceType::Unknown,
                    os_guess: icmp::guess_os_from_ttl(ttl),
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

        // Ping first (get RTT + TTL for OS fingerprinting)
        match icmp::ping_with_ttl(ip).await {
            Ok((rtt, ttl)) => {
                device.rtt_ms = Some(rtt);
                device.status = DeviceStatus::Online;
                device.os_guess = icmp::guess_os_from_ttl(ttl);
            }
            Err(_) => {
                device.status = DeviceStatus::Offline;
                return Ok(device);
            }
        }

        // Port scan (common or extended based on config)
        device.open_ports = if self.config.use_extended_ports {
            port::scan_ports_with_concurrency(ip, port::EXTENDED_PORTS, self.config.port_scan_concurrency).await?
        } else {
            port::scan_common_ports_with_concurrency(ip, self.config.port_scan_concurrency).await?
        };

        // Identify services from ports
        device.services = port::identify_services(&device.open_ports);

        // Reverse DNS
        if let Ok(name) = dns::reverse_lookup(ip).await {
            device.hostname = Some(name);
        }

        Ok(device)
    }
}

pub mod agent;
pub mod arp;
pub mod camera_detect;
pub mod dhcp;
pub mod dns;
pub mod http_probe;
pub mod icmp;
pub mod mdns;
pub mod netbios;
pub mod port;
pub mod privacy;
pub mod router_vuln;
pub mod security;
pub mod snmp;
pub mod ssdp;
pub mod tls_probe;
pub mod upnp;

use crate::model::*;
use anyhow::Result;
use futures::future::join_all;
use std::net::IpAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tracing::{debug, info};

type DeviceProbeResult = (
    IpAddr,
    Option<netbios::NetbiosInfo>,
    Option<snmp::SnmpInfo>,
    Option<http_probe::HttpProbeResult>,
    Option<tls_probe::TlsCertInfo>,
);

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

pub type ProgressCallback = Arc<dyn Fn(&str, usize, &str) + Send + Sync>;

/// Main scanner that orchestrates all discovery methods
pub struct Scanner {
    interface: NetworkInterface,
    config: ScanConfig,
    progress: Option<ProgressCallback>,
    cancel: Option<Arc<AtomicBool>>,
}

impl Scanner {
    pub fn new(interface: NetworkInterface) -> Self {
        Self {
            interface,
            config: ScanConfig::default(),
            progress: None,
            cancel: None,
        }
    }

    pub fn with_config(interface: NetworkInterface, config: ScanConfig) -> Self {
        Self {
            interface,
            config,
            progress: None,
            cancel: None,
        }
    }

    pub fn with_progress(mut self, progress: ProgressCallback) -> Self {
        self.progress = Some(progress);
        self
    }

    pub fn with_cancel(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = Some(cancel);
        self
    }

    fn report(&self, phase: &str, discovered: usize, message: &str) {
        if let Some(cb) = &self.progress {
            cb(phase, discovered, message);
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .map(|c| c.load(Ordering::SeqCst))
            .unwrap_or(false)
    }

    fn check_cancelled(&self) -> Result<()> {
        if self.is_cancelled() {
            anyhow::bail!("Scan cancelled");
        }
        Ok(())
    }

    /// Perform a full network scan: ARP + ICMP + reverse DNS
    pub async fn full_scan(&self) -> Result<Vec<Device>> {
        self.check_cancelled()?;
        // 1. Device discovery — try raw-socket ARP first, fall back to rootless
        let mut devices = match arp::scan_subnet(&self.interface).await {
            Ok(devices) if !devices.is_empty() => devices,
            Ok(_) => {
                info!("Raw ARP scan found no devices, trying rootless scan");
                arp::scan_subnet_no_root(&self.interface)
                    .await
                    .unwrap_or_default()
            }
            Err(e) => {
                info!("ARP scan failed ({}), falling back to rootless scan", e);
                arp::scan_subnet_no_root(&self.interface).await?
            }
        };

        self.check_cancelled()?;
        self.report(
            "discovery",
            devices.len(),
            &format!(
                "Found {} device(s) via ARP, running ICMP sweep...",
                devices.len()
            ),
        );

        // 2. ICMP ping sweep for any missed hosts
        let ping_results =
            icmp::ping_sweep_with_timeout(&self.interface, self.config.scan_timeout_ms).await?;
        self.check_cancelled()?;
        self.report(
            "discovery",
            devices.len(),
            &format!("ICMP sweep: {} host(s) responded", ping_results.len()),
        );

        // Merge ping results into device list
        for (ip, rtt, ttl) in ping_results {
            if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
                // Update existing device with ping RTT and OS guess from TTL
                device.rtt_ms = Some(rtt);
                if device.os_guess.is_none() {
                    device.os_guess = icmp::guess_os_from_ttl(ttl);
                }
            } else {
                let mut device = Device::new(ip);
                device.os_guess = icmp::guess_os_from_ttl(ttl);
                device.status = DeviceStatus::Online;
                device.rtt_ms = Some(rtt);
                device.is_gateway = self.interface.gateway == Some(ip);
                devices.push(device);
            }
        }

        // Enrich devices that only answered ICMP with MACs from the ARP cache.
        arp::enrich_macs_from_cache(&mut devices);

        // 3. Reverse DNS for hostnames (concurrent, 3s per-lookup timeout)
        let dns_futs: Vec<_> = devices
            .iter()
            .filter(|d| d.hostname.is_none())
            .map(|d| async move {
                let result = tokio::time::timeout(
                    std::time::Duration::from_secs(3),
                    dns::reverse_lookup(d.ip),
                )
                .await;
                (d.ip, result.ok().and_then(|r| r.ok()))
            })
            .collect();
        let dns_results = join_all(dns_futs).await;
        for (ip, name) in dns_results {
            if let Some(hostname) = name {
                if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
                    device.hostname = Some(hostname);
                }
            }
        }

        // 4. mDNS service discovery — enrich existing devices with hostname + model
        let mut mdns_agent_endpoints = Vec::new();
        if let Ok(mdns_services) = mdns::discover_services().await {
            for svc in &mdns_services {
                if let Some(endpoint) = agent::endpoint_from_mdns_service(svc) {
                    debug!("mDNS OpenFing Agent at {}:{}", endpoint.ip, endpoint.port);
                    mdns_agent_endpoints.push(endpoint);
                }
                if let Some(ip_str) = &svc.ip {
                    if let Ok(ip) = ip_str.parse::<IpAddr>() {
                        if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
                            if device.hostname.is_none() {
                                device.hostname = Some(svc.hostname.clone());
                            }
                            // Extract model from mDNS TXT records
                            if device.device_model.is_none() {
                                if let Some(model) = mdns::extract_model_from_service(svc) {
                                    debug!("mDNS model for {}: {}", ip, model);
                                    device.device_model = Some(model);
                                }
                            }
                            // AirPlay/HomeKit TXT deviceid often embeds the MAC address
                            if device.mac.is_none() {
                                if let Some(mac) = mdns::extract_mac_from_service(svc) {
                                    device.mac = Some(MacAddress::new(&mac));
                                }
                            }
                            // mDNS TXT records may also expose the manufacturer
                            if device.vendor.is_none() {
                                if let Some(vendor) = mdns::extract_vendor_from_service(svc) {
                                    debug!("mDNS vendor for {}: {}", ip, vendor);
                                    device.vendor = Some(vendor);
                                }
                            }
                        }
                    }
                }
            }
        }

        // 4b. DHCP lease discovery — enrich existing devices + find DHCP-only hosts
        {
            let dhcp_new = dhcp::enrich_from_dhcp(&mut devices, &self.interface);
            if !dhcp_new.is_empty() {
                debug!(
                    "DHCP discovered {} new devices not found by ARP/ICMP",
                    dhcp_new.len()
                );
                devices.extend(dhcp_new);
            }
        }

        // 4c. SSDP/UPnP discovery — find UPnP devices and enrich
        if let Ok(ssdp_devices) = ssdp::discover_devices().await {
            for ssdp_dev in &ssdp_devices {
                if let Some(info) = &ssdp_dev.info {
                    if let Some(device) = devices.iter_mut().find(|d| d.ip == ssdp_dev.ip) {
                        if device.upnp_friendly_name.is_none() {
                            device.upnp_friendly_name = info.friendly_name.clone();
                        }
                        if device.upnp_model_name.is_none() {
                            device.upnp_model_name = info.model_name.clone();
                        }
                        if device.upnp_device_type.is_none() {
                            device.upnp_device_type = info.device_type.clone();
                        }
                        // Use UPnP model name as device_model if not already set
                        if device.device_model.is_none() {
                            if let Some(model) = &info.model_name {
                                let model_str = if let Some(mfr) = &info.manufacturer {
                                    format!("{mfr} {model}")
                                } else {
                                    model.clone()
                                };
                                debug!("UPnP model for {}: {}", ssdp_dev.ip, model_str);
                                device.device_model = Some(model_str);
                            }
                        }
                        // Use UPnP hostname if available
                        if device.hostname.is_none() {
                            if let Some(name) = &info.friendly_name {
                                device.hostname = Some(name.clone());
                            }
                        }
                        // Vendor from UPnP manufacturer or SERVER header
                        if device.vendor.is_none() {
                            if let Some(mfr) = &info.manufacturer {
                                device.vendor = Some(mfr.clone());
                            } else if let Some(server) = &ssdp_dev.server {
                                device.vendor = crate::fingerprint::infer_vendor_from_text(server);
                            }
                        }
                    }
                }
            }
        }

        self.check_cancelled()?;
        self.report(
            "ports",
            devices.len(),
            &format!("Port scanning {} device(s)...", devices.len()),
        );

        // 5. TCP + UDP port scan all remote devices in parallel
        let config = self.config.clone();
        let iface_ip = self.interface.ip;

        let scan_concurrency = config.port_scan_concurrency;
        let extended_ports = config.use_extended_ports;

        // Separate local device (quick scan) from remote devices (parallel scan)
        for device in &mut devices {
            if device.ip == iface_ip {
                let tcp_ports = if extended_ports {
                    port::scan_ports_with_concurrency(
                        device.ip,
                        port::EXTENDED_PORTS,
                        scan_concurrency,
                    )
                    .await
                    .unwrap_or_default()
                } else {
                    port::scan_common_ports_with_concurrency(device.ip, scan_concurrency)
                        .await
                        .unwrap_or_default()
                };
                let mut open_ports = tcp_ports;
                if let Ok(udp_ports) = port::scan_udp_ports(device.ip, port::COMMON_UDP_PORTS).await
                {
                    open_ports.extend(udp_ports.into_iter().filter(|p| p.state == PortState::Open));
                }
                device.open_ports = open_ports;
                device.services = port::identify_services(&device.open_ports);
            }
        }

        // Scan remote devices concurrently (TCP + UDP per device, multiple devices in parallel)
        let remote_ips: Vec<IpAddr> = devices
            .iter()
            .filter(|d| d.ip != iface_ip)
            .map(|d| d.ip)
            .collect();

        use futures::stream::StreamExt;
        let scan_results: Vec<(IpAddr, Vec<Port>)> =
            futures::stream::iter(remote_ips.into_iter().map(|ip| async move {
                let mut ports = if extended_ports {
                    port::scan_ports_with_concurrency(ip, port::EXTENDED_PORTS, scan_concurrency)
                        .await
                        .unwrap_or_default()
                } else {
                    port::scan_common_ports_with_concurrency(ip, scan_concurrency)
                        .await
                        .unwrap_or_default()
                };
                if let Ok(udp_ports) = port::scan_udp_ports(ip, port::COMMON_UDP_PORTS).await {
                    ports.extend(udp_ports.into_iter().filter(|p| p.state == PortState::Open));
                }
                (ip, ports)
            }))
            .buffer_unordered(16)
            .collect()
            .await;

        // Apply scan results back to devices
        for (ip, ports) in scan_results {
            if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
                device.open_ports = ports;
                device.services = port::identify_services(&device.open_ports);
            }
        }

        self.check_cancelled()?;
        self.report(
            "probe",
            devices.len(),
            &format!("Probing {} device(s) for services...", devices.len()),
        );

        // 6. Extended probes — run concurrently across all remote devices
        let probe_ips: Vec<(IpAddr, bool)> = devices
            .iter()
            .filter(|d| d.ip != iface_ip)
            .map(|d| {
                let has_http = d.open_ports.iter().any(|p| {
                    matches!(p.number, 80 | 443 | 8080 | 8443 | 8000 | 8888)
                        && p.protocol == Protocol::TCP
                });
                (d.ip, has_http || d.is_gateway)
            })
            .collect();

        let probe_results: Vec<DeviceProbeResult> =
            futures::stream::iter(probe_ips.into_iter().map(|(ip, try_http)| async move {
                let (nb, snmp, http, tls) = tokio::join!(
                    netbios::query_netbios_name(ip),
                    snmp::query_snmp(ip),
                    async {
                        if try_http {
                            http_probe::probe_http_ports(ip).await
                        } else {
                            None
                        }
                    },
                    async {
                        if try_http {
                            tls_probe::probe_https_cert_ports(ip).await
                        } else {
                            None
                        }
                    },
                );
                (ip, nb, snmp, http, tls)
            }))
            .buffer_unordered(16)
            .collect()
            .await;

        // Apply probe results
        for (ip, nb, snmp_info, http, tls) in probe_results {
            if let Some(device) = devices.iter_mut().find(|d| d.ip == ip) {
                if let Some(nb) = nb {
                    if device.hostname.is_none() {
                        device.hostname = Some(nb.name.clone());
                    }
                    device.netbios_name = Some(nb.name);
                }
                if let Some(info) = snmp_info {
                    device.snmp_sys_descr = info.sys_descr;
                }
                if let Some(h) = http {
                    if device.device_model.is_none() {
                        if let Some(title) = &h.title {
                            if !title.is_empty() {
                                device.device_model = Some(title.clone());
                            }
                        }
                    }
                    device.http_server = h.server;
                    device.http_title = h.title;
                }
                if let Some(cert) = tls {
                    apply_tls_cert(device, cert);
                }
            }
        }

        // Mark gateway
        for device in &mut devices {
            if self.interface.gateway == Some(device.ip) {
                device.is_gateway = true;
            }
        }

        // Add local machine if not already discovered
        let iface_ip = self.interface.ip;
        if !devices.iter().any(|d| d.ip == iface_ip) {
            let iface_mac = self.interface.mac.as_ref().and_then(|s| {
                if s.is_empty() {
                    None
                } else {
                    Some(MacAddress::new(s))
                }
            });

            // Get hostname from OS
            let hostname = get_local_hostname();

            #[cfg(any(target_os = "linux", target_os = "android"))]
            let os_guess = Some("Linux".to_string());
            #[cfg(target_os = "macos")]
            let os_guess = Some("macOS".to_string());
            #[cfg(target_os = "windows")]
            let os_guess = Some("Windows".to_string());
            #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
            let os_guess = None;

            let mut local_device = Device::new(iface_ip);
            local_device.mac = iface_mac;
            local_device.hostname = hostname;
            local_device.os_guess = os_guess;
            local_device.status = DeviceStatus::Online;
            local_device.rtt_ms = Some(0.0);
            local_device.is_gateway = self.interface.gateway == Some(iface_ip);
            local_device.is_local = true;

            // Quick port scan on localhost for service detection
            let tcp_ports = if extended_ports {
                port::scan_ports_with_concurrency(iface_ip, port::EXTENDED_PORTS, scan_concurrency)
                    .await
                    .unwrap_or_default()
            } else {
                port::scan_common_ports_with_concurrency(iface_ip, scan_concurrency)
                    .await
                    .unwrap_or_default()
            };
            let mut open_ports = tcp_ports;
            if let Ok(udp_ports) = port::scan_udp_ports(iface_ip, port::COMMON_UDP_PORTS).await {
                open_ports.extend(udp_ports.into_iter().filter(|p| p.state == PortState::Open));
            }
            local_device.open_ports = open_ports;
            local_device.services = port::identify_services(&local_device.open_ports);

            devices.push(local_device);
        } else {
            // Mark existing local device
            for device in &mut devices {
                if device.ip == iface_ip {
                    device.is_local = true;
                }
            }
        }

        // 7. OpenFing Agent discovery + assisted enrichment. Runs last so it
        // can mark agent hosts, fetch richer device observations from agents
        // and fill gaps in rootless scans (notably on Android).
        self.check_cancelled()?;
        agent::discover_and_enrich(&mut devices, &self.interface, &mdns_agent_endpoints).await;

        self.check_cancelled()?;
        self.report("done", devices.len(), "Scan complete");
        Ok(devices)
    }

    /// Scan a single host: port scan + service detection
    pub async fn scan_host(&self, ip: IpAddr) -> Result<Device> {
        self.check_cancelled()?;
        let mut device = Device::new(ip);
        device.is_gateway = self.interface.gateway == Some(ip);
        device.is_local = self.interface.ip == ip;

        // Ping first (get RTT + TTL for OS fingerprinting). A failed ping does
        // not mean the host is offline — many devices drop ICMP, so still run
        // the port scan below and decide liveness from the combined results.
        let ping_ok = match icmp::ping_with_ttl(ip).await {
            Ok((rtt, ttl)) => {
                device.rtt_ms = Some(rtt);
                device.status = DeviceStatus::Online;
                device.os_guess = icmp::guess_os_from_ttl(ttl);
                true
            }
            Err(_) => false,
        };

        // TCP port scan (common or extended based on config)
        let tcp_ports = if self.config.use_extended_ports {
            port::scan_ports_with_concurrency(
                ip,
                port::EXTENDED_PORTS,
                self.config.port_scan_concurrency,
            )
            .await?
        } else {
            port::scan_common_ports_with_concurrency(ip, self.config.port_scan_concurrency).await?
        };
        device.open_ports = tcp_ports;

        // UDP port scan — only keep confirmed open ports in open_ports
        if let Ok(udp_ports) = port::scan_udp_ports(ip, port::COMMON_UDP_PORTS).await {
            device
                .open_ports
                .extend(udp_ports.into_iter().filter(|p| p.state == PortState::Open));
        }

        let has_open_ports = !device.open_ports.is_empty();
        if ping_ok || has_open_ports {
            device.status = DeviceStatus::Online;
        } else {
            device.status = DeviceStatus::Offline;
        }

        // Identify services from ports
        device.services = port::identify_services(&device.open_ports);

        // Reverse DNS
        if let Ok(name) = dns::reverse_lookup(ip).await {
            device.hostname = Some(name);
        }

        // Run extended probes concurrently — skip probes when the host appears
        // completely silent to keep offline scans fast.
        let (netbios_result, snmp_result, http_result, tls_result) = if ping_ok || has_open_ports {
            tokio::join!(
                netbios::query_netbios_name(ip),
                snmp::query_snmp(ip),
                http_probe::probe_http_ports(ip),
                tls_probe::probe_https_cert_ports(ip),
            )
        } else {
            (None, None, None, None)
        };

        // Apply NetBIOS results
        if let Some(nb) = netbios_result {
            debug!("NetBIOS on {}: name={}", ip, nb.name);
            if device.hostname.is_none() {
                device.hostname = Some(nb.name.clone());
            }
            device.netbios_name = Some(nb.name);
        }

        // Apply SNMP results
        if let Some(snmp_info) = snmp_result {
            debug!("SNMP on {}: sysDescr={:?}", ip, snmp_info.sys_descr);
            device.snmp_sys_descr = snmp_info.sys_descr;
        }

        // Apply HTTP probe results
        if let Some(http) = http_result {
            debug!(
                "HTTP probe on {}: server={:?}, title={:?}",
                ip, http.server, http.title
            );
            device.http_server = http.server;
            device.http_title = http.title;
        }

        // Apply TLS certificate hints (vendor/model) when the device exposes HTTPS
        if let Some(cert) = tls_result {
            apply_tls_cert(&mut device, cert);
        }

        // Mark the host if it runs openfing-agent (also enriches runtime info).
        agent::mark_host_if_agent(&mut device).await;

        Ok(device)
    }
}

/// Apply vendor/model hints extracted from a device's TLS certificate.
fn apply_tls_cert(device: &mut Device, cert: tls_probe::TlsCertInfo) {
    if device.vendor.is_none() {
        let text = cert.vendor_text();
        if !text.is_empty() {
            device.vendor = crate::fingerprint::infer_vendor_from_text(&text);
        }
    }
    if device.device_model.is_none() {
        if let Some(model) = cert.model_hint(device.ip) {
            debug!("TLS model hint for {}: {}", device.ip, model);
            device.device_model = Some(model);
        }
    }
}

/// Get the local machine's hostname from the OS
fn get_local_hostname() -> Option<String> {
    // Try libc gethostname first (works on Linux, macOS, etc.)
    #[cfg(unix)]
    {
        let mut buf = [0u8; 256];
        let ret = unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) };
        if ret == 0 {
            let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
            if let Ok(s) = std::str::from_utf8(&buf[..len]) {
                let h = s.trim();
                if !h.is_empty() && h != "(none)" {
                    return Some(h.to_string());
                }
            }
        }
    }

    // Fallback: read /etc/hostname
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        if let Ok(h) = std::fs::read_to_string("/etc/hostname") {
            let h = h.trim();
            if !h.is_empty() {
                return Some(h.to_string());
            }
        }
    }

    // Fallback: hostname command
    if let Ok(output) = std::process::Command::new("hostname").output() {
        if let Ok(s) = String::from_utf8(output.stdout) {
            let h = s.trim();
            if !h.is_empty() {
                return Some(h.to_string());
            }
        }
    }

    None
}

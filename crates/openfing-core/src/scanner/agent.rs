//! OpenFing Agent discovery (mDNS + HTTP identity) and assisted scan enrichment.
//!
//! A headless `openfing-agent` advertises `_openfing-agent._tcp.local.` and
//! exposes a public identity document at `/.well-known/openfing-agent`.
//! Scanners use that public identity to mark agent hosts, and when the local
//! agent API is readable (`GET /api/v1/devices`), merge its richer ARP/OUI
//! observations so rootless scans (Android) get accurate MACs, vendors,
//! hostnames and devices that would otherwise be missed.

use crate::model::{Device, DeviceStatus, DeviceType, MacAddress, NetworkInterface, Port};
use crate::scanner::mdns::MdnsService;
use crate::scanner::port;
use anyhow::{Context, Result};
use futures::stream::{self, StreamExt};
use mdns_sd::{ServiceDaemon, ServiceInfo};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;
use tracing::debug;

pub const AGENT_SERVICE_TYPE: &str = "_openfing-agent._tcp.local.";
pub const AGENT_IDENTITY_PATH: &str = "/.well-known/openfing-agent";
pub const DEFAULT_AGENT_API_PORT: u16 = 9821;

const IDENTITY_TIMEOUT_MS: u64 = 750;
const FETCH_TIMEOUT_MS: u64 = 1500;

/// Public identity returned by an OpenFing Agent.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentIdentity {
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub agent_id: String,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub interface: Option<String>,
    #[serde(default)]
    pub api_port: Option<u16>,
    #[serde(default)]
    pub api_key_required: Option<bool>,
}

impl AgentIdentity {
    pub fn is_openfing_agent(&self) -> bool {
        self.app == "openfing-agent" && !self.agent_id.is_empty()
    }
}

/// A discovered agent endpoint, optionally populated from mDNS TXT records
/// before the HTTP identity probe confirms it.
#[derive(Debug, Clone)]
pub struct AgentEndpoint {
    pub ip: IpAddr,
    pub port: u16,
    pub agent_id: String,
    pub version: Option<String>,
    pub name: Option<String>,
    pub platform: Option<String>,
}

impl AgentEndpoint {
    fn from_identity(ip: IpAddr, port: u16, identity: &AgentIdentity) -> Self {
        Self {
            ip,
            port,
            agent_id: identity.agent_id.clone(),
            version: Some(identity.version.clone()).filter(|v| !v.is_empty()),
            name: identity.name.clone(),
            platform: identity.platform.clone(),
        }
    }
}

/// Advertise an OpenFing Agent over mDNS for the lifetime of the daemon.
pub struct AgentAdvertiser {
    daemon: ServiceDaemon,
    fullname: String,
}

impl AgentAdvertiser {
    pub fn start(
        instance_name: &str,
        host_name: &str,
        ip: IpAddr,
        port: u16,
        properties: HashMap<String, String>,
    ) -> Result<Self> {
        let daemon = ServiceDaemon::new().context("failed to create mDNS daemon")?;
        let info = ServiceInfo::new(
            AGENT_SERVICE_TYPE,
            instance_name,
            host_name,
            ip,
            port,
            properties,
        )
        .context("failed to build mDNS service info")?;
        let fullname = info.get_fullname().to_string();
        daemon
            .register(info)
            .context("failed to register mDNS service")?;
        Ok(Self { daemon, fullname })
    }
}

impl Drop for AgentAdvertiser {
    fn drop(&mut self) {
        let _ = self.daemon.unregister(&self.fullname);
        let _ = self.daemon.shutdown();
    }
}

/// Extract an agent endpoint from an mDNS `_openfing-agent._tcp` service.
pub fn endpoint_from_mdns_service(svc: &MdnsService) -> Option<AgentEndpoint> {
    if !svc.service_type.to_lowercase().contains("_openfing-agent") {
        return None;
    }
    let ip: IpAddr = svc.ip.as_deref()?.parse().ok()?;
    let get = |key: &str| -> Option<String> {
        svc.properties
            .iter()
            .find(|(k, v)| k.eq_ignore_ascii_case(key) && !v.is_empty())
            .map(|(_, v)| v.trim().to_string())
    };
    let agent_id = get("agent_id")?;
    if agent_id.is_empty() {
        return None;
    }
    let port = if svc.port == 0 {
        DEFAULT_AGENT_API_PORT
    } else {
        svc.port
    };
    Some(AgentEndpoint {
        ip,
        port,
        agent_id,
        version: get("version"),
        name: get("name"),
        platform: get("platform"),
    })
}

fn http_base(ip: IpAddr, port: u16) -> String {
    match ip {
        IpAddr::V6(_) => format!("http://[{ip}]:{port}"),
        IpAddr::V4(_) => format!("http://{ip}:{port}"),
    }
}

fn build_client() -> reqwest::Client {
    reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_millis(FETCH_TIMEOUT_MS))
        .user_agent(format!("openfing-scanner/{}", env!("CARGO_PKG_VERSION")))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

/// Probe the public identity endpoint on one host/port.
pub async fn probe_identity_with_client(
    client: &reqwest::Client,
    ip: IpAddr,
    port: u16,
) -> Option<AgentIdentity> {
    let url = format!("{}{}", http_base(ip, port), AGENT_IDENTITY_PATH);
    let response = client
        .get(url)
        .timeout(Duration::from_millis(IDENTITY_TIMEOUT_MS))
        .send()
        .await
        .ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body = response.text().await.ok()?;
    let identity: AgentIdentity = serde_json::from_str(&body).ok()?;
    if identity.is_openfing_agent() {
        Some(identity)
    } else {
        None
    }
}

/// Probe a host for the public OpenFing Agent identity.
pub async fn probe_identity(ip: IpAddr, port: u16) -> Option<AgentIdentity> {
    let client = build_client();
    probe_identity_with_client(&client, ip, port).await
}

fn ip_in_interface_subnet(ip: IpAddr, interface: &NetworkInterface) -> bool {
    match (ip, interface.ip, interface.netmask) {
        (IpAddr::V4(ip), IpAddr::V4(net), IpAddr::V4(mask)) => {
            let mask = u32::from(mask);
            (u32::from(ip) & mask) == (u32::from(net) & mask)
        }
        _ => true,
    }
}

fn apply_identity(device: &mut Device, identity: &AgentIdentity) {
    device.is_openfing_agent = true;
    device.agent_id = Some(identity.agent_id.clone());
    if !identity.version.trim().is_empty() {
        device.agent_version = Some(identity.version.trim().to_string());
    }
}

fn apply_endpoint_fields(device: &mut Device, endpoint: &AgentEndpoint) {
    device.is_openfing_agent = true;
    if !endpoint.agent_id.trim().is_empty() {
        device.agent_id = Some(endpoint.agent_id.clone());
    }
    if let Some(version) = endpoint.version.as_deref().filter(|v| !v.trim().is_empty()) {
        device.agent_version = Some(version.trim().to_string());
    }
}

fn ensure_device<'a>(
    devices: &'a mut Vec<Device>,
    ip: IpAddr,
    interface: &NetworkInterface,
) -> &'a mut Device {
    if let Some(pos) = devices.iter().position(|d| d.ip == ip) {
        return &mut devices[pos];
    }
    let mut device = Device::new(ip);
    device.status = DeviceStatus::Online;
    device.is_gateway = interface.gateway == Some(ip);
    device.is_local = interface.ip == ip;
    devices.push(device);
    devices.last_mut().expect("just pushed device")
}

#[derive(Debug, Default, Deserialize)]
struct AgentDeviceDto {
    ip: String,
    #[serde(default)]
    mac: Option<String>,
    #[serde(default)]
    hostname: Option<String>,
    #[serde(default)]
    vendor: Option<String>,
    #[serde(default)]
    device_type: Option<String>,
    #[serde(default)]
    os_guess: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    rtt_ms: Option<f64>,
    #[serde(default)]
    is_gateway: Option<bool>,
    #[serde(default)]
    open_ports: Vec<serde_json::Value>,
    #[serde(default)]
    netbios_name: Option<String>,
    #[serde(default)]
    snmp_sys_descr: Option<String>,
    #[serde(default)]
    upnp_friendly_name: Option<String>,
    #[serde(default)]
    upnp_model_name: Option<String>,
    #[serde(default)]
    upnp_device_type: Option<String>,
    #[serde(default)]
    http_server: Option<String>,
    #[serde(default)]
    http_title: Option<String>,
    #[serde(default)]
    device_model: Option<String>,
}

fn parse_dto_device_type(s: Option<&str>) -> DeviceType {
    match s.unwrap_or("").to_lowercase().as_str() {
        "router" => DeviceType::Router,
        "desktop" => DeviceType::Desktop,
        "laptop" => DeviceType::Laptop,
        "smartphone" => DeviceType::Smartphone,
        "tablet" => DeviceType::Tablet,
        "smarttv" | "smart tv" | "smart_tv" => DeviceType::SmartTV,
        "printer" => DeviceType::Printer,
        "iot" | "iot device" => DeviceType::IoT,
        "camera" => DeviceType::Camera,
        "gameconsole" | "game console" | "game_console" => DeviceType::GameConsole,
        "server" => DeviceType::Server,
        "networkdevice" | "network device" | "network_device" => DeviceType::NetworkDevice,
        "wearable" => DeviceType::Wearable,
        "speaker" => DeviceType::Speaker,
        "nas" => DeviceType::NAS,
        _ => DeviceType::Unknown,
    }
}

fn dto_to_device(dto: AgentDeviceDto) -> Option<Device> {
    let ip: IpAddr = dto.ip.parse().ok()?;
    let mut device = Device::new(ip);
    device.mac = dto.mac.as_deref().and_then(MacAddress::try_new);
    device.hostname = dto.hostname;
    device.vendor = dto.vendor;
    device.device_type = parse_dto_device_type(dto.device_type.as_deref());
    device.os_guess = dto.os_guess;
    device.status = match dto.status.as_deref().map(str::to_lowercase).as_deref() {
        Some("online") => DeviceStatus::Online,
        Some("offline") => DeviceStatus::Offline,
        _ => DeviceStatus::Unknown,
    };
    device.rtt_ms = dto.rtt_ms;
    device.is_gateway = dto.is_gateway.unwrap_or(false);
    device.is_local = false;
    device.open_ports = dto
        .open_ports
        .into_iter()
        .filter_map(|v| serde_json::from_value::<Port>(v).ok())
        .collect();
    device.open_ports.sort_by_key(|p| p.number);
    device.services = port::identify_services(&device.open_ports);
    device.netbios_name = dto.netbios_name;
    device.snmp_sys_descr = dto.snmp_sys_descr;
    device.upnp_friendly_name = dto.upnp_friendly_name;
    device.upnp_model_name = dto.upnp_model_name;
    device.upnp_device_type = dto.upnp_device_type;
    device.http_server = dto.http_server;
    device.http_title = dto.http_title;
    device.device_model = dto.device_model;
    Some(device)
}

#[derive(Debug, Deserialize)]
struct AgentDevicesResponse {
    #[serde(default)]
    devices: Vec<serde_json::Value>,
}

async fn fetch_agent_devices(
    client: &reqwest::Client,
    ip: IpAddr,
    port: u16,
) -> Option<Vec<Device>> {
    let url = format!("{}/api/v1/devices", http_base(ip, port));
    let response = client.get(url).send().await.ok()?;
    if !response.status().is_success() {
        debug!(
            "Agent {}:{} device list unavailable (HTTP {})",
            ip,
            port,
            response.status()
        );
        return None;
    }
    let body = response.text().await.ok()?;
    let parsed: AgentDevicesResponse = serde_json::from_str(&body).ok()?;
    let devices = parsed
        .devices
        .into_iter()
        .filter_map(|v| serde_json::from_value::<AgentDeviceDto>(v).ok())
        .filter_map(dto_to_device)
        .collect();
    Some(devices)
}

/// Merge fields observed by a full-featured OpenFing Agent into a local
/// scanner result without clobbering better/local data.
fn merge_agent_device(local: &mut Device, remote: &Device) {
    // Adopt the agent-observed MAC when we have none; also prefer a
    // globally-administered (real) MAC from the agent over a randomized/local
    // MAC seen by rootless probes.
    let remote_has_real_mac = remote
        .mac
        .as_ref()
        .map(|m| !m.is_locally_administered())
        .unwrap_or(false);
    let local_has_randomized_mac = local
        .mac
        .as_ref()
        .map(|m| m.is_locally_administered())
        .unwrap_or(false);
    let should_adopt_mac = local.mac.is_none() || (local_has_randomized_mac && remote_has_real_mac);
    if should_adopt_mac {
        local.mac = remote.mac.clone();
    }
    if local.vendor.is_none() {
        local.vendor = remote.vendor.clone();
    }
    if local.hostname.is_none() {
        local.hostname = remote.hostname.clone();
    }
    if local.device_type == DeviceType::Unknown && remote.device_type != DeviceType::Unknown {
        local.device_type = remote.device_type.clone();
    }
    if local.os_guess.is_none() {
        local.os_guess = remote.os_guess.clone();
    }
    if local.device_model.is_none() {
        local.device_model = remote.device_model.clone();
    }
    if local.netbios_name.is_none() {
        local.netbios_name = remote.netbios_name.clone();
    }
    if local.snmp_sys_descr.is_none() {
        local.snmp_sys_descr = remote.snmp_sys_descr.clone();
    }
    if local.upnp_friendly_name.is_none() {
        local.upnp_friendly_name = remote.upnp_friendly_name.clone();
    }
    if local.upnp_model_name.is_none() {
        local.upnp_model_name = remote.upnp_model_name.clone();
    }
    if local.upnp_device_type.is_none() {
        local.upnp_device_type = remote.upnp_device_type.clone();
    }
    if local.http_server.is_none() {
        local.http_server = remote.http_server.clone();
    }
    if local.http_title.is_none() {
        local.http_title = remote.http_title.clone();
    }
    if local.rtt_ms.is_none() {
        local.rtt_ms = remote.rtt_ms;
    }
    if remote.is_gateway {
        local.is_gateway = true;
    }
    let mut ports_changed = false;
    for remote_port in &remote.open_ports {
        if !local
            .open_ports
            .iter()
            .any(|p| p.number == remote_port.number && p.protocol == remote_port.protocol)
        {
            local.open_ports.push(remote_port.clone());
            ports_changed = true;
        }
    }
    if ports_changed || (local.services.is_empty() && !local.open_ports.is_empty()) {
        local.open_ports.sort_by_key(|p| p.number);
        local.services = port::identify_services(&local.open_ports);
    }
    if local.status != DeviceStatus::Online && remote.status == DeviceStatus::Online {
        local.status = DeviceStatus::Online;
    }
}

fn mark_endpoint(
    devices: &mut Vec<Device>,
    endpoint: &AgentEndpoint,
    interface: &NetworkInterface,
) {
    if !ip_in_interface_subnet(endpoint.ip, interface) {
        return;
    }
    let device = ensure_device(devices, endpoint.ip, interface);
    apply_endpoint_fields(device, endpoint);
}

fn mark_live_identity(
    devices: &mut Vec<Device>,
    ip: IpAddr,
    identity: &AgentIdentity,
    interface: &NetworkInterface,
) {
    if !ip_in_interface_subnet(ip, interface) {
        return;
    }
    let device = ensure_device(devices, ip, interface);
    apply_identity(device, identity);
}

/// Discover OpenFing Agents on the LAN, mark their hosts, and merge their
/// richer device observations into the current scan result.
pub async fn discover_and_enrich(
    devices: &mut Vec<Device>,
    interface: &NetworkInterface,
    mdns_endpoints: &[AgentEndpoint],
) {
    let client = build_client();

    for endpoint in mdns_endpoints {
        mark_endpoint(devices, endpoint, interface);
    }

    let mut candidates: Vec<(IpAddr, u16)> = devices
        .iter()
        .map(|d| (d.ip, DEFAULT_AGENT_API_PORT))
        .collect();
    for endpoint in mdns_endpoints {
        if !candidates
            .iter()
            .any(|(ip, port)| *ip == endpoint.ip && *port == endpoint.port)
        {
            candidates.push((endpoint.ip, endpoint.port));
        }
    }
    if candidates.is_empty() {
        return;
    }

    let probe_results: Vec<(IpAddr, u16, Option<AgentIdentity>)> =
        stream::iter(candidates.into_iter().map(|(ip, port)| {
            let client = client.clone();
            async move {
                let identity = probe_identity_with_client(&client, ip, port).await;
                (ip, port, identity)
            }
        }))
        .buffer_unordered(16)
        .collect()
        .await;

    let mut live_agents: Vec<(IpAddr, u16, AgentIdentity)> = Vec::new();
    for (ip, port, identity) in probe_results {
        if let Some(identity) = identity {
            if identity.is_openfing_agent() {
                debug!(
                    "Discovered OpenFing Agent {} v{} at {}:{}",
                    identity.agent_id, identity.version, ip, port
                );
                if let Some(required) = identity.api_key_required {
                    if required {
                        debug!(
                            "Agent {}:{} requires an API key; marking host only",
                            ip, port
                        );
                    }
                }
                mark_live_identity(devices, ip, &identity, interface);
                live_agents.push((ip, port, identity));
            }
        }
    }

    if live_agents.is_empty() {
        return;
    }

    let live_endpoints: Vec<(IpAddr, u16)> = live_agents
        .iter()
        .map(|(ip, port, _identity)| (*ip, *port))
        .collect();
    let fetch_results: Vec<(IpAddr, Option<Vec<Device>>)> = stream::iter(live_endpoints)
        .map(|(ip, port)| {
            let client = client.clone();
            async move {
                let devices = fetch_agent_devices(&client, ip, port).await;
                (ip, devices)
            }
        })
        .buffer_unordered(4)
        .collect()
        .await;

    for (agent_ip, remote_devices) in fetch_results {
        let Some(remote_devices) = remote_devices else {
            continue;
        };
        let mut added = 0usize;
        for remote in &remote_devices {
            if remote.status != DeviceStatus::Online {
                continue;
            }
            if !ip_in_interface_subnet(remote.ip, interface) {
                continue;
            }
            if let Some(local) = devices.iter_mut().find(|d| d.ip == remote.ip) {
                merge_agent_device(local, remote);
            } else {
                let mut new_device = remote.clone();
                new_device.status = DeviceStatus::Online;
                new_device.is_local = remote.ip == interface.ip;
                new_device.is_gateway = remote.is_gateway || interface.gateway == Some(remote.ip);
                new_device.is_openfing_agent = false;
                new_device.agent_id = None;
                new_device.agent_version = None;
                new_device.custom_name = None;
                new_device.notes = None;
                devices.push(new_device);
                added += 1;
            }
        }
        if added > 0 {
            debug!(
                "OpenFing Agent {} contributed {} additional device(s)",
                agent_ip, added
            );
        }
    }

    // Re-apply markers so enrichment can never clear the agent host marker.
    for (ip, port, identity) in &live_agents {
        let endpoint = AgentEndpoint::from_identity(*ip, *port, identity);
        mark_endpoint(devices, &endpoint, interface);
        mark_live_identity(devices, *ip, identity, interface);
    }
    for endpoint in mdns_endpoints {
        mark_endpoint(devices, endpoint, interface);
    }
}

/// Mark a single host as an agent when scanning it directly.
pub async fn mark_host_if_agent(device: &mut Device) {
    if let Some(identity) = probe_identity(device.ip, DEFAULT_AGENT_API_PORT).await {
        if identity.is_openfing_agent() {
            apply_identity(device, &identity);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn test_interface() -> NetworkInterface {
        NetworkInterface {
            name: "wlan0".into(),
            ip: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)),
            netmask: IpAddr::V4(Ipv4Addr::new(255, 255, 255, 0)),
            gateway: Some(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 1))),
            mac: None,
            is_up: true,
            is_loopback: false,
            iface_type: crate::model::InterfaceType::Wifi,
        }
    }

    #[test]
    fn mdns_endpoint_extracts_identity() {
        let mut properties = HashMap::new();
        properties.insert("agent_id".to_string(), "abc123".to_string());
        properties.insert("version".to_string(), "0.1.0".to_string());
        let svc = MdnsService {
            name: "openfing-agent-abc123._openfing-agent._tcp.local.".into(),
            service_type: AGENT_SERVICE_TYPE.into(),
            hostname: "board.local.".into(),
            ip: Some("192.168.1.50".into()),
            port: 9821,
            properties,
        };
        let ep = endpoint_from_mdns_service(&svc).expect("endpoint");
        assert_eq!(ep.ip, IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)));
        assert_eq!(ep.port, 9821);
        assert_eq!(ep.agent_id, "abc123");
    }

    #[test]
    fn merge_agent_device_preserves_local_and_fills_missing() {
        let mut local = Device::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)));
        local.mac = Some(MacAddress::new("2A:BB:CC:DD:EE:FF")); // randomized
        local.hostname = Some("phone".into());
        local.device_type = DeviceType::Unknown;
        let mut remote = Device::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 20)));
        remote.mac = Some(MacAddress::new("A4:BB:CC:DD:EE:FF"));
        remote.vendor = Some("Xiaomi".into());
        remote.device_type = DeviceType::Smartphone;
        remote.open_ports = vec![Port {
            number: 80,
            protocol: crate::model::Protocol::TCP,
            state: crate::model::PortState::Open,
            service: Some("http".into()),
            banner: None,
        }];
        merge_agent_device(&mut local, &remote);
        assert_eq!(
            local.mac.as_ref().map(|m| m.0.as_str()),
            Some("A4:BB:CC:DD:EE:FF")
        );
        assert_eq!(local.vendor.as_deref(), Some("Xiaomi"));
        assert_eq!(local.device_type, DeviceType::Smartphone);
        assert_eq!(local.hostname.as_deref(), Some("phone"));
        assert_eq!(local.open_ports.len(), 1);
    }

    #[test]
    fn merge_agent_device_adopts_remote_mac_when_local_missing() {
        let mut local = Device::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 51)));
        assert!(local.mac.is_none());
        let mut remote = Device::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 51)));
        remote.mac = Some(MacAddress::new("CA:8A:D8:12:66:1A"));
        merge_agent_device(&mut local, &remote);
        assert_eq!(
            local.mac.as_ref().map(|m| m.0.as_str()),
            Some("CA:8A:D8:12:66:1A")
        );
    }

    #[test]
    fn mark_endpoint_creates_device_in_subnet() {
        let mut devices = Vec::new();
        let iface = test_interface();
        let endpoint = AgentEndpoint {
            ip: IpAddr::V4(Ipv4Addr::new(192, 168, 1, 50)),
            port: 9821,
            agent_id: "agent1".into(),
            version: Some("0.1.0".into()),
            name: None,
            platform: None,
        };
        mark_endpoint(&mut devices, &endpoint, &iface);
        assert_eq!(devices.len(), 1);
        assert!(devices[0].is_openfing_agent);
        assert_eq!(devices[0].agent_id.as_deref(), Some("agent1"));
    }
}

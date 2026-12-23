use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr};

/// Type of network interface, detected from name patterns
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InterfaceType {
    Wifi,
    Ethernet,
    Loopback,
    Vmware,
    VirtualBox,
    Bridge,
    Tunnel,
    Cellular,
    Docker,
    Wireguard,
    Unknown,
}

impl InterfaceType {
    /// Detect interface type from its name
    pub fn from_name(name: &str) -> Self {
        let lower = name.to_lowercase();
        if lower == "lo" || lower.starts_with("lo") {
            Self::Loopback
        } else if lower.starts_with("wl") || lower.starts_with("ath") || lower.starts_with("ra") {
            Self::Wifi
        } else if lower.starts_with("vmnet") {
            Self::Vmware
        } else if lower.starts_with("vboxnet") || lower.starts_with("veth") {
            Self::VirtualBox
        } else if lower.starts_with("br") || lower.starts_with("bridge") {
            Self::Bridge
        } else if lower.starts_with("tun") || lower.starts_with("tap") {
            Self::Tunnel
        } else if lower.starts_with("wg") || lower.starts_with("wireguard") {
            Self::Wireguard
        } else if lower.starts_with("docker") || lower.starts_with("br-") {
            Self::Docker
        } else if lower.starts_with("rmnet")
            || lower.starts_with("ccmni")
            || lower.starts_with("pdp_ip")
        {
            Self::Cellular
        } else if lower.starts_with("eth") || lower.starts_with("en") || lower.starts_with("em") {
            Self::Ethernet
        } else {
            Self::Unknown
        }
    }
}

/// Information about a network interface
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInterface {
    pub name: String,
    pub ip: IpAddr,
    pub netmask: IpAddr,
    pub gateway: Option<IpAddr>,
    pub mac: Option<String>,
    pub is_up: bool,
    pub is_loopback: bool,
    pub iface_type: InterfaceType,
}

impl NetworkInterface {
    /// Calculate the network address (e.g., 192.168.1.0)
    pub fn network_address(&self) -> IpAddr {
        match (self.ip, self.netmask) {
            (IpAddr::V4(ip), IpAddr::V4(mask)) => {
                let net = u32::from(ip) & u32::from(mask);
                IpAddr::V4(Ipv4Addr::from(net))
            }
            _ => self.ip,
        }
    }

    /// Calculate CIDR prefix length
    pub fn cidr_prefix(&self) -> u8 {
        match self.netmask {
            IpAddr::V4(mask) => u32::from(mask).count_ones() as u8,
            _ => 0,
        }
    }

    /// Estimate the number of hosts in this subnet
    pub fn host_count(&self) -> u32 {
        let prefix = self.cidr_prefix();
        if prefix >= 31 {
            return 1;
        }
        2u32.pow(32 - prefix as u32) - 2
    }
}

/// Complete network information snapshot
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkInfo {
    pub interfaces: Vec<NetworkInterface>,
    pub public_ip: Option<IpAddr>,
    pub dns_servers: Vec<IpAddr>,
    pub ssid: Option<String>,
}

/// Latency measurement
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LatencyMeasurement {
    pub host: IpAddr,
    pub rtt_ms: f64,
    pub packet_loss: f64,
    pub jitter_ms: f64,
    pub samples: u32,
}

/// Security risk level for open ports
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// Security finding from a device scan
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityFinding {
    pub severity: RiskLevel,
    pub title: String,
    pub description: String,
    pub port: Option<u16>,
    pub recommendation: String,
}

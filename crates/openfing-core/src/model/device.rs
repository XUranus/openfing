use serde::{Deserialize, Serialize, Serializer};
use std::fmt;
use std::net::IpAddr;
use std::time::{SystemTime, UNIX_EPOCH};

/// Serialize `SystemTime` as Unix epoch seconds for the JS frontend.
fn serialize_epoch_secs<S>(time: &SystemTime, serializer: S) -> Result<S::Ok, S::Error>
where
    S: Serializer,
{
    let secs = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    serializer.serialize_u64(secs)
}

/// A discovered device on the network
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub ip: IpAddr,
    pub mac: Option<MacAddress>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub device_type: DeviceType,
    pub os_guess: Option<String>,
    pub open_ports: Vec<Port>,
    pub services: Vec<Service>,
    pub status: DeviceStatus,
    #[serde(serialize_with = "serialize_epoch_secs")]
    pub first_seen: SystemTime,
    #[serde(serialize_with = "serialize_epoch_secs")]
    pub last_seen: SystemTime,
    pub rtt_ms: Option<f64>,
    pub is_gateway: bool,
    pub is_local: bool,

    // OpenFing Agent discovery / assisted scan metadata
    #[serde(default)]
    pub is_openfing_agent: bool,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub agent_version: Option<String>,

    // Extended probe data for device identification
    pub netbios_name: Option<String>,
    pub snmp_sys_descr: Option<String>,
    pub upnp_friendly_name: Option<String>,
    pub upnp_model_name: Option<String>,
    pub upnp_device_type: Option<String>,
    pub http_server: Option<String>,
    pub http_title: Option<String>,

    // Model identification from mDNS / UPnP / DHCP
    pub device_model: Option<String>,

    // User-editable fields (never overwritten by scans)
    pub custom_name: Option<String>,
    pub notes: Option<String>,
}

/// MAC address wrapper with Display
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MacAddress(pub String);

impl fmt::Display for MacAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Device {
    /// Create a new device with sensible defaults for the given IP address.
    pub fn new(ip: IpAddr) -> Self {
        let now = SystemTime::now();
        Self {
            ip,
            mac: None,
            hostname: None,
            vendor: None,
            device_type: DeviceType::Unknown,
            os_guess: None,
            open_ports: vec![],
            services: vec![],
            status: DeviceStatus::Unknown,
            first_seen: now,
            last_seen: now,
            rtt_ms: None,
            is_gateway: false,
            is_local: false,
            is_openfing_agent: false,
            agent_id: None,
            agent_version: None,
            netbios_name: None,
            snmp_sys_descr: None,
            upnp_friendly_name: None,
            upnp_model_name: None,
            upnp_device_type: None,
            http_server: None,
            http_title: None,
            device_model: None,
            custom_name: None,
            notes: None,
        }
    }
}

impl MacAddress {
    pub fn new(s: &str) -> Self {
        Self(s.to_uppercase().replace('-', ":"))
    }

    /// Create a MAC address only if the string looks like a valid MAC.
    /// Accepts "XX:XX:XX:XX:XX:XX" or "XX-XX-XX-XX-XX-XX" format.
    pub fn try_new(s: &str) -> Option<Self> {
        let normalized = s.to_uppercase().replace('-', ":");
        let parts: Vec<&str> = normalized.split(':').collect();
        if parts.len() != 6 {
            return None;
        }
        for part in &parts {
            if part.len() != 2 || u8::from_str_radix(part, 16).is_err() {
                return None;
            }
        }
        Some(Self(normalized))
    }

    /// Extract OUI prefix (first 3 octets) for vendor lookup.
    /// Requires "XX:XX:XX:XX:XX:XX" format (17 chars).
    pub fn oui(&self) -> Option<&str> {
        if self.0.len() >= 17 {
            Some(&self.0[..8])
        } else {
            None
        }
    }

    /// Check if this is a locally-administered (randomized) MAC address.
    /// A randomized MAC has the second-least-significant bit of the first octet set.
    /// First octet is always x2, x6, xA, or xE (e.g., 02, 0A, 12, 16, 22, 26...).
    /// Modern Android (10+) and iOS (14+) use randomized MACs by default on Wi-Fi.
    pub fn is_locally_administered(&self) -> bool {
        if self.0.len() < 2 {
            return false;
        }
        if let Ok(first_byte) = u8::from_str_radix(&self.0[..2], 16) {
            // Bit 1 (locally administered) is set
            (first_byte & 0x02) != 0
        } else {
            false
        }
    }
}

/// Device type classification
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceType {
    Router,
    Desktop,
    Laptop,
    Smartphone,
    Tablet,
    SmartTV,
    Printer,
    IoT,
    Camera,
    GameConsole,
    Server,
    NetworkDevice,
    Wearable,
    Speaker,
    NAS,
    Unknown,
}

impl fmt::Display for DeviceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Router => "Router",
            Self::Desktop => "Desktop",
            Self::Laptop => "Laptop",
            Self::Smartphone => "Smartphone",
            Self::Tablet => "Tablet",
            Self::SmartTV => "Smart TV",
            Self::Printer => "Printer",
            Self::IoT => "IoT Device",
            Self::Camera => "Camera",
            Self::GameConsole => "Game Console",
            Self::Server => "Server",
            Self::NetworkDevice => "Network Device",
            Self::Wearable => "Wearable",
            Self::Speaker => "Speaker",
            Self::NAS => "NAS",
            Self::Unknown => "Unknown",
        };
        write!(f, "{s}")
    }
}

/// Network port information
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Port {
    pub number: u16,
    pub protocol: Protocol,
    pub state: PortState,
    pub service: Option<String>,
    pub banner: Option<String>,
}

/// IP protocol
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Protocol {
    TCP,
    UDP,
}

impl fmt::Display for Protocol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TCP => write!(f, "TCP"),
            Self::UDP => write!(f, "UDP"),
        }
    }
}

/// Port scan state
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortState {
    #[serde(rename = "open")]
    Open,
    #[serde(rename = "closed")]
    Closed,
    #[serde(rename = "filtered")]
    Filtered,
    #[serde(rename = "open_filtered")]
    OpenFiltered,
}

impl fmt::Display for PortState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Open => "open",
            Self::Closed => "closed",
            Self::Filtered => "filtered",
            Self::OpenFiltered => "open|filtered",
        };
        write!(f, "{s}")
    }
}

/// A network service running on a port
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Service {
    pub name: String,
    pub port: u16,
    pub protocol: Protocol,
    pub version: Option<String>,
    pub extra_info: Option<String>,
}

/// Device reachability status
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceStatus {
    Online,
    Offline,
    Unknown,
}

impl fmt::Display for DeviceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Online => write!(f, "Online"),
            Self::Offline => write!(f, "Offline"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

#[cfg(test)]
mod serialize_tests {
    use super::*;
    use std::net::Ipv4Addr;
    use std::time::Duration;

    #[test]
    fn timestamps_serialize_as_epoch_seconds() {
        let mut device = Device::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10)));
        device.first_seen = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        device.last_seen = UNIX_EPOCH + Duration::from_secs(1_700_000_123);
        let value = serde_json::to_value(&device).unwrap();
        assert_eq!(value["first_seen"], 1_700_000_000u64);
        assert_eq!(value["last_seen"], 1_700_000_123u64);
    }

    #[test]
    fn status_and_port_state_serialize_lowercase() {
        let mut device = Device::new(IpAddr::V4(Ipv4Addr::new(192, 168, 1, 11)));
        device.status = DeviceStatus::Online;
        device.open_ports = vec![Port {
            number: 80,
            protocol: Protocol::TCP,
            state: PortState::Open,
            service: Some("http".into()),
            banner: None,
        }];
        let value = serde_json::to_value(&device).unwrap();
        assert_eq!(value["status"], "online");
        assert_eq!(value["open_ports"][0]["state"], "open");
        assert_eq!(
            serde_json::to_value(DeviceStatus::Offline).unwrap(),
            "offline"
        );
        assert_eq!(
            serde_json::to_value(PortState::OpenFiltered).unwrap(),
            "open_filtered"
        );
    }
}

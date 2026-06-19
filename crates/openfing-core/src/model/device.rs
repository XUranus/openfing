use serde::{Deserialize, Serialize};
use std::fmt;
use std::net::IpAddr;
use std::time::SystemTime;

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
    pub first_seen: SystemTime,
    pub last_seen: SystemTime,
    pub rtt_ms: Option<f64>,
    pub is_gateway: bool,
    pub is_local: bool,
}

/// MAC address wrapper with Display
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MacAddress(pub String);

impl fmt::Display for MacAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl MacAddress {
    pub fn new(s: &str) -> Self {
        Self(s.to_uppercase().replace('-', ":"))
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
            Self::Unknown => "Unknown",
        };
        write!(f, "{}", s)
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
    Open,
    Closed,
    Filtered,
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
        write!(f, "{}", s)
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

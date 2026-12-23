//! Automation rule engine.
//!
//! Defines triggers, conditions, and actions for automated network management.

use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutomationRule {
    pub id: i64,
    pub name: String,
    pub enabled: bool,
    pub trigger: Trigger,
    pub condition: Condition,
    pub action: Action,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Trigger {
    NewDevice,
    DeviceOffline,
    DeviceOnline,
    PortOpen { port: u16 },
    InternetDown,
    InternetUp,
    LatencyAbove { threshold_ms: f64 },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Condition {
    Always,
    DeviceTypeIs { device_type: String },
    VendorContains { text: String },
    IpInRange { start: String, end: String },
    NotKnownDevice,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Action {
    BlockDevice,
    SendNotification { message: String },
    SendWebhook { url: String },
    LogEvent { message: String },
}

#[derive(Debug, Clone)]
pub enum ResolvedAction {
    Block {
        ip: IpAddr,
        mac: Option<String>,
    },
    Notify {
        message: String,
    },
    Webhook {
        url: String,
        event: String,
        message: String,
    },
    Log {
        event_type: String,
        ip: Option<String>,
        detail: String,
    },
}

impl AutomationRule {
    pub fn matches(&self, trigger: &Trigger, device: Option<&crate::model::Device>) -> bool {
        if !self.enabled {
            return false;
        }
        if !self.trigger_matches(trigger) {
            return false;
        }
        self.condition_matches(device)
    }

    fn trigger_matches(&self, trigger: &Trigger) -> bool {
        match (&self.trigger, trigger) {
            (Trigger::NewDevice, Trigger::NewDevice) => true,
            (Trigger::DeviceOffline, Trigger::DeviceOffline) => true,
            (Trigger::DeviceOnline, Trigger::DeviceOnline) => true,
            (Trigger::InternetDown, Trigger::InternetDown) => true,
            (Trigger::InternetUp, Trigger::InternetUp) => true,
            (Trigger::PortOpen { port: a }, Trigger::PortOpen { port: b }) => a == b,
            (
                Trigger::LatencyAbove {
                    threshold_ms: a, ..
                },
                Trigger::LatencyAbove {
                    threshold_ms: b, ..
                },
            ) => b >= a,
            _ => false,
        }
    }

    fn condition_matches(&self, device: Option<&crate::model::Device>) -> bool {
        match &self.condition {
            Condition::Always => true,
            Condition::DeviceTypeIs { device_type } => device
                .map(|d| {
                    let canonical = match d.device_type {
                        crate::model::DeviceType::Router => "router",
                        crate::model::DeviceType::Desktop => "desktop",
                        crate::model::DeviceType::Laptop => "laptop",
                        crate::model::DeviceType::Smartphone => "smartphone",
                        crate::model::DeviceType::Tablet => "tablet",
                        crate::model::DeviceType::SmartTV => "smarttv",
                        crate::model::DeviceType::Printer => "printer",
                        crate::model::DeviceType::IoT => "iot",
                        crate::model::DeviceType::Camera => "camera",
                        crate::model::DeviceType::GameConsole => "gameconsole",
                        crate::model::DeviceType::Server => "server",
                        crate::model::DeviceType::NetworkDevice => "networkdevice",
                        crate::model::DeviceType::Wearable => "wearable",
                        crate::model::DeviceType::Speaker => "speaker",
                        crate::model::DeviceType::NAS => "nas",
                        crate::model::DeviceType::Unknown => "unknown",
                    };
                    canonical == device_type.to_lowercase()
                })
                .unwrap_or(false),
            Condition::VendorContains { text } => device
                .and_then(|d| d.vendor.as_ref())
                .map(|v| v.to_lowercase().contains(&text.to_lowercase()))
                .unwrap_or(false),
            Condition::IpInRange { start, end } => {
                let start_ip = start.parse::<std::net::Ipv4Addr>();
                let end_ip = end.parse::<std::net::Ipv4Addr>();
                match (start_ip, end_ip) {
                    (Ok(sv), Ok(ev)) => device
                        .map(|d| {
                            if let std::net::IpAddr::V4(dv) = d.ip {
                                let d_n = u32::from(dv);
                                d_n >= u32::from(sv) && d_n <= u32::from(ev)
                            } else {
                                false
                            }
                        })
                        .unwrap_or(false),
                    _ => false,
                }
            }
            Condition::NotKnownDevice => device
                .map(|d| d.vendor.is_none() && d.hostname.is_none())
                .unwrap_or(false),
        }
    }

    /// Whether this rule's condition matches the given device (no trigger check).
    pub fn condition_matches_device(&self, device: Option<&crate::model::Device>) -> bool {
        self.enabled && self.condition_matches(device)
    }

    /// Whether a metric-based trigger (PortOpen / LatencyAbove) is satisfied.
    pub fn metric_trigger_matches(&self, device: Option<&crate::model::Device>) -> bool {
        if !self.enabled {
            return false;
        }
        match (&self.trigger, device) {
            (Trigger::PortOpen { port }, Some(d)) => d.open_ports.iter().any(|p| {
                p.number == *port
                    && p.protocol == crate::model::Protocol::TCP
                    && p.state == crate::model::PortState::Open
            }),
            (Trigger::LatencyAbove { threshold_ms }, Some(d)) => {
                d.rtt_ms.map(|rtt| rtt >= *threshold_ms).unwrap_or(false)
            }
            _ => false,
        }
    }

    pub fn resolve(&self, ip: IpAddr, mac: Option<&str>, hostname: Option<&str>) -> ResolvedAction {
        match &self.action {
            Action::BlockDevice => ResolvedAction::Block {
                ip,
                mac: mac.map(|s| s.to_string()),
            },
            Action::SendNotification { message } => {
                let msg = message
                    .replace("{ip}", &ip.to_string())
                    .replace("{mac}", mac.unwrap_or("unknown"))
                    .replace("{hostname}", hostname.unwrap_or("unknown"));
                ResolvedAction::Notify { message: msg }
            }
            Action::SendWebhook { url } => ResolvedAction::Webhook {
                url: url.clone(),
                event: format!("{:?}", self.trigger),
                message: format!("Rule '{}' triggered for {}", self.name, ip),
            },
            Action::LogEvent { message } => {
                let msg = message
                    .replace("{ip}", &ip.to_string())
                    .replace("{mac}", mac.unwrap_or("unknown"))
                    .replace("{hostname}", hostname.unwrap_or("unknown"));
                ResolvedAction::Log {
                    event_type: "automation_rule".to_string(),
                    ip: Some(ip.to_string()),
                    detail: format!("[{}] {}", self.name, msg),
                }
            }
        }
    }
}

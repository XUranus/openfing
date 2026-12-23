#[cfg(any(target_os = "linux", target_os = "android"))]
pub mod linux;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;

use crate::model::{InterfaceType, NetworkInterface};
use anyhow::Result;
use std::net::IpAddr;

/// Get all non-loopback network interfaces
pub fn get_interfaces() -> Result<Vec<NetworkInterface>> {
    let mut interfaces = Vec::new();

    for iface in pnet::datalink::interfaces() {
        if iface.is_loopback() || !iface.is_up() {
            continue;
        }

        let ipv4 = iface.ips.iter().find(|ip| ip.is_ipv4());
        if let Some(ip_network) = ipv4 {
            interfaces.push(NetworkInterface {
                iface_type: InterfaceType::from_name(&iface.name),
                name: iface.name.clone(),
                ip: ip_network.ip(),
                netmask: mask_from_prefix(ip_network.prefix()),
                gateway: None, // Filled by platform-specific code
                mac: Some(iface.mac.map(|m| m.to_string()).unwrap_or_default()),
                is_up: true,
                is_loopback: false,
            });
        }
    }

    // Try to detect gateways
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        if let Ok(gateways) = linux::get_gateways() {
            for iface in &mut interfaces {
                if let Some(gw) = gateways.get(&iface.name) {
                    iface.gateway = Some(*gw);
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(gateways) = macos::get_gateways() {
            for iface in &mut interfaces {
                if let Some(gw) = gateways.get(&iface.name) {
                    iface.gateway = Some(*gw);
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(Some(gw)) = windows::get_default_gateway() {
            if let Some(iface) = interfaces.first_mut() {
                iface.gateway = Some(gw);
            }
        }
    }

    Ok(interfaces)
}

/// Convert a CIDR prefix length to an IPv4 netmask
fn mask_from_prefix(prefix: u8) -> IpAddr {
    let mask = if prefix == 0 {
        0
    } else if prefix >= 32 {
        u32::MAX
    } else {
        !((1u32 << (32 - prefix)) - 1)
    };
    IpAddr::V4(std::net::Ipv4Addr::from(mask))
}

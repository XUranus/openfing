use crate::model::*;
use anyhow::{Context, Result};
use pnet::datalink::{self, Channel, Config};
use pnet::packet::arp::{ArpHardwareTypes, ArpOperations, ArpPacket, MutableArpPacket};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket, MutableEthernetPacket};
use pnet::packet::Packet;
use pnet::util::MacAddr;
use std::net::{IpAddr, Ipv4Addr};
use std::time::{Duration, SystemTime};
use tracing::{debug, info, warn};

const ARP_TIMEOUT_MS: u64 = 2000;

/// Scan the local subnet using ARP requests
pub async fn scan_subnet(iface: &NetworkInterface) -> Result<Vec<Device>> {
    let (network_ip, prefix_len) = match (iface.ip, iface.netmask) {
        (IpAddr::V4(ip), IpAddr::V4(mask)) => {
            let net = Ipv4Addr::from(u32::from(ip) & u32::from(mask));
            (net, u32::from(mask).count_ones())
        }
        _ => anyhow::bail!("ARP scan requires an IPv4 interface"),
    };

    let host_count = 2u32.pow(32 - prefix_len) - 2;
    if host_count > 65536 {
        anyhow::bail!("Subnet too large for ARP scan ({} hosts)", host_count);
    }

    info!(
        "Starting ARP scan on {}/{} ({} hosts)",
        network_ip, prefix_len, host_count
    );

    let iface_ip = match iface.ip {
        IpAddr::V4(ip) => ip,
        _ => anyhow::bail!("IPv4 required"),
    };

    let iface_mac = iface
        .mac
        .as_ref()
        .and_then(|m| m.parse::<MacAddr>().ok())
        .unwrap_or(MacAddr::zero());

    // Find the network interface for pnet
    let interfaces = datalink::interfaces();
    let pnet_iface = interfaces
        .iter()
        .find(|i| i.ips.iter().any(|ip| ip.ip() == iface.ip))
        .or_else(|| interfaces.iter().find(|i| !i.is_loopback() && i.is_up()))
        .context("No suitable network interface found")?;

    // Create the channel
    let config = Config {
        write_buffer_size: 4096,
        read_buffer_size: 4096,
        ..Default::default()
    };

    let (mut tx, mut rx) = match datalink::channel(pnet_iface, config) {
        Ok(Channel::Ethernet(tx, rx)) => (tx, rx),
        Ok(_) => anyhow::bail!("Unsupported channel type"),
        Err(e) => anyhow::bail!("Failed to create channel: {}", e),
    };

    let net_u32 = u32::from(network_ip);
    let mut devices = Vec::new();

    // Send ARP requests for all hosts in the subnet
    for i in 1..=host_count {
        let target_ip = Ipv4Addr::from(net_u32 + i);
        if target_ip == iface_ip {
            continue;
        }

        let mut ethernet_buffer = vec![0u8; 42];
        let mut ethernet_packet = MutableEthernetPacket::new(&mut ethernet_buffer)
            .context("Failed to create ethernet packet")?;

        ethernet_packet.set_destination(MacAddr::broadcast());
        ethernet_packet.set_source(iface_mac);
        ethernet_packet.set_ethertype(EtherTypes::Arp);

        let mut arp_buffer = vec![0u8; 28];
        let mut arp_packet =
            MutableArpPacket::new(&mut arp_buffer).context("Failed to create ARP packet")?;

        arp_packet.set_hardware_type(ArpHardwareTypes::Ethernet);
        arp_packet.set_protocol_type(EtherTypes::Ipv4);
        arp_packet.set_hw_addr_len(6);
        arp_packet.set_proto_addr_len(4);
        arp_packet.set_operation(ArpOperations::Request);
        arp_packet.set_sender_hw_addr(iface_mac);
        arp_packet.set_sender_proto_addr(iface_ip);
        arp_packet.set_target_hw_addr(MacAddr::zero());
        arp_packet.set_target_proto_addr(target_ip);

        let arp_bytes: Vec<u8> = arp_packet.packet().to_vec();
        ethernet_packet.set_payload(&arp_bytes);

        if let Some(Err(e)) = tx.send_to(ethernet_packet.packet(), None) {
            warn!("Failed to send ARP request to {}: {}", target_ip, e);
        }
    }

    // Collect responses
    let deadline = std::time::Instant::now() + Duration::from_millis(ARP_TIMEOUT_MS);
    let now = SystemTime::now();

    while std::time::Instant::now() < deadline {
        match rx.next() {
            Ok(frame) => {
                if let Some(eth) = EthernetPacket::new(frame) {
                    if eth.get_ethertype() == EtherTypes::Arp {
                        let eth_payload = eth.payload();
                        if let Some(arp) = ArpPacket::new(eth_payload) {
                            if arp.get_operation() == ArpOperations::Reply {
                                let src_ip = IpAddr::V4(arp.get_sender_proto_addr());
                                let src_mac = MacAddress::new(&arp.get_sender_hw_addr().to_string());

                                if !devices.iter().any(|d: &Device| d.ip == src_ip) {
                                    debug!("ARP reply: {} is at {}", src_ip, src_mac);
                                    devices.push(Device {
                                        ip: src_ip,
                                        mac: Some(src_mac),
                                        hostname: None,
                                        vendor: None,
                                        device_type: DeviceType::Unknown,
                                        os_guess: None,
                                        open_ports: vec![],
                                        services: vec![],
                                        status: DeviceStatus::Online,
                                        first_seen: now,
                                        last_seen: now,
                                        rtt_ms: None,
                                        is_gateway: iface.gateway == Some(src_ip),
                                        is_local: false,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            Err(e) => {
                warn!("Error reading frame: {}", e);
                break;
            }
        }
    }

    info!("ARP scan complete: {} devices found", devices.len());
    Ok(devices)
}

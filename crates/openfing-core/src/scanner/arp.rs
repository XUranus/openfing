use crate::model::*;
use anyhow::{Context, Result};
use pnet::datalink::{self, Channel, Config};
use pnet::packet::arp::{ArpHardwareTypes, ArpOperations, ArpPacket, MutableArpPacket};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket, MutableEthernetPacket};
use pnet::packet::Packet;
use pnet::util::MacAddr;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, SystemTime};
use tracing::{debug, info, warn};

const ARP_TIMEOUT_MS: u64 = 4000;

/// Common TCP ports used for host-alive probing (no raw sockets needed).
const PROBE_PORTS: &[u16] = &[80, 443, 22, 445, 5353, 8080, 8443, 62078];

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

    let iface_clone = iface.clone();

    // Wrap all blocking pnet I/O in spawn_blocking so we don't block the async runtime
    let devices = tokio::task::spawn_blocking(move || -> Result<Vec<Device>> {
        // Find the network interface for pnet
        let interfaces = datalink::interfaces();
        let pnet_iface = interfaces
            .iter()
            .find(|i| i.ips.iter().any(|ip| ip.ip() == iface_clone.ip))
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
                                        let mut device = Device::new(src_ip);
                                        device.mac = Some(src_mac);
                                        device.status = DeviceStatus::Online;
                                        device.first_seen = now;
                                        device.last_seen = now;
                                        device.is_gateway = iface_clone.gateway == Some(src_ip);
                                        devices.push(device);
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

        Ok(devices)
    })
    .await??;

    info!("ARP scan complete: {} devices found", devices.len());
    Ok(devices)
}

// ═══════════════════════════════════════════════════════════════
// Rootless scanning — works on Android and Linux without CAP_NET_RAW
// ═══════════════════════════════════════════════════════════════

/// Read the ARP cache from available sources.
///
/// Tries `/proc/net/arp` first, falls back to `ip neigh` for Android 10+
/// where `/proc/net/arp` access is restricted by SELinux.
fn read_arp_cache() -> Vec<(Ipv4Addr, String)> {
    let entries = read_arp_cache_proc();
    if !entries.is_empty() {
        return entries;
    }
    // Fallback: Android 10+ restricts /proc/net/arp, try `ip neigh`
    read_arp_cache_ip_neigh()
}

/// Read `/proc/net/arp` and return (IP, MAC) pairs for valid entries.
fn read_arp_cache_proc() -> Vec<(Ipv4Addr, String)> {
    let content = match std::fs::read_to_string("/proc/net/arp") {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };

    let mut entries = Vec::new();
    for line in content.lines().skip(1) {
        // Format: IP HWType Flags HWAddress Mask Device
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }
        let flags = u32::from_str_radix(fields[2], 16).unwrap_or(0);
        if flags == 0 {
            continue; // incomplete entry
        }
        let ip: Ipv4Addr = match fields[0].parse() {
            Ok(ip) => ip,
            Err(_) => continue,
        };
        let mac = fields[3].to_string();
        if mac == "00:00:00:00:00:00" {
            continue;
        }
        entries.push((ip, mac));
    }
    entries
}

/// Read ARP cache via `ip neigh` command (available on Android 10+).
///
/// Output format: `192.168.1.1 dev wlan0 lladdr aa:bb:cc:dd:ee:ff REACHABLE`
fn read_arp_cache_ip_neigh() -> Vec<(Ipv4Addr, String)> {
    let output = match std::process::Command::new("ip")
        .args(["neigh", "show"])
        .output()
    {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).to_string(),
        _ => return Vec::new(),
    };

    let mut entries = Vec::new();
    for line in output.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        // Need at least: IP dev IFACE lladdr MAC STATE
        if fields.len() < 6 {
            continue;
        }
        let ip: Ipv4Addr = match fields[0].parse() {
            Ok(ip) => ip,
            Err(_) => continue,
        };
        // Find "lladdr" keyword and take the next field as MAC
        let mac = fields
            .windows(2)
            .find(|w| w[0] == "lladdr")
            .map(|w| w[1].to_string());
        let mac = match mac {
            Some(m) if m != "00:00:00:00:00:00" => m,
            _ => continue,
        };
        // Skip FAILED entries
        if fields.last().map(|s| *s) == Some("FAILED") {
            continue;
        }
        entries.push((ip, mac));
    }

    if !entries.is_empty() {
        debug!("Read {} entries from `ip neigh`", entries.len());
    }
    entries
}

/// Discover devices without raw sockets (Android / no-root fallback).
///
/// Strategy:
/// 1. Read existing `/proc/net/arp` cache
/// 2. ICMP ping sweep (SOCK_DGRAM, no root) to trigger ARP resolution
/// 3. Re-read `/proc/net/arp` for newly populated entries
/// 4. TCP connect probe on common ports for any remaining unknown IPs
pub async fn scan_subnet_no_root(iface: &NetworkInterface) -> Result<Vec<Device>> {
    let (network_ip, prefix_len) = match (iface.ip, iface.netmask) {
        (IpAddr::V4(ip), IpAddr::V4(mask)) => {
            let net = Ipv4Addr::from(u32::from(ip) & u32::from(mask));
            (net, u32::from(mask).count_ones())
        }
        _ => anyhow::bail!("No-root scan requires an IPv4 interface"),
    };

    let host_count = 2u32.pow(32 - prefix_len) - 2;
    if host_count > 65536 {
        anyhow::bail!("Subnet too large ({} hosts)", host_count);
    }

    let iface_ip = match iface.ip {
        IpAddr::V4(ip) => ip,
        _ => anyhow::bail!("IPv4 required"),
    };

    info!(
        "Starting rootless scan on {}/{} ({} hosts)",
        network_ip, prefix_len, host_count
    );

    let now = SystemTime::now();

    // Phase 1: Read existing ARP cache
    let initial_cache = read_arp_cache();
    info!("ARP cache has {} existing entries", initial_cache.len());

    // Phase 2: Ping sweep to populate kernel ARP cache
    // Uses SOCK_DGRAM ICMP which doesn't require root on most Android/Linux
    let net_u32 = u32::from(network_ip);
    let all_ips: Vec<Ipv4Addr> = (1..=host_count)
        .map(|i| Ipv4Addr::from(net_u32 + i))
        .filter(|ip| *ip != iface_ip)
        .collect();

    // Ping all IPs concurrently
    let ping_futs: Vec<_> = all_ips
        .iter()
        .map(|ip| {
            let ip = *ip;
            tokio::task::spawn_blocking(move || {
                // Try SOCK_DGRAM ICMP (works on Android without root)
                // Falls back to TCP connect probe if ICMP fails
                ping_or_probe(ip)
            })
        })
        .collect();

    let _ = futures::future::join_all(ping_futs).await;

    // Give the kernel a moment to populate ARP cache
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Phase 3: Re-read ARP cache after ping sweep
    let updated_cache = read_arp_cache();
    info!("ARP cache now has {} entries", updated_cache.len());

    // Build device list from ARP cache
    let mut devices: Vec<Device> = Vec::new();
    let mut found_ips: std::collections::HashSet<Ipv4Addr> = std::collections::HashSet::new();

    for (ip, mac) in &updated_cache {
        if found_ips.contains(ip) {
            continue;
        }
        found_ips.insert(*ip);

        let mut device = Device::new(IpAddr::V4(*ip));
        device.mac = Some(MacAddress::new(mac));
        device.status = DeviceStatus::Online;
        device.first_seen = now;
        device.last_seen = now;
        device.is_gateway = iface.gateway == Some(IpAddr::V4(*ip));
        devices.push(device);
    }

    // Also include entries from initial cache that might have been missed
    for (ip, mac) in &initial_cache {
        if !found_ips.contains(ip) {
            found_ips.insert(*ip);
            let mut device = Device::new(IpAddr::V4(*ip));
            device.mac = Some(MacAddress::new(mac));
            device.status = DeviceStatus::Online;
            device.first_seen = now;
            device.last_seen = now;
            device.is_gateway = iface.gateway == Some(IpAddr::V4(*ip));
            devices.push(device);
        }
    }

    // Phase 4: TCP connect probe for IPs not in ARP cache
    let unknown_ips: Vec<Ipv4Addr> = all_ips
        .iter()
        .filter(|ip| !found_ips.contains(ip))
        .copied()
        .collect();

    if !unknown_ips.is_empty() {
        info!(
            "TCP connect probing {} IPs not in ARP cache",
            unknown_ips.len()
        );

        let probe_futs: Vec<_> = unknown_ips
            .iter()
            .map(|ip| {
                let ip = *ip;
                tokio::task::spawn_blocking(move || tcp_probe_host(ip))
            })
            .collect();

        let probe_results = futures::future::join_all(probe_futs).await;
        for result in probe_results {
            if let Ok(Ok(Some(device))) = result {
                devices.push(device);
            }
        }
    }

    info!("Rootless scan complete: {} devices found", devices.len());
    Ok(devices)
}

/// Try to ping a host using SOCK_DGRAM ICMP (no root needed).
/// Returns Ok if we got any kind of response or error that isn't "permission denied".
fn ping_or_probe(ip: Ipv4Addr) {
    use std::net::UdpSocket;

    // SOCK_DGRAM ICMP — on Android this often works without root
    // because the kernel handles the ICMP for us
    let addr = SocketAddr::new(IpAddr::V4(ip), 0);
    if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
        let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
        // Just triggering the connect is enough to populate ARP cache
        let _ = sock.connect(addr);
        // Send a dummy byte — kernel will do ARP resolution
        let _ = sock.send_to(&[0xFF], addr);
    }
}

/// Probe a host by trying TCP connect on common ports.
/// Returns a Device if any port responds, None otherwise.
fn tcp_probe_host(ip: Ipv4Addr) -> Result<Option<Device>> {
    let now = SystemTime::now();

    for &port in PROBE_PORTS {
        let addr = SocketAddr::new(IpAddr::V4(ip), port);
        if TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok() {
            let mut device = Device::new(IpAddr::V4(ip));
            device.status = DeviceStatus::Online;
            device.first_seen = now;
            device.last_seen = now;
            debug!("TCP probe: {}:{} is open", ip, port);
            return Ok(Some(device));
        }
    }

    Ok(None)
}

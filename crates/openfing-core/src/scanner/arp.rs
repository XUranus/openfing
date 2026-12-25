use crate::model::*;
use anyhow::{Context, Result};
use pnet::datalink::{self, Channel, Config};
use pnet::packet::arp::{ArpHardwareTypes, ArpOperations, ArpPacket, MutableArpPacket};
use pnet::packet::ethernet::{EtherTypes, EthernetPacket, MutableEthernetPacket};
use pnet::packet::Packet;
use pnet::util::MacAddr;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::{Duration, SystemTime};
use tracing::{debug, info, warn};

const ARP_TIMEOUT_MS: u64 = 4000;

/// Common TCP ports used for host-alive probing (no raw sockets needed).
const PROBE_PORTS: &[u16] = &[80, 443, 22, 445, 5353, 8080, 8443, 62078, 9821];

/// Validate an IPv4 interface and return (network address, prefix length, host count).
fn subnet_info(iface: &NetworkInterface) -> Result<(Ipv4Addr, u32, u32)> {
    let (ip, mask) = match (iface.ip, iface.netmask) {
        (IpAddr::V4(ip), IpAddr::V4(mask)) => (ip, mask),
        _ => anyhow::bail!("Subnet scan requires an IPv4 interface"),
    };
    let prefix = u32::from(mask).count_ones();
    if prefix >= 31 {
        anyhow::bail!("Subnet /{prefix} is too small for a host scan");
    }
    let hosts = 2u64.pow(32 - prefix) - 2;
    if hosts > 65536 {
        anyhow::bail!("Subnet too large for ARP scan ({hosts} hosts)");
    }
    let network = Ipv4Addr::from(u32::from(ip) & u32::from(mask));
    Ok((network, prefix, hosts as u32))
}

fn ip_in_subnet(ip: Ipv4Addr, network: Ipv4Addr, prefix: u32) -> bool {
    let mask = if prefix == 0 {
        0
    } else {
        u32::MAX << (32 - prefix)
    };
    (u32::from(ip) & mask) == (u32::from(network) & mask)
}

/// Scan the local subnet using ARP requests
pub async fn scan_subnet(iface: &NetworkInterface) -> Result<Vec<Device>> {
    let (network_ip, prefix_len, host_count) = subnet_info(iface)?;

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
            .find(|i| i.name == iface_clone.name)
            .or_else(|| {
                interfaces
                    .iter()
                    .find(|i| i.ips.iter().any(|ip| ip.ip() == iface_clone.ip))
            })
            .or_else(|| interfaces.iter().find(|i| !i.is_loopback() && i.is_up()))
            .context("No suitable network interface found")?;

        // Create the channel
        let config = Config {
            write_buffer_size: 4096,
            read_buffer_size: 4096,
            read_timeout: Some(Duration::from_millis(200)),
            ..Default::default()
        };

        let (mut tx, mut rx) = match datalink::channel(pnet_iface, config) {
            Ok(Channel::Ethernet(tx, rx)) => (tx, rx),
            Ok(_) => anyhow::bail!("Unsupported channel type"),
            Err(e) => anyhow::bail!("Failed to create channel: {e}"),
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
                                    if !ip_in_subnet(
                                        arp.get_sender_proto_addr(),
                                        network_ip,
                                        prefix_len,
                                    ) {
                                        continue;
                                    }
                                    let src_mac =
                                        MacAddress::new(&arp.get_sender_hw_addr().to_string());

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
                    // pnet returns a timeout error when no frame arrives within read_timeout.
                    if e.kind() == std::io::ErrorKind::TimedOut {
                        continue;
                    }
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

/// Read the ARP cache from available sources for the current OS.
fn read_arp_cache() -> Vec<(Ipv4Addr, String)> {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    {
        let entries = read_arp_cache_proc();
        if !entries.is_empty() {
            return entries;
        }
        let entries = read_arp_cache_ip_neigh();
        if !entries.is_empty() {
            return entries;
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(entries) = read_arp_cache_command(&["arp", "-an"]) {
            return entries;
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Some(entries) = read_arp_cache_command(&["arp", "-a"]) {
            return entries;
        }
    }

    Vec::new()
}

/// Read `/proc/net/arp` and return (IP, MAC) pairs for valid entries.
#[cfg(any(target_os = "linux", target_os = "android"))]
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
        let flag_str = fields[2].trim_start_matches("0x").trim_start_matches("0X");
        let flags = u32::from_str_radix(flag_str, 16).unwrap_or(0);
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

/// Read ARP cache via `ip neigh` command (available on Android 10+ / Linux).
#[cfg(any(target_os = "linux", target_os = "android"))]
fn read_arp_cache_ip_neigh() -> Vec<(Ipv4Addr, String)> {
    let output = ["ip", "/system/bin/ip", "/system/xbin/ip"]
        .iter()
        .find_map(|bin| {
            std::process::Command::new(bin)
                .args(["neigh", "show"])
                .output()
                .ok()
                .filter(|o| o.status.success())
        });
    let output = match output {
        Some(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        None => return Vec::new(),
    };

    let mut entries = Vec::new();
    for line in output.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }
        let ip: Ipv4Addr = match fields[0].parse() {
            Ok(ip) => ip,
            Err(_) => continue,
        };
        let mac = fields
            .windows(2)
            .find(|w| w[0] == "lladdr")
            .map(|w| w[1].to_string());
        let mac = match mac {
            Some(m) if m != "00:00:00:00:00:00" => m,
            _ => continue,
        };
        if fields.last().copied() == Some("FAILED") {
            continue;
        }
        entries.push((ip, mac));
    }

    if !entries.is_empty() {
        debug!("Read {} entries from `ip neigh`", entries.len());
    }
    entries
}

/// Parse `arp -an` (macOS) or `arp -a` (Windows) output.
#[cfg(any(target_os = "macos", target_os = "windows"))]
fn read_arp_cache_command(cmd: &[&str]) -> Option<Vec<(Ipv4Addr, String)>> {
    let (program, args) = cmd.split_first()?;
    let output = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut entries = Vec::new();

    #[cfg(target_os = "macos")]
    for line in text.lines() {
        // ? (192.168.1.1) at aa:bb:cc:dd:ee:ff on en0 ifscope [ethernet]
        let start = match line.find('(') {
            Some(i) => i + 1,
            None => continue,
        };
        let end = match line[start..].find(')') {
            Some(i) => start + i,
            None => continue,
        };
        let ip: Ipv4Addr = match line[start..end].parse() {
            Ok(ip) => ip,
            Err(_) => continue,
        };
        let rest = &line[end + 1..];
        let token = match rest.find(" at ") {
            Some(i) => rest[i + 4..].split_whitespace().next().unwrap_or(""),
            None => continue,
        };
        if token == "(incomplete)" || token == "00:00:00:00:00:00" {
            continue;
        }
        if MacAddress::try_new(token).is_some() {
            entries.push((ip, token.replace('-', ":").to_lowercase()));
        }
    }

    #[cfg(target_os = "windows")]
    for line in text.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }
        let ip: Ipv4Addr = match parts[0].parse() {
            Ok(ip) => ip,
            Err(_) => continue,
        };
        let mac = parts[1];
        if mac == "00-00-00-00-00-00" {
            continue;
        }
        if MacAddress::try_new(mac).is_some() {
            entries.push((ip, mac.replace('-', ":").to_lowercase()));
        }
    }

    Some(entries)
}

/// Discover devices without raw sockets (Android / no-root fallback).
///
/// Strategy:
/// 1. Read existing ARP cache
/// 2. Lightweight UDP probes to trigger ARP resolution
/// 3. Re-read ARP cache for newly populated entries
/// 4. TCP connect probe on common ports for remaining unknown IPs
pub async fn scan_subnet_no_root(iface: &NetworkInterface) -> Result<Vec<Device>> {
    let (network_ip, prefix_len, host_count) = subnet_info(iface)?;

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

    let net_u32 = u32::from(network_ip);
    let all_ips: Vec<Ipv4Addr> = (1..=host_count)
        .map(|i| Ipv4Addr::from(net_u32 + i))
        .filter(|ip| *ip != iface_ip)
        .collect();

    // Phase 2: Send lightweight UDP probes to populate the kernel ARP cache.
    for chunk in all_ips.chunks(256) {
        let futs = chunk.iter().map(|ip| async move {
            let target = IpAddr::V4(*ip);
            if let Ok(sock) = tokio::net::UdpSocket::bind("0.0.0.0:0").await {
                let _ = sock.connect(SocketAddr::new(target, 9)).await;
                let _ = sock.send(&[0xFF]).await;
            }
        });
        futures::future::join_all(futs).await;
    }

    // Give the kernel a moment to populate ARP cache
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Phase 3: Re-read ARP cache after probing
    let updated_cache = read_arp_cache();
    info!("ARP cache now has {} entries", updated_cache.len());

    let mut devices: Vec<Device> = Vec::new();
    let mut found_ips: std::collections::HashSet<Ipv4Addr> = std::collections::HashSet::new();

    for (ip, mac) in &updated_cache {
        if !ip_in_subnet(*ip, network_ip, prefix_len) || found_ips.contains(ip) {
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

    for (ip, mac) in &initial_cache {
        if ip_in_subnet(*ip, network_ip, prefix_len) && !found_ips.contains(ip) {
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

        for chunk in unknown_ips.chunks(256) {
            let futs = chunk.iter().copied().map(|ip| async move {
                for &port in PROBE_PORTS {
                    let addr = SocketAddr::new(IpAddr::V4(ip), port);
                    let open = tokio::time::timeout(
                        Duration::from_millis(300),
                        tokio::net::TcpStream::connect(addr),
                    )
                    .await
                    .map(|r| r.is_ok())
                    .unwrap_or(false);
                    if open {
                        let now = SystemTime::now();
                        let mut device = Device::new(IpAddr::V4(ip));
                        device.status = DeviceStatus::Online;
                        device.first_seen = now;
                        device.last_seen = now;
                        device.is_gateway = iface.gateway == Some(IpAddr::V4(ip));
                        debug!("TCP probe: {}:{} is open", ip, port);
                        return Some(device);
                    }
                }
                None
            });
            devices.extend(futures::future::join_all(futs).await.into_iter().flatten());
        }
    }

    info!("Rootless scan complete: {} devices found", devices.len());
    Ok(devices)
}

/// Enrich devices with MAC addresses from the system ARP cache.
pub fn enrich_macs_from_cache(devices: &mut [Device]) {
    let cache = read_arp_cache();
    if cache.is_empty() {
        return;
    }
    for device in devices {
        if device.mac.is_none() {
            if let IpAddr::V4(ip) = device.ip {
                if let Some((_, mac)) = cache.iter().find(|(cached_ip, _)| *cached_ip == ip) {
                    device.mac = Some(MacAddress::new(mac));
                }
            }
        }
    }
}

//! DHCP lease file discovery
//!
//! Reads DHCP lease files from common router/Linux locations to discover
//! devices that ARP/ICMP scanning might have missed. This is particularly
//! useful for devices that are currently offline or asleep — we can still
//! learn about them from the router's lease database.

use crate::model::*;
use std::net::IpAddr;
use std::path::Path;
use tracing::debug;

/// A parsed DHCP lease entry
#[derive(Debug, Clone)]
pub struct DhcpLease {
    pub ip: IpAddr,
    pub mac: MacAddress,
    pub hostname: Option<String>,
    pub lease_expiry: Option<u64>, // Unix timestamp
}

/// Common dnsmasq lease file locations on Linux routers and desktops
const DNSMASQ_LEASE_PATHS: &[&str] = &[
    "/var/lib/misc/dnsmasq.leases",
    "/var/lib/dnsmasq/dnsmasq.leases",
    "/tmp/dnsmasq.leases",
    "/tmp/dhcp.leases",
    "/var/lib/libvirt/dnsmasq/default.leases", // libvirt
];

/// Common dhclient lease file locations
const DHCPCLIENT_LEASE_PATHS: &[&str] = &[
    "/var/lib/dhcp/dhclient.leases",
    "/var/lib/dhclient/dhclient.leases",
    "/var/lib/NetworkManager/dhclient-*.leases",
];

/// Parse a dnsmasq lease file.
///
/// Format: `<expiry_time> <mac> <ip> <hostname> <client_id>`
///
/// Example:
/// ```text
/// 1719412800 aa:bb:cc:dd:ee:ff 192.168.1.100 iPhone *
/// 1719412800 11:22:33:44:55:66 192.168.1.101 Galaxy-S23 01:11:22:33:44:55:66
/// ```
pub fn parse_dnsmasq_leases(content: &str) -> Vec<DhcpLease> {
    let mut leases = Vec::new();
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let expiry = parts[0].parse::<u64>().ok();
        let mac_str = parts[1];
        let ip_str = parts[2];
        let hostname = parts[3];
        let mac = match MacAddress::try_new(mac_str) {
            Some(m) => m,
            None => continue,
        };
        let ip: IpAddr = match ip_str.parse() {
            Ok(ip) => ip,
            Err(_) => continue,
        };
        let hostname = if hostname == "*" {
            None
        } else {
            Some(hostname.to_string())
        };
        leases.push(DhcpLease {
            ip,
            mac,
            hostname,
            lease_expiry: expiry,
        });
    }
    leases
}

/// Parse a dhclient.leases file.
///
/// Format is a series of `lease { ... }` blocks with key-value pairs.
///
/// Example:
/// ```text
/// lease {
///   interface "wlan0";
///   fixed-address 192.168.1.100;
///   option host-name "my-laptop";
///   hardware ethernet aa:bb:cc:dd:ee:ff;
///   expire 5 2024/06/28 12:00:00;
/// }
/// ```
pub fn parse_dhclient_leases(content: &str) -> Vec<DhcpLease> {
    let mut leases = Vec::new();
    let mut current_ip: Option<IpAddr> = None;
    let mut current_mac: Option<MacAddress> = None;
    let mut current_hostname: Option<String> = None;

    for line in content.lines() {
        let line = line.trim();

        if line == "lease {" {
            current_ip = None;
            current_mac = None;
            current_hostname = None;
            continue;
        }

        if line == "}" {
            if let (Some(ip), Some(mac)) = (current_ip, current_mac) {
                leases.push(DhcpLease {
                    ip,
                    mac,
                    hostname: current_hostname,
                    lease_expiry: None,
                });
            }
            current_ip = None;
            current_mac = None;
            current_hostname = None;
            continue;
        }

        // Parse "fixed-address 192.168.1.100;"
        if let Some(rest) = line.strip_prefix("fixed-address ") {
            let addr = rest.trim_end_matches(';').trim();
            if let Ok(ip) = addr.parse::<IpAddr>() {
                current_ip = Some(ip);
            }
            continue;
        }

        // Parse "hardware ethernet aa:bb:cc:dd:ee:ff;"
        if let Some(rest) = line.strip_prefix("hardware ethernet ") {
            let mac_str = rest.trim_end_matches(';').trim();
            current_mac = MacAddress::try_new(mac_str);
            continue;
        }

        // Parse 'option host-name "my-laptop";'
        if line.starts_with("option host-name") {
            if let Some(start) = line.find('"') {
                if let Some(end) = line[start + 1..].find('"') {
                    let name = &line[start + 1..start + 1 + end];
                    if !name.is_empty() {
                        current_hostname = Some(name.to_string());
                    }
                }
            }
            continue;
        }
    }

    leases
}

/// Try to read and parse all known DHCP lease file locations.
/// Returns all leases found, deduplicated by IP (first occurrence wins).
pub fn discover_from_lease_files() -> Vec<DhcpLease> {
    let mut all_leases = Vec::new();

    // Try dnsmasq lease files
    for path in DNSMASQ_LEASE_PATHS {
        if let Ok(content) = std::fs::read_to_string(path) {
            let leases = parse_dnsmasq_leases(&content);
            debug!("Found {} dnsmasq leases in {}", leases.len(), path);
            all_leases.extend(leases);
        }
    }

    // Try dhclient lease files (with glob for NetworkManager)
    for path_pattern in DHCPCLIENT_LEASE_PATHS {
        if path_pattern.contains('*') {
            // Simple glob: expand the directory
            if let Some(parent) = Path::new(path_pattern).parent() {
                if let Ok(entries) = std::fs::read_dir(parent) {
                    for entry in entries.flatten() {
                        let p = entry.path();
                        if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                            if name.starts_with("dhclient") && name.ends_with(".leases") {
                                if let Ok(content) = std::fs::read_to_string(&p) {
                                    let leases = parse_dhclient_leases(&content);
                                    debug!(
                                        "Found {} dhclient leases in {}",
                                        leases.len(),
                                        p.display()
                                    );
                                    all_leases.extend(leases);
                                }
                            }
                        }
                    }
                }
            }
        } else if let Ok(content) = std::fs::read_to_string(path_pattern) {
            let leases = parse_dhclient_leases(&content);
            debug!("Found {} dhclient leases in {}", leases.len(), path_pattern);
            all_leases.extend(leases);
        }
    }

    // Also try reading from /proc/net/arp for additional MAC-IP mappings
    // This is the same source used by the rootless ARP scan
    if let Ok(content) = std::fs::read_to_string("/proc/net/arp") {
        for line in content.lines().skip(1) {
            // Format: IP HWType Flags HWAddress Mask Device
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 6 {
                let ip_str = parts[0];
                let mac_str = parts[3];
                if mac_str != "00:00:00:00:00:00" {
                    if let (Ok(ip), Some(mac)) =
                        (ip_str.parse::<IpAddr>(), MacAddress::try_new(mac_str))
                    {
                        // Only add if not already in the list
                        if !all_leases.iter().any(|l| l.ip == ip) {
                            all_leases.push(DhcpLease {
                                ip,
                                mac,
                                hostname: None,
                                lease_expiry: None,
                            });
                        }
                    }
                }
            }
        }
    }

    // Deduplicate by IP
    let mut seen = std::collections::HashSet::new();
    all_leases.retain(|lease| seen.insert(lease.ip));

    debug!("DHCP discovery: {} total leases found", all_leases.len());
    all_leases
}

/// Enrich an existing device list with DHCP lease information.
/// For devices already in the list, fills in missing MAC/hostname.
/// Returns any new devices discovered only via DHCP within the interface subnet.
pub fn enrich_from_dhcp(devices: &mut [Device], iface: &NetworkInterface) -> Vec<Device> {
    let leases = discover_from_lease_files();
    let mut new_devices = Vec::new();
    let now = crate::utils::now_epoch();

    let subnet = match (iface.ip, iface.netmask) {
        (IpAddr::V4(ip), IpAddr::V4(mask)) => {
            Some((u32::from(ip) & u32::from(mask), u32::from(mask)))
        }
        _ => None,
    };

    for lease in &leases {
        // Skip leases that have already expired.
        if let Some(expiry) = lease.lease_expiry {
            if expiry > 0 && expiry < now {
                continue;
            }
        }
        // Restrict to the scanned interface subnet when available.
        if let (Some((net, mask)), IpAddr::V4(ip)) = (subnet, lease.ip) {
            if u32::from(ip) & mask != net {
                continue;
            }
        }

        if let Some(device) = devices.iter_mut().find(|d| d.ip == lease.ip) {
            if device.mac.is_none() {
                debug!("DHCP enrich {}: MAC = {}", lease.ip, lease.mac);
                device.mac = Some(lease.mac.clone());
            }
            if device.hostname.is_none() {
                if let Some(ref hostname) = lease.hostname {
                    debug!("DHCP enrich {}: hostname = {}", lease.ip, hostname);
                    device.hostname = Some(hostname.clone());
                }
            }
        } else {
            debug!("DHCP-only device found: {} ({})", lease.ip, lease.mac);
            let mut device = Device::new(lease.ip);
            device.mac = Some(lease.mac.clone());
            device.hostname = lease.hostname.clone();
            device.status = DeviceStatus::Online;
            device.is_gateway = iface.gateway == Some(lease.ip);
            new_devices.push(device);
        }
    }

    new_devices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_dnsmasq_leases() {
        let content = "\
1719412800 aa:bb:cc:dd:ee:ff 192.168.1.100 iPhone *
1719412800 11:22:33:44:55:66 192.168.1.101 Galaxy-S23 01:11:22:33:44:55:66
1719412800 00:1a:2b:3c:4d:5e 192.168.1.1 my-router 01:00:1a:2b:3c:4d:5e
";
        let leases = parse_dnsmasq_leases(content);
        assert_eq!(leases.len(), 3);

        assert_eq!(leases[0].ip, "192.168.1.100".parse::<IpAddr>().unwrap());
        assert_eq!(leases[0].mac, MacAddress::new("aa:bb:cc:dd:ee:ff"));
        assert_eq!(leases[0].hostname, Some("iPhone".to_string()));

        assert_eq!(leases[1].ip, "192.168.1.101".parse::<IpAddr>().unwrap());
        assert_eq!(leases[1].hostname, Some("Galaxy-S23".to_string()));

        assert_eq!(leases[2].hostname, Some("my-router".to_string()));
    }

    #[test]
    fn test_parse_dnsmasq_leases_empty() {
        assert_eq!(parse_dnsmasq_leases("").len(), 0);
        assert_eq!(parse_dnsmasq_leases("# comment\n").len(), 0);
    }

    #[test]
    fn test_parse_dnsmasq_leases_wildcard_hostname() {
        // When hostname is "*", it should be None
        let content = "1719412800 aa:bb:cc:dd:ee:ff 192.168.1.50 * *\n";
        let leases = parse_dnsmasq_leases(content);
        assert_eq!(leases.len(), 1);
        assert_eq!(leases[0].hostname, None);
    }

    #[test]
    fn test_parse_dnsmasq_leases_malformed() {
        // Missing fields
        assert_eq!(parse_dnsmasq_leases("1719412800 aa:bb:cc\n").len(), 0);
        // Invalid MAC
        assert_eq!(
            parse_dnsmasq_leases("1719412800 notamac 192.168.1.1 host *\n").len(),
            0
        );
        // Invalid IP
        assert_eq!(
            parse_dnsmasq_leases("1719412800 aa:bb:cc:dd:ee:ff notanip host *\n").len(),
            0
        );
    }

    #[test]
    fn test_parse_dhclient_leases() {
        let content = r#"lease {
  interface "wlan0";
  fixed-address 192.168.1.50;
  option host-name "my-laptop";
  hardware ethernet de:ad:be:ef:00:01;
}

lease {
  interface "wlan0";
  fixed-address 192.168.1.51;
  hardware ethernet de:ad:be:ef:00:02;
}
"#;
        let leases = parse_dhclient_leases(content);
        assert_eq!(leases.len(), 2);

        assert_eq!(leases[0].ip, "192.168.1.50".parse::<IpAddr>().unwrap());
        assert_eq!(leases[0].mac, MacAddress::new("de:ad:be:ef:00:01"));
        assert_eq!(leases[0].hostname, Some("my-laptop".to_string()));

        assert_eq!(leases[1].ip, "192.168.1.51".parse::<IpAddr>().unwrap());
        assert_eq!(leases[1].hostname, None);
    }

    #[test]
    fn test_parse_dhclient_leases_no_hostname() {
        let content = r#"lease {
  fixed-address 10.0.0.5;
  hardware ethernet aa:bb:cc:dd:ee:ff;
}
"#;
        let leases = parse_dhclient_leases(content);
        assert_eq!(leases.len(), 1);
        assert_eq!(leases[0].hostname, None);
    }
}

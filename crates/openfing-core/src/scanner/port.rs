use crate::model::*;
use anyhow::Result;
use std::net::{IpAddr, SocketAddr};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tracing::{debug, info};

const CONNECT_TIMEOUT_MS: u64 = 1000;
const BANNER_TIMEOUT_MS: u64 = 2000;

/// Common ports to scan
pub const COMMON_PORTS: &[u16] = &[
    21, 22, 23, 25, 53, 80, 110, 111, 135, 139, 143, 443, 445, 993, 995, 1723, 3306, 3389, 5432,
    5900, 8080, 8443, 8888, 9090, 9821,
];

/// Well-known ports for top-100 scanning
pub const EXTENDED_PORTS: &[u16] = &[
    21, 22, 23, 25, 53, 80, 110, 111, 135, 139, 143, 443, 445, 465, 513, 514, 587, 631, 636, 993,
    995, 1080, 1433, 1434, 1723, 2049, 2082, 2083, 2086, 2087, 2095, 2096, 2181, 3000, 3001, 3306,
    3389, 5432, 5900, 5901, 6379, 6667, 6697, 7001, 8000, 8001, 8008, 8009, 8080, 8081, 8083, 8443,
    8880, 8888, 9000, 9001, 9090, 9091, 9200, 9443, 10000, 11211, 27017, 27018, 28017, 50000,
    50070, 9821,
];

/// Scan common ports on a host
pub async fn scan_common_ports(ip: IpAddr) -> Result<Vec<Port>> {
    scan_ports(ip, COMMON_PORTS).await
}

/// Scan common ports with configurable concurrency
pub async fn scan_common_ports_with_concurrency(
    ip: IpAddr,
    concurrency: usize,
) -> Result<Vec<Port>> {
    scan_ports_with_concurrency(ip, COMMON_PORTS, concurrency).await
}

/// Scan a specific list of ports
pub async fn scan_ports(ip: IpAddr, ports: &[u16]) -> Result<Vec<Port>> {
    scan_ports_with_concurrency(ip, ports, 200).await
}

/// Scan a specific list of ports with configurable concurrency
pub async fn scan_ports_with_concurrency(
    ip: IpAddr,
    ports: &[u16],
    concurrency: usize,
) -> Result<Vec<Port>> {
    info!(
        "Scanning {} ports on {} (concurrency={})",
        ports.len(),
        ip,
        concurrency
    );

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(concurrency.max(1)));
    let mut handles = Vec::new();

    for &port in ports {
        let sem = sem.clone();
        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await?;
            let result = scan_tcp_port(ip, port).await;
            Ok::<_, anyhow::Error>(result)
        });
        handles.push(handle);
    }

    let mut open_ports = Vec::new();
    for handle in handles {
        match handle.await {
            Ok(Ok(Ok(Some(port_info)))) => open_ports.push(port_info),
            Ok(Ok(Ok(None))) => {}
            Ok(Ok(Err(e))) => tracing::debug!("Port scan error: {}", e),
            Ok(Err(e)) => tracing::warn!("Port scan task error: {}", e),
            Err(e) => tracing::warn!("Port scan task panicked: {}", e),
        }
    }

    info!(
        "Port scan complete: {} open ports on {}",
        open_ports.len(),
        ip
    );
    Ok(open_ports)
}

/// Scan a single TCP port
async fn scan_tcp_port(ip: IpAddr, port: u16) -> Result<Option<Port>> {
    let addr = SocketAddr::new(ip, port);
    let timeout = std::time::Duration::from_millis(CONNECT_TIMEOUT_MS);

    match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
        Ok(Ok(mut stream)) => {
            debug!("Port {}/TCP open on {}", port, ip);

            // Try to grab a banner
            let banner = grab_banner(&mut stream).await;

            Ok(Some(Port {
                number: port,
                protocol: Protocol::TCP,
                state: PortState::Open,
                service: guess_service(port),
                banner,
            }))
        }
        Ok(Err(_)) => Ok(None), // Connection refused or error
        Err(_) => Ok(None),     // Timeout
    }
}

/// Try to read a banner from an open connection
async fn grab_banner(stream: &mut TcpStream) -> Option<String> {
    let timeout = std::time::Duration::from_millis(BANNER_TIMEOUT_MS);
    let mut buf = [0u8; 1024];

    match tokio::time::timeout(timeout, stream.read(&mut buf)).await {
        Ok(Ok(n)) if n > 0 => {
            let banner: String = String::from_utf8_lossy(&buf[..n])
                .chars()
                .filter(|c| c.is_ascii_graphic() || c.is_ascii_whitespace())
                .take(512)
                .collect();
            if !banner.is_empty() {
                return Some(banner);
            }
            None
        }
        _ => None,
    }
}

/// Guess the service name from a well-known port number
pub fn guess_service(port: u16) -> Option<String> {
    let service = match port {
        21 => "ftp",
        22 => "ssh",
        23 => "telnet",
        25 => "smtp",
        53 => "dns",
        80 => "http",
        110 => "pop3",
        111 => "rpcbind",
        135 => "msrpc",
        139 => "netbios-ssn",
        143 => "imap",
        443 => "https",
        445 => "microsoft-ds",
        465 => "smtps",
        587 => "submission",
        631 => "ipp",
        993 => "imaps",
        995 => "pop3s",
        1080 => "socks",
        1433 => "ms-sql-s",
        1723 => "pptp",
        2049 => "nfs",
        3000 => "dev-server",
        3306 => "mysql",
        3389 => "ms-wbt-server",
        5432 => "postgresql",
        5900 => "vnc",
        6379 => "redis",
        8000 => "http-alt",
        8080 => "http-proxy",
        8443 => "https-alt",
        8888 => "sun-answerbook",
        9090 => "zeus-admin",
        9200 => "es",
        11211 => "memcached",
        27017 => "mongodb",
        _ => return None,
    };
    Some(service.to_string())
}

/// Identify services from open ports
pub fn identify_services(ports: &[Port]) -> Vec<Service> {
    ports
        .iter()
        .filter(|p| p.state == PortState::Open)
        .filter_map(|p| {
            p.service.as_ref().map(|name| Service {
                name: name.clone(),
                port: p.number,
                protocol: p.protocol,
                version: None,
                extra_info: p.banner.clone(),
            })
        })
        .collect()
}

// ── UDP Port Scanning ──────────────────────────────────

/// Common UDP ports to scan
pub const COMMON_UDP_PORTS: &[u16] = &[
    53,   // DNS
    67,   // DHCP server
    69,   // TFTP
    123,  // NTP
    161,  // SNMP
    162,  // SNMP trap
    500,  // IKE/IPSec
    514,  // syslog
    1900, // SSDP/UPnP
    4500, // NAT-T
    5353, // mDNS
];

/// Scan UDP ports on a host.
///
/// Strategy: send a UDP probe to each port and wait for an ICMP "Port Unreachable" response.
/// If no ICMP response is received within the timeout, the port is considered open|filtered.
/// If ICMP unreachable is received, the port is closed.
///
/// This requires raw socket access (CAP_NET_RAW) for ICMP reception.
pub async fn scan_udp_ports(ip: IpAddr, ports: &[u16]) -> Result<Vec<Port>> {
    info!("Scanning {} UDP ports on {}", ports.len(), ip);

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(100));
    let mut handles = Vec::new();

    for &port in ports {
        let sem = sem.clone();
        let handle = tokio::spawn(async move {
            let _permit = sem.acquire_owned().await?;
            let result = probe_udp_port(ip, port).await;
            Ok::<_, anyhow::Error>(result)
        });
        handles.push(handle);
    }

    let mut open_ports = Vec::new();
    for handle in handles {
        match handle.await {
            Ok(Ok(Some(port_info))) => open_ports.push(port_info),
            Ok(Ok(None)) => {}
            Ok(Err(e)) => tracing::debug!("UDP scan error: {}", e),
            Err(e) => tracing::warn!("UDP scan task error: {}", e),
        }
    }

    let confirmed_open = open_ports
        .iter()
        .filter(|p| p.state == PortState::Open)
        .count();
    if confirmed_open > 0 {
        info!(
            "UDP scan complete: {} open / {} other ports on {}",
            confirmed_open,
            open_ports.len().saturating_sub(confirmed_open),
            ip
        );
    } else {
        debug!("UDP scan complete: no confirmed-open ports on {}", ip);
    }
    Ok(open_ports)
}

/// Probe a single UDP port.
/// Sends a UDP packet and waits for ICMP Port Unreachable.
/// Returns Some(Port) with appropriate state, or None on socket error.
async fn probe_udp_port(ip: IpAddr, port: u16) -> Option<Port> {
    let addr = SocketAddr::new(ip, port);
    let timeout = std::time::Duration::from_millis(2000);

    // Build a minimal probe payload based on port
    let probe = build_udp_probe(port);

    // Send UDP packet
    let socket = match tokio::net::UdpSocket::bind("0.0.0.0:0").await {
        Ok(s) => s,
        Err(_) => return None,
    };

    // Connect to set default destination (required for ICMP error delivery)
    if let Err(e) = socket.connect(addr).await {
        debug!("UDP connect to {} failed: {}", addr, e);
        return None;
    }

    // Send the probe
    if socket.send(&probe).await.is_err() {
        return None;
    }

    // Wait for a response or ICMP Port Unreachable
    let mut buf = [0u8; 512];
    let result = tokio::time::timeout(timeout, socket.recv(&mut buf)).await;

    match result {
        Ok(Ok(n)) if n > 0 => {
            // Got a UDP response — port is definitely open
            let banner = String::from_utf8_lossy(&buf[..n])
                .chars()
                .filter(|c| c.is_ascii_graphic() || c.is_ascii_whitespace())
                .take(256)
                .collect::<String>();

            Some(Port {
                number: port,
                protocol: Protocol::UDP,
                state: PortState::Open,
                service: guess_udp_service(port),
                banner: if banner.is_empty() {
                    None
                } else {
                    Some(banner)
                },
            })
        }
        Ok(Err(e)) => {
            // On Linux, ICMP Port Unreachable causes recv() to return
            // ECONNREFUSED on a connected UDP socket.
            if e.kind() == std::io::ErrorKind::ConnectionRefused {
                Some(Port {
                    number: port,
                    protocol: Protocol::UDP,
                    state: PortState::Closed,
                    service: guess_udp_service(port),
                    banner: None,
                })
            } else {
                debug!("UDP recv error on {}: {}", port, e);
                Some(Port {
                    number: port,
                    protocol: Protocol::UDP,
                    state: PortState::OpenFiltered,
                    service: guess_udp_service(port),
                    banner: None,
                })
            }
        }
        _ => {
            // Timeout — no response received. Port is open|filtered.
            Some(Port {
                number: port,
                protocol: Protocol::UDP,
                state: PortState::OpenFiltered,
                service: guess_udp_service(port),
                banner: None,
            })
        }
    }
}

/// Build a minimal UDP probe payload for a given port
fn build_udp_probe(port: u16) -> Vec<u8> {
    match port {
        53 => {
            // DNS query for "google.com" A record
            build_dns_probe()
        }
        123 => {
            // NTP request (LI=0, VN=4, Mode=3 client)
            vec![0x23, 0x00, 0x00, 0x00] // Minimal NTP header
        }
        161 => {
            // SNMP GetRequest for sysDescr (1.3.6.1.2.1.1.1.0)
            // Minimal SNMPv1 GetRequest
            vec![
                0x30, 0x26, 0x02, 0x01, 0x00, 0x04, 0x06, 0x70, 0x75, 0x62, 0x6c, 0x69, 0x63, 0xa0,
                0x19, 0x02, 0x01, 0x00, 0x02, 0x01, 0x00, 0x02, 0x01, 0x00, 0x30, 0x0e, 0x30, 0x0c,
                0x06, 0x08, 0x2b, 0x06, 0x01, 0x02, 0x01, 0x01, 0x01, 0x00, 0x05, 0x00,
            ]
        }
        1900 => {
            // SSDP M-SEARCH
            b"M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\nMX: 3\r\nST: ssdp:all\r\n\r\n".to_vec()
        }
        5353 => {
            // mDNS query
            build_dns_probe() // Similar to DNS but on multicast
        }
        _ => {
            // Generic probe — just send a few bytes
            vec![0x00, 0x01, 0x02, 0x03]
        }
    }
}

/// Build a minimal DNS probe packet
fn build_dns_probe() -> Vec<u8> {
    let mut pkt = Vec::with_capacity(36);
    // Transaction ID
    pkt.extend_from_slice(&[0xAB, 0xCD]);
    // Flags: standard query, recursion desired
    pkt.extend_from_slice(&[0x01, 0x00]);
    // Questions: 1
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);
    // QNAME: google.com
    pkt.extend_from_slice(&[0x06, b'g', b'o', b'o', b'g', b'l', b'e']);
    pkt.extend_from_slice(&[0x03, b'c', b'o', b'm']);
    pkt.push(0x00);
    // QTYPE: A (1), QCLASS: IN (1)
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x01]);
    pkt
}

/// Guess UDP service name
fn guess_udp_service(port: u16) -> Option<String> {
    let service = match port {
        53 => "dns",
        67 => "dhcp",
        68 => "dhcp-client",
        69 => "tftp",
        123 => "ntp",
        161 => "snmp",
        162 => "snmp-trap",
        500 => "ike",
        514 => "syslog",
        1900 => "ssdp",
        4500 => "nat-t",
        5353 => "mdns",
        _ => return None,
    };
    Some(service.to_string())
}

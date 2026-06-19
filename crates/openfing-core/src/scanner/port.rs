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
    21, 22, 23, 25, 53, 80, 110, 111, 135, 139, 143, 443, 445, 993, 995,
    1723, 3306, 3389, 5432, 5900, 8080, 8443, 8888, 9090,
];

/// Well-known ports for top-100 scanning
pub const EXTENDED_PORTS: &[u16] = &[
    21, 22, 23, 25, 53, 80, 110, 111, 135, 139, 143, 443, 445, 465, 513,
    514, 587, 631, 636, 993, 995, 1080, 1433, 1434, 1723, 2049, 2082,
    2083, 2086, 2087, 2095, 2096, 2181, 3000, 3001, 3306, 3389, 5432,
    5900, 5901, 6379, 6667, 6697, 7001, 8000, 8001, 8008, 8009, 8080,
    8081, 8083, 8443, 8880, 8888, 9000, 9001, 9090, 9091, 9200, 9443,
    10000, 11211, 27017, 27018, 28017, 50000, 50070,
];

/// Scan common ports on a host
pub async fn scan_common_ports(ip: IpAddr) -> Result<Vec<Port>> {
    scan_ports(ip, COMMON_PORTS).await
}

/// Scan a specific list of ports
pub async fn scan_ports(ip: IpAddr, ports: &[u16]) -> Result<Vec<Port>> {
    info!("Scanning {} ports on {}", ports.len(), ip);

    let sem = std::sync::Arc::new(tokio::sync::Semaphore::new(200));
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

    info!("Port scan complete: {} open ports on {}", open_ports.len(), ip);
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
        3000 => "ppp",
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
        .filter_map(|p| {
            p.service.as_ref().map(|name| Service {
                name: name.clone(),
                port: p.number,
                protocol: p.protocol.clone(),
                version: None,
                extra_info: p.banner.clone(),
            })
        })
        .collect()
}

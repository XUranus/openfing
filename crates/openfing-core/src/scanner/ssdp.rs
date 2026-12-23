use anyhow::Result;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::time::Duration;
use tracing::{debug, info};

use super::upnp;

const SSDP_MULTICAST: SocketAddr =
    SocketAddr::new(IpAddr::V4(Ipv4Addr::new(239, 255, 255, 250)), 1900);
const SSDP_TIMEOUT_MS: u64 = 3000;

/// A discovered UPnP device via SSDP
#[derive(Debug, Clone)]
pub struct SsdpDevice {
    pub ip: IpAddr,
    pub location: String,
    pub server: Option<String>,
    pub info: Option<upnp::UpnpDeviceInfo>,
}

/// Send SSDP M-SEARCH queries and discover UPnP devices on the network.
///
/// Sends M-SEARCH for root devices, collects responses with LOCATION URLs,
/// then fetches device description XML from each LOCATION.
pub async fn discover_devices() -> Result<Vec<SsdpDevice>> {
    info!("Starting SSDP M-SEARCH discovery");

    // Collect LOCATION URLs from SSDP responses
    let locations = send_msearch().await?;
    info!("SSDP: found {} LOCATION URLs", locations.len());

    // Fetch device descriptions in parallel
    let devices = futures::future::join_all(locations.into_iter().map(
        |(ip, location, server)| async move {
            let info = upnp::fetch_device_description(&location).await;
            if let Some(ref info) = info {
                debug!("SSDP device at {}: {:?}", ip, info);
            }
            SsdpDevice {
                ip,
                location,
                server,
                info,
            }
        },
    ))
    .await;

    info!(
        "SSDP: discovered {} devices with descriptions",
        devices.iter().filter(|d| d.info.is_some()).count()
    );
    Ok(devices)
}

/// Send SSDP M-SEARCH multicast and collect responses.
/// Returns (ip, location_url, server_header) tuples.
async fn send_msearch() -> Result<Vec<(IpAddr, String, Option<String>)>> {
    // Use blocking socket in a spawn_blocking task since SSDP is multicast
    let locations =
        tokio::task::spawn_blocking(|| -> Result<Vec<(IpAddr, String, Option<String>)>> {
            let socket = UdpSocket::bind("0.0.0.0:0")?;
            socket.set_read_timeout(Some(Duration::from_millis(SSDP_TIMEOUT_MS)))?;

            // M-SEARCH for root devices
            let search_requests: &[&str] = &[
                "ssdp:all",
                "upnp:rootdevice",
                "urn:schemas-upnp-org:device:MediaRenderer:1",
                "urn:schemas-upnp-org:device:MediaServer:1",
            ];

            // Send ALL queries first, then collect responses with a single overall deadline
            for st in search_requests {
                let msg = format!(
                    "M-SEARCH * HTTP/1.1\r\n\
                 HOST: 239.255.255.250:1900\r\n\
                 MAN: \"ssdp:discover\"\r\n\
                 MX: 2\r\n\
                 ST: {st}\r\n\
                 \r\n"
                );

                if let Err(e) = socket.send_to(msg.as_bytes(), SSDP_MULTICAST) {
                    debug!("SSDP send failed for ST={}: {}", st, e);
                }
            }

            // Collect all responses under a single overall deadline
            let mut all_locations = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                match socket.recv_from(&mut buf) {
                    Ok((len, src_addr)) => {
                        let response = String::from_utf8_lossy(&buf[..len]);
                        if let Some(location) = parse_header(&response, "LOCATION") {
                            let server = parse_header(&response, "SERVER");
                            let ip = src_addr.ip();
                            if !all_locations.iter().any(|(_, loc, _)| *loc == location) {
                                debug!("SSDP response from {}: LOCATION={}", ip, location);
                                all_locations.push((ip, location, server));
                            }
                        }
                    }
                    Err(ref e)
                        if e.kind() == std::io::ErrorKind::WouldBlock
                            || e.kind() == std::io::ErrorKind::TimedOut =>
                    {
                        break; // Overall deadline reached
                    }
                    Err(_) => break,
                }
            }

            Ok(all_locations)
        })
        .await??;

    Ok(locations)
}

/// Parse an HTTP header value from a response string
fn parse_header(response: &str, header: &str) -> Option<String> {
    let prefix = format!("{header}:");
    for line in response.lines() {
        let trimmed = line.trim();
        if trimmed.to_uppercase().starts_with(&prefix.to_uppercase()) {
            let value = trimmed[prefix.len()..].trim().to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_header() {
        let response = "HTTP/1.1 200 OK\r\n\
                         LOCATION: http://192.168.1.1:49152/rootDesc.xml\r\n\
                         SERVER: Linux/3.0 UPnP/1.0\r\n\
                         ST: upnp:rootdevice\r\n\r\n";

        assert_eq!(
            parse_header(response, "LOCATION").unwrap(),
            "http://192.168.1.1:49152/rootDesc.xml"
        );
        assert_eq!(
            parse_header(response, "SERVER").unwrap(),
            "Linux/3.0 UPnP/1.0"
        );
        assert_eq!(parse_header(response, "ST").unwrap(), "upnp:rootdevice");
        assert_eq!(parse_header(response, "MISSING"), None);
    }
}

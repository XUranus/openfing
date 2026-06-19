use anyhow::Result;
use mdns_sd::{ServiceDaemon, ServiceEvent};
use std::collections::HashMap;
use std::time::Duration;
use tracing::{debug, info};

const MDNS_TIMEOUT_MS: u64 = 5000;

/// A discovered mDNS service
#[derive(Debug, Clone)]
pub struct MdnsService {
    pub name: String,
    pub service_type: String,
    pub hostname: String,
    pub ip: Option<String>,
    pub port: u16,
    pub properties: HashMap<String, String>,
}

/// Discover services on the local network via mDNS
pub async fn discover_services() -> Result<Vec<MdnsService>> {
    let mdns = ServiceDaemon::new()?;

    // Browse common service types
    let service_types = [
        "_http._tcp.local.",
        "_https._tcp.local.",
        "_ssh._tcp.local.",
        "_smb._tcp.local.",
        "_printer._tcp.local.",
        "_ipp._tcp.local.",
        "_airplay._tcp.local.",
        "_raop._tcp.local.",
        "_homekit._tcp.local.",
        "_googlecast._tcp.local.",
        "_spotify-connect._tcp.local.",
        "_androidtvremote._tcp.local.",
    ];

    let mut services = Vec::new();

    for service_type in &service_types {
        let receiver = mdns.browse(service_type)?;

        let deadline = std::time::Instant::now() + Duration::from_millis(MDNS_TIMEOUT_MS);

        while std::time::Instant::now() < deadline {
            match receiver.recv_timeout(Duration::from_millis(500)) {
                Ok(ServiceEvent::ServiceFound(full_name, reg_type)) => {
                    debug!("mDNS service found: {} ({})", full_name, reg_type);
                    // ServiceFound only gives us the name; we'd need to resolve it separately
                    // For now, log it and move on
                }
                Ok(ServiceEvent::ServiceResolved(info)) => {
                    let mut props = HashMap::new();
                    for p in info.get_properties().iter() {
                        props.insert(p.key().to_string(), p.val_str().to_string());
                    }

                    services.push(MdnsService {
                        name: info.get_fullname().to_string(),
                        service_type: service_type.to_string(),
                        hostname: info.get_hostname().to_string(),
                        ip: info.get_addresses().iter().next().map(|a| a.to_string()),
                        port: info.get_port(),
                        properties: props,
                    });
                }
                Ok(ServiceEvent::SearchStarted(_)) => {}
                Err(_) => break,
                _ => {}
            }
        }
    }

    mdns.shutdown()?;
    info!("mDNS discovery: {} services found", services.len());
    Ok(services)
}

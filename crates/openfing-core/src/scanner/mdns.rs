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

/// Look up a TXT property key case-insensitively.
fn prop<'a>(svc: &'a MdnsService, key: &str) -> Option<&'a str> {
    if let Some(v) = svc.properties.get(key) {
        if !v.is_empty() {
            return Some(v.as_str());
        }
    }
    svc.properties
        .iter()
        .find(|(k, v)| k.eq_ignore_ascii_case(key) && !v.is_empty())
        .map(|(_, v)| v.as_str())
}

/// Extract a human-readable device model name from mDNS service properties.
///
/// Different service types expose model info in different TXT record keys:
/// - `_googlecast._tcp`: `md` = model name (e.g., "Xiaomi Mi 10", "Chromecast Ultra")
/// - `_airplay._tcp`: `model` = Apple hardware model (e.g., "iPhone13,2"), `am` = alternative
/// - `_homekit._tcp`: `md` = model name
/// - `_http._tcp` / `_https._tcp`: `model` key if present
pub fn extract_model_from_service(svc: &MdnsService) -> Option<String> {
    let st = svc.service_type.to_lowercase();

    if st.contains("googlecast") {
        // Google Cast: md = model name, fn = friendly name
        if let Some(md) = svc.properties.get("md") {
            if !md.is_empty() {
                return Some(md.clone());
            }
        }
        if let Some(fn_) = svc.properties.get("fn") {
            if !fn_.is_empty() {
                return Some(fn_.clone());
            }
        }
    } else if st.contains("airplay") {
        // AirPlay: model = Apple hardware model, am = alternative model
        // e.g., model=iPhone13,2 → "iPhone 12 Pro"
        if let Some(model) = svc.properties.get("model") {
            if !model.is_empty() {
                // Try to resolve Apple model identifier to friendly name
                return Some(resolve_apple_model(model));
            }
        }
        if let Some(am) = svc.properties.get("am") {
            if !am.is_empty() {
                return Some(resolve_apple_model(am));
            }
        }
    } else if st.contains("homekit") {
        // HomeKit: md = model name
        if let Some(md) = svc.properties.get("md") {
            if !md.is_empty() {
                return Some(md.clone());
            }
        }
    }

    // Generic: try common TXT record keys (printers expose `ty` / `usb_MDL`)
    for key in &[
        "model", "device", "product", "md", "ty", "usb_MDL", "usb_mdl",
    ] {
        if let Some(val) = prop(svc, key) {
            return Some(val.to_string());
        }
    }

    None
}

/// Extract a vendor/manufacturer from mDNS TXT records when devices expose it.
/// Many smart-home devices publish `manufacturer`, `vendor`, `brand`, `mn`
/// (manufacturer name) or `model` fields even when MAC addresses are hidden.
pub fn extract_vendor_from_service(svc: &MdnsService) -> Option<String> {
    let vendor_keys = [
        "manufacturer",
        "manufacturer_name",
        "vendor",
        "brand",
        "make",
        "mfg",
        "usb_mfg",
        "mn",
    ];
    for (key, value) in &svc.properties {
        if vendor_keys.contains(&key.to_lowercase().as_str()) {
            let value = value.trim();
            if !value.is_empty() {
                return Some(
                    crate::fingerprint::infer_vendor_from_text(value)
                        .unwrap_or_else(|| value.to_string()),
                );
            }
        }
    }

    // Infer from common model/name TXT keys (e.g. "Xiaomi Mi 10", "EPSON L3250").
    for key in [
        "model", "md", "device", "product", "fn", "am", "ty", "usb_mdl",
    ] {
        if let Some(value) = prop(svc, key) {
            if let Some(vendor) = crate::fingerprint::infer_vendor_from_text(value) {
                return Some(vendor);
            }
        }
    }

    let st = svc.service_type.to_lowercase();
    // Apple ecosystem services.
    if st.contains("airplay")
        || st.contains("raop")
        || st.contains("homekit")
        || st.contains("hap")
        || st.contains("companion-link")
        || st.contains("touch-able")
        || st.contains("appletv")
    {
        return Some("Apple".into());
    }
    // ESPHome devices are almost always ESP32/ESP8266 based.
    if st.contains("esphomelib") {
        return Some("Espressif".into());
    }
    // Google Cast defaults to Google when no stronger model/vendor hint exists.
    if st.contains("googlecast") {
        return Some("Google".into());
    }
    None
}

/// Extract a MAC address from mDNS TXT records (AirPlay/HomeKit expose
/// `deviceid` such as `AA:BB:CC:DD:EE:FF`).
pub fn extract_mac_from_service(svc: &MdnsService) -> Option<String> {
    for key in ["deviceid", "deviceId", "device_id", "mac", "MAC"] {
        if let Some(value) = svc.properties.get(key) {
            let norm = value.trim().replace('-', ":").to_uppercase();
            let parts: Vec<&str> = norm.split(':').collect();
            if parts.len() == 6
                && parts
                    .iter()
                    .all(|p| p.len() == 2 && u8::from_str_radix(p, 16).is_ok())
            {
                return Some(norm);
            }
            // deviceid may be a 12-char hex string without separators
            if norm.len() == 12 && norm.chars().all(|c| c.is_ascii_hexdigit()) {
                let fmt = norm
                    .as_bytes()
                    .chunks(2)
                    .map(|c| std::str::from_utf8(c).unwrap_or(""))
                    .collect::<Vec<_>>()
                    .join(":");
                return Some(fmt);
            }
        }
    }
    None
}

/// Resolve an Apple model identifier (e.g., "iPhone13,2") to a friendly name.
/// Falls back to the raw identifier if unknown.
fn resolve_apple_model(model: &str) -> String {
    let m = model.to_lowercase();

    // iPhone models
    if m.starts_with("iphone") {
        let friendly = match m.as_str() {
            "iphone17,1" => "iPhone 16 Pro Max",
            "iphone17,2" => "iPhone 16 Pro",
            "iphone17,3" => "iPhone 16",
            "iphone17,4" => "iPhone 16 Plus",
            "iphone16,1" => "iPhone 15 Pro Max",
            "iphone16,2" => "iPhone 15 Pro",
            "iphone15,4" => "iPhone 15",
            "iphone15,5" => "iPhone 15 Plus",
            "iphone14,2" => "iPhone 13 Pro",
            "iphone14,3" => "iPhone 13 Pro Max",
            "iphone14,4" => "iPhone 13 mini",
            "iphone14,5" => "iPhone 13",
            "iphone13,1" => "iPhone 12 mini",
            "iphone13,2" => "iPhone 12",
            "iphone13,3" => "iPhone 12 Pro",
            "iphone13,4" => "iPhone 12 Pro Max",
            "iphone12,1" => "iPhone 11",
            "iphone12,3" => "iPhone 11 Pro",
            "iphone12,5" => "iPhone 11 Pro Max",
            "iphone11,2" => "iPhone XS",
            "iphone11,4" => "iPhone XS Max",
            "iphone11,6" => "iPhone XS Max",
            "iphone11,8" => "iPhone XR",
            "iphone10,1" => "iPhone 8",
            "iphone10,2" => "iPhone 8 Plus",
            "iphone10,3" => "iPhone X",
            "iphone10,4" => "iPhone 8",
            "iphone10,5" => "iPhone 8 Plus",
            "iphone10,6" => "iPhone X",
            _ => "",
        };
        if !friendly.is_empty() {
            return friendly.to_string();
        }
    }

    // iPad models
    if m.starts_with("ipad") {
        let friendly = match m.as_str() {
            "ipad13,18" => "iPad (10th gen)",
            "ipad13,19" => "iPad (10th gen)",
            "ipad14,3" => "iPad Pro 11-inch (4th gen)",
            "ipad14,4" => "iPad Pro 11-inch (4th gen)",
            "ipad14,5" => "iPad Pro 12.9-inch (6th gen)",
            "ipad14,6" => "iPad Pro 12.9-inch (6th gen)",
            "ipad16,3" => "iPad Pro 11-inch M4",
            "ipad16,4" => "iPad Pro 11-inch M4",
            "ipad16,5" => "iPad Pro 13-inch M4",
            "ipad16,6" => "iPad Pro 13-inch M4",
            _ => "",
        };
        if !friendly.is_empty() {
            return friendly.to_string();
        }
    }

    // Mac models
    if m.starts_with("macbookair") {
        return format!("MacBook Air ({model})");
    }
    if m.starts_with("macbookpro") {
        return format!("MacBook Pro ({model})");
    }
    if m.starts_with("imac") {
        return format!("iMac ({model})");
    }
    if m.starts_with("macmini") {
        return format!("Mac mini ({model})");
    }

    // Apple TV, HomePod, etc.
    if m.starts_with("appletv") {
        return "Apple TV".to_string();
    }
    if m.starts_with("audioproduct") || m.starts_with("homepod") {
        return "HomePod".to_string();
    }

    // Fallback: return the raw model with "Apple" prefix
    format!("Apple {model}")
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
        "_workstation._tcp.local.",
        "_device-info._tcp.local.",
        "_printer._tcp.local.",
        "_ipp._tcp.local.",
        "_ipps._tcp.local.",
        "_scanner._tcp.local.",
        "_afpovertcp._tcp.local.",
        "_daap._tcp.local.",
        "_airplay._tcp.local.",
        "_raop._tcp.local.",
        "_homekit._tcp.local.",
        "_hap._tcp.local.",
        "_companion-link._tcp.local.",
        "_touch-able._tcp.local.",
        "_appletv-v2._tcp.local.",
        "_googlecast._tcp.local.",
        "_spotify-connect._tcp.local.",
        "_androidtvremote._tcp.local.",
        "_esphomelib._tcp.local.",
        "_matter._tcp.local.",
        crate::scanner::agent::AGENT_SERVICE_TYPE,
    ];

    // Browse all service types concurrently
    let mdns_ref = &mdns;
    let handles: Vec<_> = service_types
        .iter()
        .map(|service_type| {
            let st = service_type.to_string();
            let receiver = mdns_ref.browse(service_type);
            (st, receiver)
        })
        .collect();

    let mut services = Vec::new();

    // Collect results from all browses in parallel using tokio::spawn
    let mut tasks = Vec::new();
    for (st, receiver_result) in handles {
        let receiver = match receiver_result {
            Ok(r) => r,
            Err(e) => {
                debug!("mDNS browse failed for {}: {}", st, e);
                continue;
            }
        };
        let task = tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            let deadline = std::time::Instant::now() + Duration::from_millis(MDNS_TIMEOUT_MS);
            while std::time::Instant::now() < deadline {
                match receiver.recv_timeout(Duration::from_millis(500)) {
                    Ok(ServiceEvent::ServiceResolved(info)) => {
                        let mut props = HashMap::new();
                        for p in info.get_properties().iter() {
                            props.insert(p.key().to_string(), p.val_str().to_string());
                        }
                        found.push(MdnsService {
                            name: info.get_fullname().to_string(),
                            service_type: st.clone(),
                            hostname: info.get_hostname().to_string(),
                            ip: info
                                .get_addresses()
                                .iter()
                                .find(|a| a.is_ipv4())
                                .or_else(|| info.get_addresses().iter().next())
                                .map(|a| a.to_string()),
                            port: info.get_port(),
                            properties: props,
                        });
                    }
                    Ok(ServiceEvent::SearchStarted(_)) => {}
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            found
        });
        tasks.push(task);
    }

    for task in tasks {
        match task.await {
            Ok(found) => services.extend(found),
            Err(e) => debug!("mDNS browse task panicked: {}", e),
        }
    }

    mdns.shutdown()?;
    info!("mDNS discovery: {} services found", services.len());
    Ok(services)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_service(service_type: &str, props: Vec<(&str, &str)>) -> MdnsService {
        let mut properties = HashMap::new();
        for (k, v) in props {
            properties.insert(k.to_string(), v.to_string());
        }
        MdnsService {
            name: "Test._googlecast._tcp.local.".to_string(),
            service_type: service_type.to_string(),
            hostname: "test.local.".to_string(),
            ip: Some("192.168.1.50".to_string()),
            port: 8009,
            properties,
        }
    }

    #[test]
    fn test_googlecast_model() {
        let svc = make_service(
            "_googlecast._tcp.local.",
            vec![
                ("md", "Xiaomi Mi 10"),
                ("fn", "Living Room TV"),
                ("id", "abc123"),
            ],
        );
        assert_eq!(extract_model_from_service(&svc).unwrap(), "Xiaomi Mi 10");
    }

    #[test]
    fn test_googlecast_fallback_to_fn() {
        let svc = make_service("_googlecast._tcp.local.", vec![("fn", "Chromecast Ultra")]);
        assert_eq!(
            extract_model_from_service(&svc).unwrap(),
            "Chromecast Ultra"
        );
    }

    #[test]
    fn test_airplay_model() {
        let svc = make_service(
            "_airplay._tcp.local.",
            vec![("model", "iPhone13,2"), ("deviceid", "AA:BB:CC:DD:EE:FF")],
        );
        assert_eq!(extract_model_from_service(&svc).unwrap(), "iPhone 12");
    }

    #[test]
    fn test_airplay_am_fallback() {
        let svc = make_service("_airplay._tcp.local.", vec![("am", "iPhone14,2")]);
        assert_eq!(extract_model_from_service(&svc).unwrap(), "iPhone 13 Pro");
    }

    #[test]
    fn test_homekit_model() {
        let svc = make_service("_homekit._tcp.local.", vec![("md", "Smart Bulb")]);
        assert_eq!(extract_model_from_service(&svc).unwrap(), "Smart Bulb");
    }

    #[test]
    fn test_generic_model_key() {
        let svc = make_service("_http._tcp.local.", vec![("model", "TP-Link Archer C7")]);
        assert_eq!(
            extract_model_from_service(&svc).unwrap(),
            "TP-Link Archer C7"
        );
    }

    #[test]
    fn test_no_model_returns_none() {
        let svc = make_service("_http._tcp.local.", vec![("name", "some device")]);
        assert_eq!(extract_model_from_service(&svc), None);
    }

    #[test]
    fn test_printer_txt_model_and_vendor() {
        let svc = make_service(
            "_ipp._tcp.local.",
            vec![
                ("usb_MFG", "EPSON"),
                ("usb_MDL", "EPSON L3250 Series"),
                ("ty", "EPSON L3250 Series"),
            ],
        );
        assert_eq!(
            extract_model_from_service(&svc).unwrap(),
            "EPSON L3250 Series"
        );
        assert_eq!(extract_vendor_from_service(&svc).unwrap(), "Epson");
    }

    #[test]
    fn test_service_type_vendor_hints() {
        let apple = make_service("_touch-able._tcp.local.", vec![]);
        assert_eq!(extract_vendor_from_service(&apple).unwrap(), "Apple");
        let google = make_service("_googlecast._tcp.local.", vec![]);
        assert_eq!(extract_vendor_from_service(&google).unwrap(), "Google");
        let esphome = make_service("_esphomelib._tcp.local.", vec![]);
        assert_eq!(extract_vendor_from_service(&esphome).unwrap(), "Espressif");
    }

    #[test]
    fn test_apple_model_iphone() {
        assert_eq!(resolve_apple_model("iPhone13,2"), "iPhone 12");
        assert_eq!(resolve_apple_model("iPhone16,1"), "iPhone 15 Pro Max");
        assert_eq!(resolve_apple_model("iPhone17,3"), "iPhone 16");
    }

    #[test]
    fn test_apple_model_unknown() {
        assert_eq!(resolve_apple_model("iPhone99,9"), "Apple iPhone99,9");
    }

    #[test]
    fn test_apple_model_ipad() {
        assert_eq!(resolve_apple_model("iPad16,3"), "iPad Pro 11-inch M4");
    }

    #[test]
    fn test_apple_model_macbook() {
        assert_eq!(
            resolve_apple_model("MacBookAir10,1"),
            "MacBook Air (MacBookAir10,1)"
        );
    }
}

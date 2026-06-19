pub mod oui;
pub mod ports;
pub mod banner;

use crate::model::*;
use tracing::debug;

/// Fingerprint a device based on all available information
pub fn identify_device(device: &mut Device) {
    // 1. Try MAC vendor
    if let Some(mac) = &device.mac {
        if let Some(oui) = mac.oui() {
            if let Some(vendor) = oui::lookup_vendor(oui) {
                let dt = classify_by_vendor(&vendor);
                if dt != DeviceType::Unknown {
                    debug!("Device {} classified by vendor {}", device.ip, &vendor);
                    device.device_type = dt;
                    device.vendor = Some(vendor);
                    return;
                }
                device.vendor = Some(vendor);
            }
        }
    }

    // 2. Try open ports
    let port_dt = ports::classify_by_ports(&device.open_ports);
    if port_dt != DeviceType::Unknown {
        device.device_type = port_dt;
        return;
    }

    // 3. Try banners
    for port in &device.open_ports {
        if let Some(banner) = &port.banner {
            if let Some(dt) = banner::classify_by_banner(banner) {
                device.device_type = dt;
                return;
            }
        }
    }
}

/// Classify device type by MAC vendor name.
/// Only return a type for vendors with unambiguous device categories.
/// Ambiguous vendors (Apple, Samsung, Sony, etc.) return Unknown so
/// port/banner heuristics can disambiguate.
fn classify_by_vendor(vendor: &str) -> DeviceType {
    let v = vendor.to_lowercase();

    // Network equipment vendors — unambiguous
    if v.contains("cisco") || v.contains("netgear") || v.contains("tp-link") ||
       v.contains("d-link") || v.contains("ubiquiti") || v.contains("mikrotik") ||
       v.contains("arista") || v.contains("juniper") {
        return DeviceType::Router;
    }

    // Printer vendors — unambiguous
    if v.contains("canon") || v.contains("epson") || v.contains("brother") ||
       v.contains("xerox") || v.contains("ricoh") || v.contains("hp laserjet") {
        return DeviceType::Printer;
    }

    // Camera vendors — unambiguous
    if v.contains("hikvision") || v.contains("dahua") || v.contains("axis") {
        return DeviceType::Camera;
    }

    // Pure smartphone vendors
    if v.contains("oneplus") || v.contains("oppo") || v.contains("vivo") ||
       v.contains("realme") || v.contains("nothing") {
        return DeviceType::Smartphone;
    }

    // Smart TV vendors
    if v.contains("roku") || v.contains("hisense") || v.contains("tcl") ||
       v.contains("vizio") {
        return DeviceType::SmartTV;
    }

    // Ambiguous vendors — return Unknown to let port/banner heuristics decide
    DeviceType::Unknown
}

/// Run fingerprinting on a list of devices
pub fn fingerprint_all(devices: &mut [Device]) {
    for device in devices.iter_mut() {
        identify_device(device);
    }
}

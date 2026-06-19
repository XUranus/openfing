pub mod oui;
pub mod ports;
pub mod banner;

use crate::model::*;
use tracing::debug;

/// Fingerprint a device based on all available information
pub fn identify_device(device: &mut Device) {
    // 1. Try MAC vendor
    if let Some(mac) = &device.mac {
        if let Some(vendor) = oui::lookup_vendor(mac.oui()) {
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

/// Classify device type by MAC vendor name
fn classify_by_vendor(vendor: &str) -> DeviceType {
    let v = vendor.to_lowercase();

    if v.contains("apple") {
        return DeviceType::Smartphone; // Could be any Apple device
    }
    if v.contains("samsung") || v.contains("huawei") || v.contains("xiaomi") ||
       v.contains("oneplus") || v.contains("oppo") || v.contains("vivo") {
        return DeviceType::Smartphone;
    }
    if v.contains("cisco") || v.contains("netgear") || v.contains("tp-link") ||
       v.contains("d-link") || v.contains("ubiquiti") || v.contains("mikrotik") ||
       v.contains("arista") || v.contains("juniper") {
        return DeviceType::Router;
    }
    if v.contains("intel") || v.contains("dell") || v.contains("lenovo") ||
       v.contains("hp inc") || v.contains("hewlett") || v.contains("asus") {
        return DeviceType::Desktop;
    }
    if v.contains("sony") || v.contains("lg electronics") || v.contains("hisense") ||
       v.contains("tcl") || v.contains("roku") || v.contains("vizio") {
        return DeviceType::SmartTV;
    }
    if v.contains("canon") || v.contains("epson") || v.contains("brother") ||
       v.contains("xerox") || v.contains("ricoh") {
        return DeviceType::Printer;
    }
    if v.contains("amazon") || v.contains("google") || v.contains("nest") {
        return DeviceType::IoT;
    }
    if v.contains("nintendo") || v.contains("microsoft") {
        return DeviceType::GameConsole;
    }
    if v.contains("hikvision") || v.contains("dahua") || v.contains("axis") {
        return DeviceType::Camera;
    }

    DeviceType::Unknown
}

/// Run fingerprinting on a list of devices
pub fn fingerprint_all(devices: &mut [Device]) {
    for device in devices.iter_mut() {
        identify_device(device);
    }
}

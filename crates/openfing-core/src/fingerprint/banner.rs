use crate::model::DeviceType;

/// Classify device type from a banner string
pub fn classify_by_banner(banner: &str) -> Option<DeviceType> {
    let b = banner.to_lowercase();

    if b.contains("microsoft windows") || b.contains("windows nt") {
        return Some(DeviceType::Desktop);
    }
    if b.contains("ubuntu") || b.contains("debian") || b.contains("centos") ||
       b.contains("fedora") || b.contains("linux") {
        return Some(DeviceType::Server);
    }
    if b.contains("macos") || b.contains("darwin") || b.contains("apple") {
        return Some(DeviceType::Laptop);
    }
    if b.contains("android") {
        return Some(DeviceType::Smartphone);
    }
    if b.contains("iphone") || b.contains("ipad") || b.contains("ios") {
        return Some(DeviceType::Smartphone);
    }
    if b.contains("apache") || b.contains("nginx") || b.contains("iis") {
        return Some(DeviceType::Server);
    }
    if b.contains("cisco") || b.contains("mikrotik") || b.contains("routeros") {
        return Some(DeviceType::Router);
    }
    if b.contains("samsung") || b.contains("smart tv") || b.contains("tizen") {
        return Some(DeviceType::SmartTV);
    }
    if b.contains("roku") {
        return Some(DeviceType::SmartTV);
    }
    if b.contains("sonos") {
        return Some(DeviceType::IoT);
    }
    if b.contains("hikvision") || b.contains("dahua") || b.contains("ip camera") {
        return Some(DeviceType::Camera);
    }
    if b.contains("printer") || b.contains("hp laserjet") || b.contains("canon") {
        return Some(DeviceType::Printer);
    }
    if b.contains("playstation") || b.contains("xbox") || b.contains("nintendo") {
        return Some(DeviceType::GameConsole);
    }
    if b.contains("amazon echo") || b.contains("alexa") {
        return Some(DeviceType::IoT);
    }
    if b.contains("chromecast") || b.contains("google home") {
        return Some(DeviceType::IoT);
    }

    None
}

use crate::model::DeviceType;

/// Classify device type from a banner string.
/// Order matters: more specific checks come before general ones.
pub fn classify_by_banner(banner: &str) -> Option<DeviceType> {
    if banner.len() < 4 {
        return None;
    }
    let b = banner.to_lowercase();

    // Network equipment — check BEFORE "ios" to avoid misclassifying Cisco IOS
    if b.contains("cisco") || b.contains("mikrotik") || b.contains("routeros") {
        return Some(DeviceType::Router);
    }

    if b.contains("microsoft windows") || b.contains("windows nt") {
        return Some(DeviceType::Desktop);
    }

    // Linux distros — only classify as Server when combined with server software
    if b.contains("ubuntu") || b.contains("debian") || b.contains("centos") || b.contains("fedora")
    {
        return Some(DeviceType::Server);
    }

    if b.contains("macos") || b.contains("darwin") {
        return Some(DeviceType::Laptop);
    }

    if b.contains("android") {
        return Some(DeviceType::Smartphone);
    }

    // "ios" alone matches Cisco IOS — use more specific patterns for Apple
    if b.contains("iphone") || b.contains("ipad") || b.contains("iphone os") {
        return Some(DeviceType::Smartphone);
    }

    if b.contains("apache")
        || b.contains("nginx")
        || b.contains("iis")
        || b.contains("sshd")
        || b.contains("openssh")
    {
        return Some(DeviceType::Server);
    }

    if b.contains("samsung") || b.contains("smart tv") || b.contains("tizen") {
        return Some(DeviceType::SmartTV);
    }

    if b.contains("roku") {
        return Some(DeviceType::SmartTV);
    }

    if b.contains("sonos")
        || b.contains("amazon echo")
        || b.contains("alexa")
        || b.contains("chromecast")
        || b.contains("google home")
        || b.contains("homepod")
        || b.contains("bose")
        || b.contains("jbl")
    {
        return Some(DeviceType::Speaker);
    }

    if b.contains("hikvision") || b.contains("dahua") || b.contains("ip camera") {
        return Some(DeviceType::Camera);
    }

    if b.contains("synology") || b.contains("qnap") || b.contains("diskstation") {
        return Some(DeviceType::NAS);
    }

    if b.contains("printer") || b.contains("hp laserjet") || b.contains("canon") {
        return Some(DeviceType::Printer);
    }

    if b.contains("playstation") || b.contains("xbox") || b.contains("nintendo") {
        return Some(DeviceType::GameConsole);
    }

    // Generic "linux" without specific distro — don't assume Server
    // Could be router, IoT, Raspberry Pi, etc.
    if b.contains("linux") || b.contains("apple") {
        return None; // Let other heuristics decide
    }

    None
}

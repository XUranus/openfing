use crate::model::*;

/// Classify device type based on open ports.
/// UDP ports are also included in the port list.
pub fn classify_by_ports(ports: &[Port]) -> DeviceType {
    // Only consider OPEN ports for classification — Closed/OpenFiltered are noise
    let tcp_ports: Vec<u16> = ports
        .iter()
        .filter(|p| p.protocol == Protocol::TCP && p.state == PortState::Open)
        .map(|p| p.number)
        .collect();
    let udp_ports: Vec<u16> = ports
        .iter()
        .filter(|p| p.protocol == Protocol::UDP && p.state == PortState::Open)
        .map(|p| p.number)
        .collect();

    // ── Router / Network device ──
    // SNMP (161), BGP (179), MikroTik Winbox (8291) — strong signals
    if udp_ports.contains(&161) || tcp_ports.contains(&179) || tcp_ports.contains(&8291) {
        return DeviceType::Router;
    }
    // DNS (53) + HTTP admin (80/443) — very common router profile
    if (tcp_ports.contains(&53) || udp_ports.contains(&53))
        && (tcp_ports.contains(&80) || tcp_ports.contains(&443))
    {
        return DeviceType::Router;
    }
    // UPnP (1900) + HTTP — typical for routers, IoT gateways
    if udp_ports.contains(&1900) && tcp_ports.contains(&80) {
        return DeviceType::Router;
    }

    // ── Apple mobile device (lockdownd / Wi-Fi sync) ──
    if tcp_ports.contains(&62078) {
        return DeviceType::Smartphone;
    }

    // ── Printer ──
    if tcp_ports.contains(&631) || tcp_ports.contains(&9100) || tcp_ports.contains(&515) {
        return DeviceType::Printer;
    }

    // ── Smart TV / Streaming ──
    if tcp_ports.contains(&8008) || tcp_ports.contains(&8009) {
        return DeviceType::SmartTV; // Chromecast
    }
    if tcp_ports.contains(&3689) || tcp_ports.contains(&7000) {
        return DeviceType::SmartTV; // AirPlay
    }

    // ── Game console ──
    if tcp_ports.contains(&3074) {
        return DeviceType::GameConsole;
    } // Xbox
    if tcp_ports.contains(&9293) || tcp_ports.contains(&3478) {
        return DeviceType::GameConsole; // PlayStation
    }

    // ── Server ──
    let server_ports = [22, 3306, 5432, 6379, 27017, 8080, 443, 80];
    let server_count = server_ports
        .iter()
        .filter(|p| tcp_ports.contains(p))
        .count();
    if server_count >= 3 {
        return DeviceType::Server;
    }

    // ── Desktop / Laptop ──
    if tcp_ports.contains(&3389) || tcp_ports.contains(&5900) {
        return DeviceType::Desktop; // RDP or VNC
    }
    if tcp_ports.contains(&135) || tcp_ports.contains(&445) || tcp_ports.contains(&139) {
        return DeviceType::Desktop; // Windows SMB/RPC/NetBIOS
    }
    if tcp_ports.contains(&22) && !tcp_ports.contains(&3306) && !tcp_ports.contains(&5432) {
        return DeviceType::Laptop; // SSH without DB = probably workstation
    }

    // ── Camera ──
    if tcp_ports.contains(&554) || tcp_ports.contains(&8554) {
        return DeviceType::Camera;
    }

    // ── NAS ──
    if tcp_ports.contains(&2049) || tcp_ports.contains(&5000) || tcp_ports.contains(&5001) {
        return DeviceType::NAS; // NFS or Synology
    }

    // ── IoT / Smart Home ──
    // MQTT ports — strong indicator of IoT devices
    if tcp_ports.contains(&1883) || tcp_ports.contains(&8883) {
        return DeviceType::IoT;
    }
    // CoAP (5683) — constrained IoT devices
    if tcp_ports.contains(&5683) || udp_ports.contains(&5683) {
        return DeviceType::IoT;
    }

    // ── Speaker / Audio ──
    // Sonos HTTP API (1400) or TuneIn control
    if tcp_ports.contains(&1400) || tcp_ports.contains(&1443) {
        return DeviceType::Speaker;
    }

    DeviceType::Unknown
}

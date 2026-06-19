use crate::model::*;

/// Classify device type based on open ports
pub fn classify_by_ports(ports: &[Port]) -> DeviceType {
    let port_nums: Vec<u16> = ports.iter().map(|p| p.number).collect();

    // Router/Network device indicators
    if port_nums.contains(&161) || port_nums.contains(&179) || port_nums.contains(&8291) {
        return DeviceType::Router;
    }

    // Printer indicators
    if port_nums.contains(&631) || port_nums.contains(&9100) {
        return DeviceType::Printer;
    }

    // Smart TV indicators
    if port_nums.contains(&8008) || port_nums.contains(&8009) || port_nums.contains(&8443) {
        if port_nums.contains(&3689) || port_nums.contains(&7000) {
            return DeviceType::SmartTV;
        }
    }

    // Game console indicators
    if port_nums.contains(&3074) {
        return DeviceType::GameConsole; // Xbox
    }
    if port_nums.contains(&9293) || port_nums.contains(&3478) || port_nums.contains(&3479) {
        return DeviceType::GameConsole; // PlayStation
    }

    // Server indicators
    let server_ports = [22, 3306, 5432, 6379, 27017, 8080, 443, 80];
    let server_count = server_ports.iter().filter(|p| port_nums.contains(p)).count();
    if server_count >= 3 {
        return DeviceType::Server;
    }

    // Desktop/Laptop indicators
    if port_nums.contains(&3389) || port_nums.contains(&5900) {
        return DeviceType::Desktop;
    }
    if port_nums.contains(&135) || port_nums.contains(&445) || port_nums.contains(&139) {
        return DeviceType::Desktop; // Windows
    }
    if port_nums.contains(&22) && !port_nums.contains(&3306) && !port_nums.contains(&5432) {
        return DeviceType::Laptop; // SSH but not a server
    }

    // Camera indicators
    if port_nums.contains(&554) || port_nums.contains(&8554) {
        return DeviceType::Camera;
    }

    DeviceType::Unknown
}

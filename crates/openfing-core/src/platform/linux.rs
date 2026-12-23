use anyhow::Result;
use std::collections::HashMap;
use std::net::IpAddr;

/// Get default gateways from /proc/net/route
pub fn get_gateways() -> Result<HashMap<String, IpAddr>> {
    let content = std::fs::read_to_string("/proc/net/route")?;
    let mut gateways = HashMap::new();

    for line in content.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 3 {
            let iface = fields[0];
            let destination = fields[1];
            let gateway_hex = fields[2];

            // Default route has destination 00000000
            if destination == "00000000" && gateway_hex != "00000000" {
                if let Ok(gw_u32) = u32::from_str_radix(gateway_hex, 16) {
                    // /proc/net/route gateway is in host byte order (little-endian on x86).
                    // Convert to network byte order (big-endian) for IpAddr::from().
                    let gw = IpAddr::V4(std::net::Ipv4Addr::from(gw_u32.to_be()));
                    gateways.insert(iface.to_string(), gw);
                }
            }
        }
    }

    Ok(gateways)
}

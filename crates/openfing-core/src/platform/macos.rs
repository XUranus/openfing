use anyhow::Result;
use std::collections::HashMap;
use std::net::IpAddr;
use std::process::Command;

/// Get default gateways using `netstat -rn`
pub fn get_gateways() -> Result<HashMap<String, IpAddr>> {
    let output = Command::new("netstat")
        .args(["-rn", "-f", "inet"])
        .output()?;
    let content = String::from_utf8(output.stdout)?;
    let mut gateways = HashMap::new();

    let mut in_routing_table = false;
    for line in content.lines() {
        if line.starts_with("Destination") {
            in_routing_table = true;
            continue;
        }
        if !in_routing_table {
            continue;
        }

        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() >= 6 && fields[0] == "default" {
            if let Ok(gw) = fields[1].parse::<IpAddr>() {
                let iface = fields[3].to_string();
                gateways.insert(iface, gw);
            }
        }
    }

    Ok(gateways)
}

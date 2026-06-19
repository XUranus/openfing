use anyhow::Result;
use std::net::IpAddr;
use std::process::Command;

/// Get default gateway using `ipconfig`
pub fn get_default_gateway() -> Result<Option<IpAddr>> {
    let output = Command::new("ipconfig").output()?;
    let content = String::from_utf8(output.stdout)?;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.contains("Default Gateway") || trimmed.contains("默认网关") {
            let parts: Vec<&str> = trimmed.split(':').collect();
            if parts.len() >= 2 {
                let gw_str = parts[1].trim();
                if let Ok(gw) = gw_str.parse::<IpAddr>() {
                    return Ok(Some(gw));
                }
            }
        }
    }

    Ok(None)
}

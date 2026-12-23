use crate::model::*;
use std::net::IpAddr;

/// Analyze a device for security findings based on open ports
pub fn analyze_device(device: &Device) -> Vec<SecurityFinding> {
    let mut findings = Vec::new();

    for port in &device.open_ports {
        if port.state != PortState::Open {
            continue;
        }
        if let Some(finding) = analyze_port(port) {
            findings.push(finding);
        }
    }

    findings
}

/// Analyze a single port for security risks
fn analyze_port(port: &Port) -> Option<SecurityFinding> {
    match port.number {
        21 => Some(SecurityFinding {
            severity: RiskLevel::High,
            title: "FTP service exposed".into(),
            description: "FTP transmits credentials and data in cleartext".into(),
            port: Some(21),
            recommendation: "Replace with SFTP or SCP for file transfers".into(),
        }),
        23 => Some(SecurityFinding {
            severity: RiskLevel::High,
            title: "Telnet service exposed".into(),
            description: "Telnet transmits all data including passwords in cleartext".into(),
            port: Some(23),
            recommendation: "Disable Telnet and use SSH (port 22) instead".into(),
        }),
        25 => Some(SecurityFinding {
            severity: RiskLevel::Medium,
            title: "SMTP service exposed".into(),
            description: "Open SMTP can be abused for spam relay if not properly configured".into(),
            port: Some(25),
            recommendation: "Ensure SMTP requires authentication and is not an open relay".into(),
        }),
        135 => Some(SecurityFinding {
            severity: RiskLevel::High,
            title: "Microsoft RPC exposed".into(),
            description: "Port 135 is commonly targeted by Windows malware and worms".into(),
            port: Some(135),
            recommendation: "Block port 135 at the firewall unless explicitly needed".into(),
        }),
        139 | 445 => Some(SecurityFinding {
            severity: RiskLevel::High,
            title: "SMB/CIFS file sharing exposed".into(),
            description: "SMB ports are frequent targets for ransomware (WannaCry, EternalBlue)"
                .into(),
            port: Some(port.number),
            recommendation: "Disable SMBv1, restrict access to trusted networks only".into(),
        }),
        1433 => Some(SecurityFinding {
            severity: RiskLevel::Critical,
            title: "Microsoft SQL Server exposed".into(),
            description: "Database port accessible from the network — risk of data breach".into(),
            port: Some(1433),
            recommendation: "Restrict to localhost or trusted IPs, use firewall rules".into(),
        }),
        3306 => Some(SecurityFinding {
            severity: RiskLevel::Critical,
            title: "MySQL database exposed".into(),
            description: "Database port accessible from the network — risk of data breach".into(),
            port: Some(3306),
            recommendation: "Restrict to localhost or trusted IPs, use firewall rules".into(),
        }),
        3389 => Some(SecurityFinding {
            severity: RiskLevel::High,
            title: "Remote Desktop exposed".into(),
            description: "RDP is frequently targeted by brute-force attacks and BlueKeep exploits"
                .into(),
            port: Some(3389),
            recommendation: "Use VPN for remote access, enable NLA, restrict by IP".into(),
        }),
        5432 => Some(SecurityFinding {
            severity: RiskLevel::Critical,
            title: "PostgreSQL database exposed".into(),
            description: "Database port accessible from the network — risk of data breach".into(),
            port: Some(5432),
            recommendation: "Restrict to localhost or trusted IPs, use firewall rules".into(),
        }),
        5900 => Some(SecurityFinding {
            severity: RiskLevel::High,
            title: "VNC remote access exposed".into(),
            description: "VNC often lacks encryption and is vulnerable to brute-force".into(),
            port: Some(5900),
            recommendation: "Use SSH tunnel or VPN, set strong passwords".into(),
        }),
        6379 => Some(SecurityFinding {
            severity: RiskLevel::Critical,
            title: "Redis database exposed".into(),
            description: "Redis with no auth allows arbitrary command execution".into(),
            port: Some(6379),
            recommendation: "Require authentication, bind to localhost only".into(),
        }),
        8080 | 8443 => Some(SecurityFinding {
            severity: RiskLevel::Low,
            title: "Alternative HTTP port open".into(),
            description: "Non-standard HTTP port may indicate admin panels or proxy services"
                .into(),
            port: Some(port.number),
            recommendation: "Verify the service is intentional and properly secured".into(),
        }),
        11211 => Some(SecurityFinding {
            severity: RiskLevel::High,
            title: "Memcached exposed".into(),
            description: "Memcached without auth can be used for DDoS amplification attacks".into(),
            port: Some(11211),
            recommendation: "Bind to localhost, disable UDP, require authentication".into(),
        }),
        27017 => Some(SecurityFinding {
            severity: RiskLevel::Critical,
            title: "MongoDB exposed".into(),
            description:
                "MongoDB without auth allows full database access — frequent ransomware target"
                    .into(),
            port: Some(27017),
            recommendation: "Enable authentication, bind to localhost, enable TLS".into(),
        }),
        _ => None,
    }
}

/// Analyze all devices and return all findings
pub fn analyze_all(devices: &[Device]) -> Vec<(IpAddr, Vec<SecurityFinding>)> {
    devices
        .iter()
        .map(|d| (d.ip, analyze_device(d)))
        .filter(|(_, findings)| !findings.is_empty())
        .collect()
}

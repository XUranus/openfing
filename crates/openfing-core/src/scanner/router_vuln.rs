use crate::model::*;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

/// Router vulnerability finding
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouterVulnFinding {
    pub severity: RiskLevel,
    pub title: String,
    pub description: String,
    pub recommendation: String,
}

/// Analyze a router/gateway device for common vulnerabilities.
/// Should be called on devices where is_gateway == true.
pub fn analyze_router(device: &Device) -> Vec<RouterVulnFinding> {
    let mut findings = Vec::new();

    // Check for open management ports
    check_management_ports(device, &mut findings);

    // Check for UPnP/SSDP exposure
    check_upnp_exposure(device, &mut findings);

    // Check for DNS-related issues
    check_dns_issues(device, &mut findings);

    // Check for remote management exposure
    check_remote_management(device, &mut findings);

    findings
}

/// Check for open management ports that shouldn't be exposed
fn check_management_ports(device: &Device, findings: &mut Vec<RouterVulnFinding>) {
    for port in &device.open_ports {
        match port.number {
            23 => {
                findings.push(RouterVulnFinding {
                    severity: RiskLevel::High,
                    title: "Telnet enabled on router".into(),
                    description: "Telnet transmits all data including passwords in cleartext. \
                                  Attackers on the network can intercept credentials.".into(),
                    recommendation: "Disable Telnet and use SSH (port 22) for management.".into(),
                });
            }
            21 => {
                findings.push(RouterVulnFinding {
                    severity: RiskLevel::Medium,
                    title: "FTP enabled on router".into(),
                    description: "FTP transmits credentials in cleartext.".into(),
                    recommendation: "Disable FTP if not needed. Use SFTP/SCP instead.".into(),
                });
            }
            8080 | 8443 | 8888 => {
                findings.push(RouterVulnFinding {
                    severity: RiskLevel::Medium,
                    title: "Alternative HTTP port open on router".into(),
                    description: format!("Port {} is open, which may indicate a secondary \
                                         web management interface or proxy service.", port.number),
                    recommendation: "Verify this service is intentional and secured.".into(),
                });
            }
            3389 => {
                findings.push(RouterVulnFinding {
                    severity: RiskLevel::High,
                    title: "RDP exposed on router".into(),
                    description: "Remote Desktop Protocol is exposed. This is unusual for routers \
                                  and may indicate a compromised device.".into(),
                    recommendation: "Investigate why RDP is running on the router.".into(),
                });
            }
            22 => {
                // SSH is OK but flag if banner suggests weak config
                if let Some(banner) = &port.banner {
                    if banner.contains("dropbear") && banner.contains("2011") {
                        findings.push(RouterVulnFinding {
                            severity: RiskLevel::Medium,
                            title: "Outdated SSH server on router".into(),
                            description: format!("SSH server banner indicates an old version: {}", banner),
                            recommendation: "Update router firmware to get latest SSH server.".into(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
}

/// Check for UPnP/SSDP exposure (port 1900)
fn check_upnp_exposure(device: &Device, findings: &mut Vec<RouterVulnFinding>) {
    for port in &device.open_ports {
        if port.number == 1900 || port.service.as_deref() == Some("ssdp") {
            findings.push(RouterVulnFinding {
                severity: RiskLevel::High,
                title: "UPnP/SSDP exposed on router".into(),
                description: "UPnP allows devices to automatically configure port forwarding. \
                              Malware can exploit this to open ports to the internet without \
                              your knowledge.".into(),
                recommendation: "Disable UPnP on the router unless specifically needed.".into(),
            });
            break;
        }
    }
}

/// Check for DNS-related issues
fn check_dns_issues(device: &Device, findings: &mut Vec<RouterVulnFinding>) {
    // Check if DNS port is open (expected for routers)
    let has_dns = device.open_ports.iter().any(|p| p.number == 53);

    // If DNS is open but router doesn't have a hostname, it might be using default config
    if has_dns && device.hostname.is_none() {
        findings.push(RouterVulnFinding {
            severity: RiskLevel::Low,
            title: "Router DNS without hostname".into(),
            description: "The router is running DNS but has no hostname set, which may \
                          indicate default configuration.".into(),
            recommendation: "Set a custom hostname on the router.".into(),
        });
    }
}

/// Check for remote management exposure
fn check_remote_management(device: &Device, findings: &mut Vec<RouterVulnFinding>) {
    // Check for web management interface (port 80/443)
    let has_http = device.open_ports.iter().any(|p| p.number == 80);
    let has_https = device.open_ports.iter().any(|p| p.number == 443);

    if has_http && !has_https {
        findings.push(RouterVulnFinding {
            severity: RiskLevel::Medium,
            title: "Router web interface uses HTTP (not HTTPS)".into(),
            description: "The router's web management interface is accessible over unencrypted HTTP. \
                          Credentials can be intercepted on the local network.".into(),
            recommendation: "Enable HTTPS for the router's web interface if supported.".into(),
        });
    }

    // Check for SNMP exposure
    for port in &device.open_ports {
        if port.number == 161 || port.service.as_deref() == Some("snmp") {
            findings.push(RouterVulnFinding {
                severity: RiskLevel::High,
                title: "SNMP exposed on router".into(),
                description: "SNMP can reveal detailed network configuration and device information. \
                              SNMPv1/v2c uses community strings (essentially passwords) sent in cleartext.".into(),
                recommendation: "Disable SNMP if not needed. If needed, use SNMPv3 with authentication.".into(),
            });
            break;
        }
    }
}

/// Analyze all gateway devices in a device list
pub fn analyze_all_routers(devices: &[Device]) -> Vec<(IpAddr, Vec<RouterVulnFinding>)> {
    devices
        .iter()
        .filter(|d| d.is_gateway)
        .map(|d| (d.ip, analyze_router(d)))
        .filter(|(_, findings)| !findings.is_empty())
        .collect()
}

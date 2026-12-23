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

/// Router security letter grade
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RouterGrade {
    A,
    B,
    C,
    D,
    F,
}

impl std::fmt::Display for RouterGrade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::A => write!(f, "A"),
            Self::B => write!(f, "B"),
            Self::C => write!(f, "C"),
            Self::D => write!(f, "D"),
            Self::F => write!(f, "F"),
        }
    }
}

/// Router security score breakdown
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouterSecurityScore {
    /// Overall score 0-100
    pub score: u32,
    /// Letter grade (A/B/C/D/F)
    pub grade: RouterGrade,
    /// Individual check results
    pub checks: Vec<RouterCheck>,
    /// Summary of issues found
    pub issue_count: u32,
    /// Number of critical issues
    pub critical_count: u32,
}

/// Individual router security check result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouterCheck {
    pub name: String,
    pub passed: bool,
    pub severity: RiskLevel,
    pub description: String,
}

/// Definition of a single port-based security check
struct PortCheckDef {
    name: &'static str,
    port: u16,
    penalty: u32,
    severity: RiskLevel,
    fail_desc: &'static str,
    pass_desc: &'static str,
    /// If true, this check also matches by service name (for UPnP/SNMP)
    check_service: bool,
    service_match: Option<&'static str>,
    /// If true, marks as critical issue
    is_critical: bool,
}

/// Port-based security checks for router scoring
const PORT_CHECKS: &[PortCheckDef] = &[
    PortCheckDef {
        name: "Telnet disabled",
        port: 23,
        penalty: 20,
        severity: RiskLevel::Critical,
        fail_desc: "Telnet is enabled — credentials transmitted in cleartext",
        pass_desc: "Telnet is disabled",
        check_service: false,
        service_match: None,
        is_critical: true,
    },
    PortCheckDef {
        name: "FTP disabled",
        port: 21,
        penalty: 10,
        severity: RiskLevel::Medium,
        fail_desc: "FTP is enabled — credentials transmitted in cleartext",
        pass_desc: "FTP is disabled",
        check_service: false,
        service_match: None,
        is_critical: false,
    },
    PortCheckDef {
        name: "UPnP disabled",
        port: 1900,
        penalty: 15,
        severity: RiskLevel::High,
        fail_desc: "UPnP is exposed — allows automatic port forwarding by any device",
        pass_desc: "UPnP is not exposed",
        check_service: true,
        service_match: Some("ssdp"),
        is_critical: true,
    },
    PortCheckDef {
        name: "SNMP secured",
        port: 161,
        penalty: 15,
        severity: RiskLevel::High,
        fail_desc: "SNMP is exposed — can reveal network config, v1/v2c uses cleartext strings",
        pass_desc: "SNMP is not exposed",
        check_service: true,
        service_match: Some("snmp"),
        is_critical: true,
    },
    PortCheckDef {
        name: "No RDP exposed",
        port: 3389,
        penalty: 20,
        severity: RiskLevel::Critical,
        fail_desc: "RDP is exposed on router — unusual and may indicate compromise",
        pass_desc: "RDP is not exposed",
        check_service: false,
        service_match: None,
        is_critical: true,
    },
];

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

    // Check for firmware vulnerabilities
    check_firmware_vulns(device, &mut findings);

    // Check for WAN-side exposure
    check_wan_exposure(device, &mut findings);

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
                                  Attackers on the network can intercept credentials."
                        .into(),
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
                    description: format!(
                        "Port {} is open, which may indicate a secondary \
                                         web management interface or proxy service.",
                        port.number
                    ),
                    recommendation: "Verify this service is intentional and secured.".into(),
                });
            }
            3389 => {
                findings.push(RouterVulnFinding {
                    severity: RiskLevel::High,
                    title: "RDP exposed on router".into(),
                    description: "Remote Desktop Protocol is exposed. This is unusual for routers \
                                  and may indicate a compromised device."
                        .into(),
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
                            description: format!(
                                "SSH server banner indicates an old version: {banner}"
                            ),
                            recommendation: "Update router firmware to get latest SSH server."
                                .into(),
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
                              your knowledge."
                    .into(),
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
                          indicate default configuration."
                .into(),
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
            description:
                "The router's web management interface is accessible over unencrypted HTTP. \
                          Credentials can be intercepted on the local network."
                    .into(),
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

/// Check for firmware-related vulnerabilities
fn check_firmware_vulns(device: &Device, findings: &mut Vec<RouterVulnFinding>) {
    // Check HTTP server header for known vulnerable firmware versions
    if let Some(server) = &device.http_server {
        let server_lower = server.to_lowercase();

        // Check for known vulnerable router firmware indicators
        let vulnerable_indicators = [
            (
                "goahead",
                "GoAhead webserver — often found on routers with default credentials",
            ),
            (
                "mini_httpd",
                "mini_httpd — older versions have known vulnerabilities",
            ),
            (
                "thttpd",
                "thttpd — older versions have known buffer overflow vulnerabilities",
            ),
            (
                "lighttpd/1.4.35",
                "Lighttpd 1.4.35 — outdated version with known vulnerabilities",
            ),
            (
                "apache/2.2",
                "Apache 2.2 — end-of-life, multiple known vulnerabilities",
            ),
            (
                "boa/",
                "Boa webserver — discontinued, multiple known vulnerabilities",
            ),
        ];

        for (indicator, description) in &vulnerable_indicators {
            if server_lower.contains(indicator) {
                findings.push(RouterVulnFinding {
                    severity: RiskLevel::Medium,
                    title: format!("Potentially vulnerable web server: {server}"),
                    description: description.to_string(),
                    recommendation: "Update router firmware to the latest version.".into(),
                });
                break;
            }
        }
    }

    // Check HTTP title for default/known-vulnerable router pages
    if let Some(title) = &device.http_title {
        let title_lower = title.to_lowercase();
        let default_pages = [
            "router login",
            "router configuration",
            "default gateway",
            "tl-wr",
            "tl-wa",
            "dir-",
            "wrt",
            "linksys",
            "netgear",
        ];
        for pattern in &default_pages {
            if title_lower.contains(pattern) {
                findings.push(RouterVulnFinding {
                    severity: RiskLevel::Low,
                    title: "Router login page is accessible".into(),
                    description: format!("Router web interface title: '{title}'. This page should not be accessible from outside the network."),
                    recommendation: "Disable remote management and use HTTPS if available.".into(),
                });
                break;
            }
        }
    }

    // Check for WPS (port 3702) — known brute-force vulnerability
    let has_wps = device.open_ports.iter().any(|p| p.number == 3702);
    if has_wps {
        findings.push(RouterVulnFinding {
            severity: RiskLevel::Medium,
            title: "WPS (Wi-Fi Protected Setup) detected".into(),
            description: "WPS PIN mode is vulnerable to brute-force attacks. \
                          An attacker can crack the PIN in hours."
                .into(),
            recommendation: "Disable WPS on the router.".into(),
        });
    }
}

/// Check for WAN-side exposure (ports that should never face the internet)
fn check_wan_exposure(device: &Device, findings: &mut Vec<RouterVulnFinding>) {
    // Check if common IoT/management ports are exposed
    let dangerous_wan_ports: &[(u16, &str)] = &[
        (23, "Telnet"),
        (21, "FTP"),
        (8080, "HTTP Proxy"),
        (8443, "HTTPS Alt"),
        (161, "SNMP"),
        (3389, "RDP"),
        (5900, "VNC"),
    ];

    let exposed: Vec<String> = dangerous_wan_ports
        .iter()
        .filter(|(port, _)| device.open_ports.iter().any(|p| p.number == *port))
        .map(|(_, name)| name.to_string())
        .collect();

    if exposed.len() >= 3 {
        findings.push(RouterVulnFinding {
            severity: RiskLevel::Critical,
            title: format!("Multiple management ports exposed: {}", exposed.join(", ")),
            description: "Multiple management services are accessible. \
                          If remote management is enabled, this dramatically increases attack surface.".into(),
            recommendation: "Disable remote management on the router. Use VPN for remote access.".into(),
        });
    }

    // Check for UPnP + HTTP combo (common misconfiguration)
    let has_upnp = device.open_ports.iter().any(|p| p.number == 1900);
    let has_http = device.open_ports.iter().any(|p| p.number == 80);
    if has_upnp && has_http {
        findings.push(RouterVulnFinding {
            severity: RiskLevel::Medium,
            title: "UPnP + HTTP management combo detected".into(),
            description: "Both UPnP and HTTP management are active. \
                          UPnP can be used to forward ports to the management interface."
                .into(),
            recommendation: "Disable UPnP and use manual port forwarding if needed.".into(),
        });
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

/// Compute a security score for a router/gateway device.
/// Returns a score 0-100 with letter grade and individual check results.
/// Uses a data-driven approach with `PORT_CHECKS` plus ad-hoc checks.
pub fn compute_router_security_score(device: &Device) -> RouterSecurityScore {
    let mut score: u32 = 100;
    let mut checks = Vec::new();
    let mut critical_count = 0u32;

    // Run all data-driven port checks
    for def in PORT_CHECKS {
        let found = device.open_ports.iter().any(|p| {
            p.number == def.port
                || (def.check_service
                    && def
                        .service_match
                        .map(|svc| p.service.as_deref() == Some(svc))
                        .unwrap_or(false))
        });
        checks.push(RouterCheck {
            name: def.name.into(),
            passed: !found,
            severity: if found {
                def.severity.clone()
            } else {
                RiskLevel::Low
            },
            description: if found {
                def.fail_desc.into()
            } else {
                def.pass_desc.into()
            },
        });
        if found {
            score = score.saturating_sub(def.penalty);
            if def.is_critical {
                critical_count += 1;
            }
        }
    }

    // Ad-hoc check: HTTPS management (port 443 without 80)
    let has_http = device.open_ports.iter().any(|p| p.number == 80);
    let has_https = device.open_ports.iter().any(|p| p.number == 443);
    let https_missing = has_http && !has_https;
    checks.push(RouterCheck {
        name: "HTTPS management".into(),
        passed: !https_missing,
        severity: if https_missing {
            RiskLevel::Medium
        } else {
            RiskLevel::Low
        },
        description: if https_missing {
            "Web management uses HTTP (unencrypted) — credentials can be intercepted".into()
        } else {
            "Web management uses HTTPS or is not exposed".into()
        },
    });
    if https_missing {
        score = score.saturating_sub(10);
    }

    // Ad-hoc check: SSH banner (port 22)
    let ssh_outdated = device
        .open_ports
        .iter()
        .find(|p| p.number == 22)
        .and_then(|p| p.banner.as_deref())
        .map(|b| b.contains("dropbear") && b.contains("2011"))
        .unwrap_or(false);
    checks.push(RouterCheck {
        name: "SSH up to date".into(),
        passed: !ssh_outdated,
        severity: if ssh_outdated {
            RiskLevel::Medium
        } else {
            RiskLevel::Low
        },
        description: if ssh_outdated {
            "SSH server version is outdated".into()
        } else {
            "SSH server version is current".into()
        },
    });
    if ssh_outdated {
        score = score.saturating_sub(10);
    }

    // Ad-hoc check: DNS without hostname
    let has_dns = device.open_ports.iter().any(|p| p.number == 53);
    let dns_default = has_dns && device.hostname.is_none();
    checks.push(RouterCheck {
        name: "Router configured".into(),
        passed: !dns_default,
        severity: RiskLevel::Low,
        description: if dns_default {
            "Router DNS is running with default hostname".into()
        } else {
            "Router is properly configured".into()
        },
    });
    if dns_default {
        score = score.saturating_sub(5);
    }

    let final_score = score.min(100);
    let grade = match final_score {
        90..=100 => RouterGrade::A,
        80..=89 => RouterGrade::B,
        70..=79 => RouterGrade::C,
        60..=69 => RouterGrade::D,
        _ => RouterGrade::F,
    };
    let issue_count = checks.iter().filter(|c| !c.passed).count() as u32;

    RouterSecurityScore {
        score: final_score,
        grade,
        checks,
        issue_count,
        critical_count,
    }
}

/// Compute security scores for all gateway devices in a device list.
pub fn score_all_routers(devices: &[Device]) -> Vec<(IpAddr, RouterSecurityScore)> {
    devices
        .iter()
        .filter(|d| d.is_gateway)
        .map(|d| (d.ip, compute_router_security_score(d)))
        .collect()
}

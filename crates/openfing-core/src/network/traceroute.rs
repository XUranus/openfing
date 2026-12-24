use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::time::Instant;
use tracing::debug;

/// A single hop in a traceroute
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracerouteHop {
    pub hop: u8,
    pub ip: Option<IpAddr>,
    pub rtt_ms: Option<f64>,
    pub hostname: Option<String>,
}

/// Full traceroute result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TracerouteResult {
    pub target: IpAddr,
    pub hops: Vec<TracerouteHop>,
    pub total_ms: f64,
}

/// Run a traceroute to the target host.
/// On Unix, uses raw ICMP sockets with incrementing TTL.
/// On Windows, parses output of the `tracert` command.
pub async fn run_traceroute(
    target: IpAddr,
    max_hops: Option<u8>,
    probes: Option<u32>,
) -> Result<TracerouteResult> {
    #[cfg(unix)]
    {
        run_traceroute_unix(target, max_hops, probes).await
    }

    #[cfg(windows)]
    {
        run_traceroute_windows(target, max_hops).await
    }
}

/// Unix traceroute using raw ICMP sockets
#[cfg(unix)]
async fn run_traceroute_unix(
    target: IpAddr,
    max_hops: Option<u8>,
    probes: Option<u32>,
) -> Result<TracerouteResult> {
    let max_hops = max_hops.unwrap_or(30);
    let probes = probes.unwrap_or(2);
    let timeout_ms = 1000u64;

    let start = Instant::now();
    let mut hops = Vec::new();

    for ttl in 1..=max_hops {
        let hop = probe_hop(target, ttl, probes, timeout_ms).await;
        let reached = hop.ip == Some(target);

        hops.push(hop);

        if reached {
            break;
        }
    }

    Ok(TracerouteResult {
        target,
        hops,
        total_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Windows traceroute using the `tracert` command
#[cfg(windows)]
async fn run_traceroute_windows(target: IpAddr, max_hops: Option<u8>) -> Result<TracerouteResult> {
    let max_hops = max_hops.unwrap_or(30);
    let start = Instant::now();

    let output = tokio::process::Command::new("tracert")
        .args([
            "-d",
            "-w",
            "1500",
            "-h",
            &max_hops.to_string(),
            &target.to_string(),
        ])
        .output()
        .await
        .map_err(|e| anyhow::anyhow!("Failed to run tracert: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut hops = Vec::new();

    for line in stdout.lines() {
        let trimmed = line.trim();
        // Lines with hop data start with a number
        let first_char = trimmed.chars().next();
        if first_char.map_or(true, |c| !c.is_ascii_digit()) {
            continue;
        }

        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() < 2 {
            continue;
        }

        // Last token is the IP address (or hostname if -d wasn't used)
        let last = parts.last().unwrap();
        let ip: Option<IpAddr> = last.parse().ok();

        // Middle tokens are the 3 RTT values: "12ms", "<1ms", or "*"
        let time_parts = &parts[1..parts.len() - 1];
        let mut rtts = Vec::new();
        for t in time_parts {
            let clean = t.replace('<', "").replace("ms", "");
            if clean != "*" {
                if let Ok(ms) = clean.parse::<f64>() {
                    rtts.push(ms);
                }
            }
        }

        let rtt_ms = if rtts.is_empty() {
            None
        } else {
            Some(rtts.iter().sum::<f64>() / rtts.len() as f64)
        };

        hops.push(TracerouteHop {
            hop: hops.len() as u8 + 1,
            ip,
            rtt_ms,
            hostname: None,
        });

        if ip == Some(target) {
            break;
        }
    }

    Ok(TracerouteResult {
        target,
        hops,
        total_ms: start.elapsed().as_secs_f64() * 1000.0,
    })
}

/// Probe a single hop by sending ICMP packets with the given TTL
async fn probe_hop(target: IpAddr, ttl: u8, probes: u32, timeout_ms: u64) -> TracerouteHop {
    let mut rtts = Vec::new();
    let mut responder: Option<IpAddr> = None;

    for seq in 0..probes {
        match probe_once(target, ttl, seq as u16, timeout_ms).await {
            Ok((ip, rtt)) => {
                responder = Some(ip);
                rtts.push(rtt);
            }
            Err(_) => {
                // Timeout — no response for this probe
            }
        }
    }

    let rtt_ms = if rtts.is_empty() {
        None
    } else {
        Some(rtts.iter().sum::<f64>() / rtts.len() as f64)
    };

    // Try reverse DNS on the responder with a short timeout
    let hostname = if let Some(ip) = responder {
        tokio::time::timeout(
            std::time::Duration::from_millis(500),
            super::super::scanner::dns::reverse_lookup(ip),
        )
        .await
        .ok()
        .and_then(|r| r.ok())
    } else {
        None
    };

    TracerouteHop {
        hop: ttl,
        ip: responder,
        rtt_ms,
        hostname,
    }
}

/// Send a single ICMP Echo Request with a specific TTL and measure the response.
/// Uses SOCK_RAW to receive ICMP Time Exceeded (type 11) from intermediate routers.
/// Returns (responder_ip, rtt_ms).
async fn probe_once(target: IpAddr, ttl: u8, seq: u16, timeout_ms: u64) -> Result<(IpAddr, f64)> {
    let id = 0x1234u16.wrapping_add(ttl as u16);
    let start = Instant::now();

    // Build ICMP Echo Request
    let packet = build_icmp_echo(id, seq);

    #[cfg(unix)]
    {
        struct SockGuard(libc::c_int);
        impl Drop for SockGuard {
            fn drop(&mut self) {
                unsafe {
                    libc::close(self.0);
                }
            }
        }

        // Use SOCK_RAW + IPPROTO_ICMP to receive all ICMP types (including Time Exceeded)
        let sock = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
        if sock < 0 {
            let err = std::io::Error::last_os_error();
            anyhow::bail!("Failed to create raw ICMP socket (need CAP_NET_RAW): {err}");
        }
        let _sock_guard = SockGuard(sock);

        // Set TTL on outgoing packets
        let ttl_val = ttl as libc::c_int;
        let ret = unsafe {
            libc::setsockopt(
                sock,
                libc::IPPROTO_IP,
                libc::IP_TTL,
                &ttl_val as *const _ as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        if ret < 0 {
            anyhow::bail!("Failed to set TTL");
        }

        // Short per-read timeout so we can keep reading until the overall deadline
        // and skip unrelated ICMP traffic (e.g. background ping sweeps).
        let tv = libc::timeval {
            tv_sec: 0,
            tv_usec: 100_000,
        };
        unsafe {
            libc::setsockopt(
                sock,
                libc::SOL_SOCKET,
                libc::SO_RCVTIMEO,
                &tv as *const _ as *const libc::c_void,
                std::mem::size_of::<libc::timeval>() as libc::socklen_t,
            );
        }

        // Build destination address
        let addr = libc::sockaddr_in {
            sin_family: libc::AF_INET as libc::sa_family_t,
            sin_port: 0,
            sin_addr: libc::in_addr {
                s_addr: match target {
                    IpAddr::V4(ip) => u32::from(ip),
                    _ => anyhow::bail!("IPv6 not supported for traceroute"),
                },
            },
            sin_zero: [0; 8],
        };

        // Send the ICMP packet
        let sent = unsafe {
            libc::sendto(
                sock,
                packet.as_ptr() as *const libc::c_void,
                packet.len(),
                0,
                &addr as *const _ as *const libc::sockaddr,
                std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t,
            )
        };

        if sent < 0 {
            let err = std::io::Error::last_os_error();
            anyhow::bail!("Failed to send ICMP packet: {err}");
        }

        let deadline = start + std::time::Duration::from_millis(timeout_ms);

        // Receive responses until the deadline, ignoring unrelated ICMP packets.
        loop {
            if Instant::now() >= deadline {
                anyhow::bail!("Timeout waiting for ICMP reply");
            }

            let mut recv_buf = [0u8; 1500];
            let mut from_addr: libc::sockaddr_in = unsafe { std::mem::zeroed() };
            let mut from_len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;

            let received = unsafe {
                libc::recvfrom(
                    sock,
                    recv_buf.as_mut_ptr() as *mut libc::c_void,
                    recv_buf.len(),
                    0,
                    &mut from_addr as *mut _ as *mut libc::sockaddr,
                    &mut from_len,
                )
            };

            if received < 0 {
                let err = std::io::Error::last_os_error();
                match err.kind() {
                    std::io::ErrorKind::WouldBlock
                    | std::io::ErrorKind::TimedOut
                    | std::io::ErrorKind::Interrupted => continue,
                    _ => anyhow::bail!("ICMP receive error: {err}"),
                }
            }

            let responder = IpAddr::V4(std::net::Ipv4Addr::from(u32::from_be(
                from_addr.sin_addr.s_addr,
            )));

            // Raw ICMP sockets on Linux/macOS normally deliver the IPv4 header
            // before the ICMP message. Skip it when present before validating.
            let raw = &recv_buf[..received as usize];
            let icmp_data = strip_ipv4_header(raw);

            if !validate_icmp_response(icmp_data, id, seq, target, responder) {
                // Not a reply to this probe — keep reading until deadline.
                continue;
            }

            let rtt = start.elapsed().as_secs_f64() * 1000.0;
            debug!("Traceroute TTL={} -> {} ({:.1}ms)", ttl, responder, rtt);
            return Ok((responder, rtt));
        }
    }

    #[cfg(not(unix))]
    {
        anyhow::bail!("Raw ICMP traceroute not supported on this platform; use run_traceroute() which dispatches to tracert on Windows")
    }
}

/// Strip an outer IPv4 header when present on a raw ICMP socket read.
fn strip_ipv4_header(data: &[u8]) -> &[u8] {
    if data.is_empty() {
        return data;
    }
    let version = data[0] >> 4;
    if version == 4 && data.len() >= 20 {
        let ihl = ((data[0] & 0x0f) as usize) * 4;
        if ihl >= 20 && ihl <= data.len() {
            return &data[ihl..];
        }
    }
    data
}

/// Validate that the received ICMP packet is a response to our probe.
/// Checks:
///   - For Echo Reply (type 0): ID and seq match
///   - For Time Exceeded (type 11): inner IP+ICMP header contains our original ID and seq
fn validate_icmp_response(
    data: &[u8],
    expected_id: u16,
    expected_seq: u16,
    _target: IpAddr,
    _responder: IpAddr,
) -> bool {
    if data.len() < 8 {
        return false;
    }

    let icmp_type = data[0];
    let _icmp_code = data[1];

    match icmp_type {
        // Echo Reply — this is from the target
        0 => {
            if data.len() < 8 {
                return false;
            }
            let reply_id = u16::from_be_bytes([data[4], data[5]]);
            let reply_seq = u16::from_be_bytes([data[6], data[7]]);
            reply_id == expected_id && reply_seq == expected_seq
        }
        // Time Exceeded / Destination Unreachable — inner IP + ICMP Echo header
        11 | 3 => {
            // Minimum: 8 (ICMP header) + 20 (inner IP) + 8 (inner ICMP)
            if data.len() < 36 {
                return false;
            }
            let inner_ip = &data[8..];
            let inner_ihl = ((inner_ip[0] & 0x0f) as usize) * 4;
            if inner_ihl < 20 || 8 + inner_ihl + 8 > data.len() {
                return false;
            }

            // Verify the inner IP protocol is ICMP (1)
            if inner_ip[9] != 1 {
                return false;
            }

            let inner_icmp = &data[8 + inner_ihl..];
            let inner_type = inner_icmp[0];
            let inner_id = u16::from_be_bytes([inner_icmp[4], inner_icmp[5]]);
            let inner_seq = u16::from_be_bytes([inner_icmp[6], inner_icmp[7]]);

            // Verify inner ICMP is Echo Request (type 8) with our ID and seq
            inner_type == 8 && inner_id == expected_id && inner_seq == expected_seq
        }
        _ => false,
    }
}

/// Build an ICMP Echo Request packet
fn build_icmp_echo(id: u16, seq: u16) -> Vec<u8> {
    let mut pkt = vec![8u8, 0, 0, 0]; // Type=8 (Echo), Code=0, Checksum=0
    pkt.extend_from_slice(&id.to_be_bytes());
    pkt.extend_from_slice(&seq.to_be_bytes());

    // Payload (timestamp for RTT measurement)
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    pkt.extend_from_slice(&now.to_be_bytes());

    // Calculate checksum
    let checksum = icmp_checksum(&pkt);
    pkt[2] = (checksum >> 8) as u8;
    pkt[3] = (checksum & 0xff) as u8;

    pkt
}

/// Calculate ICMP checksum
fn icmp_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum += ((data[i] as u32) << 8) | (data[i + 1] as u32);
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_icmp_checksum() {
        let pkt = build_icmp_echo(0x1234, 1);
        let stored = u16::from_be_bytes([pkt[2], pkt[3]]);
        let mut zeroed = pkt.clone();
        zeroed[2] = 0;
        zeroed[3] = 0;
        assert_eq!(icmp_checksum(&zeroed), stored);
    }
}

use std::net::{IpAddr, SocketAddr};

const NETBIOS_TIMEOUT_MS: u64 = 2000;

/// NetBIOS Name Service response info
#[derive(Debug, Clone)]
pub struct NetbiosInfo {
    pub name: String,
    pub is_server: bool,
    pub is_domain_controller: bool,
}

/// Send a NetBIOS Name Query to UDP 137 and parse the response.
/// Returns the device name, role info, and raw names list.
pub async fn query_netbios_name(ip: IpAddr) -> Option<NetbiosInfo> {
    let addr = SocketAddr::new(ip, 137);
    let timeout = std::time::Duration::from_millis(NETBIOS_TIMEOUT_MS);

    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0").await.ok()?;
    socket.connect(addr).await.ok()?;

    // Build NetBIOS Name Query for wildcard name "*"
    let query = build_name_query();
    socket.send(&query).await.ok()?;

    let mut buf = [0u8; 512];
    let n = match tokio::time::timeout(timeout, socket.recv(&mut buf)).await {
        Ok(Ok(n)) if n > 12 => n,
        _ => return None,
    };

    parse_name_response(&buf[..n])
}

/// Build a NetBIOS Name Query packet for the wildcard name "*"
fn build_name_query() -> Vec<u8> {
    let mut pkt = Vec::with_capacity(50);

    // Transaction ID
    pkt.extend_from_slice(&[0xAA, 0x55]);
    // Flags: standard query, recursion desired
    pkt.extend_from_slice(&[0x01, 0x10]);
    // Questions: 1, Answers: 0, Authority: 0, Additional: 0
    pkt.extend_from_slice(&[0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00]);

    // QNAME: encode "*  " (wildcard, padded to 15 chars + suffix byte 0x00)
    // NetBIOS name encoding: each char split into two nibbles, plus 0x20 padding
    // Encoded: first nibble = (byte >> 4) + 0x41, second nibble = (byte & 0x0F) + 0x41
    // The wildcard '*' (0x2A) encodes to: (0x02 + 0x41, 0x0A + 0x41) = (0x43, 0x4B)
    pkt.push(32); // length of encoded name (2 * 15 + 2)
    // Encode '*' (0x2A) -> (0x2A >> 4) + 0x41 = 0x43, (0x2A & 0x0F) + 0x41 = 0x4B
    pkt.extend_from_slice(&[0x43, 0x4B]);
    // Encode 14 spaces (0x20) -> (0x20 >> 4) + 0x41 = 0x43, (0x20 & 0x0F) + 0x41 = 0x61
    for _ in 0..14 {
        pkt.extend_from_slice(&[0x43, 0x61]);
    }
    // Suffix: 0x00 encoded -> (0x00 >> 4) + 0x41 = 0x41, (0x00 & 0x0F) + 0x41 = 0x41
    pkt.extend_from_slice(&[0x41, 0x41]);
    // Null terminator for QNAME
    pkt.push(0x00);

    // QTYPE: NBSTAT (33)
    pkt.extend_from_slice(&[0x00, 0x21]);
    // QCLASS: IN (1)
    pkt.extend_from_slice(&[0x00, 0x01]);

    pkt
}

/// Parse a NetBIOS Name Query response
fn parse_name_response(data: &[u8]) -> Option<NetbiosInfo> {
    // Minimum response: 12-byte header + some answer data
    if data.len() < 12 {
        return None;
    }

    // Check response flag (bit 15 of flags should be 1 for response)
    if data[2] & 0x80 == 0 {
        return None; // Not a response
    }

    // Find the answer section — skip past the question section
    let qdcount = u16::from_be_bytes([data[4], data[5]]);
    let ancount = u16::from_be_bytes([data[6], data[7]]);

    if ancount == 0 {
        return None;
    }

    // Skip question section
    let mut offset = 12;
    for _ in 0..qdcount {
        // Skip QNAME
        offset = skip_name(data, offset)?;
        // Skip QTYPE + QCLASS (4 bytes)
        offset += 4;
    }

    // Parse answer section — look for NBSTAT (type 33) answer
    for _ in 0..ancount {
        if offset >= data.len() {
            break;
        }

        // Skip name (may be pointer)
        offset = skip_name(data, offset)?;
        if offset + 10 > data.len() {
            break;
        }

        let rtype = u16::from_be_bytes([data[offset], data[offset + 1]]);
        // Skip CLASS, TTL, RDLENGTH
        let rdlength = u16::from_be_bytes([data[offset + 8], data[offset + 9]]) as usize;
        offset += 10;

        if offset + rdlength > data.len() {
            break;
        }

        if rtype == 0x0021 {
            // NBSTAT response
            let rdata = &data[offset..offset + rdlength];
            return parse_nbstat(rdata);
        }

        offset += rdlength;
    }

    None
}

/// Parse NBSTAT response data to extract the first registered name
fn parse_nbstat(data: &[u8]) -> Option<NetbiosInfo> {
    if data.is_empty() {
        return None;
    }

    let num_names = data[0] as usize;
    let mut offset = 1;

    let mut node_name = String::new();
    let mut is_server = false;
    let mut is_domain_controller = false;

    for _ in 0..num_names {
        if offset + 18 > data.len() {
            break;
        }

        // Name is 15 bytes (padded with spaces) + 1 byte suffix
        let raw_name = &data[offset..offset + 15];
        let suffix = data[offset + 15];

        let name = std::str::from_utf8(raw_name)
            .unwrap_or("")
            .trim_end()
            .to_string();

        // Suffix byte indicates the service type:
        // 0x00 = Workstation (normal PC)
        // 0x20 = File Server
        // 0x1D = Master Browser
        // 0x1B = Domain Master Browser (Domain Controller)
        // 0x03 = Messenger
        match suffix {
            0x00 => {
                // Workstation name — this is the primary name we want
                if node_name.is_empty() {
                    node_name = name;
                }
            }
            0x20 => {
                // File Server
                is_server = true;
                if node_name.is_empty() {
                    node_name = name;
                }
            }
            0x1B => {
                // Domain Master Browser (Domain Controller)
                is_domain_controller = true;
                is_server = true;
            }
            _ => {}
        }

        // Skip name entry (15 + 1 + 2 flags = 18 bytes)
        offset += 18;
    }

    if node_name.is_empty() {
        return None;
    }

    Some(NetbiosInfo {
        name: node_name,
        is_server,
        is_domain_controller,
    })
}

/// Skip a DNS-style name (labels or pointer) at the given offset
fn skip_name(data: &[u8], mut offset: usize) -> Option<usize> {
    loop {
        if offset >= data.len() {
            return None;
        }
        let len = data[offset];
        if len == 0 {
            return Some(offset + 1);
        }
        if len & 0xC0 == 0xC0 {
            // Pointer — 2 bytes
            return Some(offset + 2);
        }
        offset += 1 + len as usize;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_name_query() {
        let pkt = build_name_query();
        assert_eq!(pkt[0], 0xAA); // Transaction ID high
        assert_eq!(pkt[1], 0x55); // Transaction ID low
        assert_eq!(pkt[4], 0x00); // QDCOUNT high
        assert_eq!(pkt[5], 0x01); // QDCOUNT low
        // QNAME length should be 32
        assert_eq!(pkt[12], 32);
        // QTYPE should be 33 (NBSTAT)
        assert_eq!(pkt[pkt.len() - 4], 0x00);
        assert_eq!(pkt[pkt.len() - 3], 0x21);
    }

    #[test]
    fn test_parse_nbstat() {
        // Simulate a NBSTAT response with one name "MYPC" (workstation)
        let mut data = vec![1u8]; // num_names = 1
        let mut name = b"MYPC".to_vec();
        name.resize(15, 0x20); // pad with spaces
        data.extend_from_slice(&name);
        data.push(0x00); // suffix = workstation
        data.extend_from_slice(&[0x00, 0x04]); // flags

        let info = parse_nbstat(&data).unwrap();
        assert_eq!(info.name, "MYPC");
        assert!(!info.is_server);
        assert!(!info.is_domain_controller);
    }

    #[test]
    fn test_parse_nbstat_server() {
        // Simulate a NBSTAT response with a file server name
        let mut data = vec![1u8]; // num_names = 1
        let mut name = b"FILESRV".to_vec();
        name.resize(15, 0x20); // pad with spaces
        data.extend_from_slice(&name);
        data.push(0x20); // suffix = file server
        data.extend_from_slice(&[0x00, 0x04]); // flags

        let info = parse_nbstat(&data).unwrap();
        assert_eq!(info.name, "FILESRV");
        assert!(info.is_server);
    }
}

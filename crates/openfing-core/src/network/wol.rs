use anyhow::Result;
use std::net::UdpSocket;

/// Send a Wake-on-LAN magic packet to wake a device.
/// The MAC address should be in "XX:XX:XX:XX:XX:XX" format.
pub fn send_wol(mac: &str) -> Result<()> {
    let mac_bytes = parse_mac(mac)?;
    let magic_packet = build_magic_packet(&mac_bytes);

    let socket = UdpSocket::bind("0.0.0.0:0")?;
    socket.set_broadcast(true)?;

    // Send to broadcast on default WoL port 9
    socket.send_to(&magic_packet, "255.255.255.255:9")?;

    // Also send to subnet broadcast (common routers forward on port 7)
    let _ = socket.send_to(&magic_packet, "255.255.255.255:7");

    tracing::info!("WoL magic packet sent to {}", mac);
    Ok(())
}

/// Parse a MAC address string into 6 bytes
fn parse_mac(mac: &str) -> Result<[u8; 6]> {
    let cleaned = mac.replace('-', ":").to_uppercase();
    let parts: Vec<&str> = cleaned.split(':').collect();
    if parts.len() != 6 {
        anyhow::bail!("Invalid MAC address format: {mac}");
    }

    let mut bytes = [0u8; 6];
    for (i, part) in parts.iter().enumerate() {
        if part.len() != 2 {
            anyhow::bail!("Invalid MAC address byte: {part}");
        }
        bytes[i] = u8::from_str_radix(part, 16)
            .map_err(|_| anyhow::anyhow!("Invalid hex byte in MAC: {part}"))?;
    }
    Ok(bytes)
}

/// Build the WoL magic packet: 6x 0xFF + 16x MAC address
fn build_magic_packet(mac: &[u8; 6]) -> [u8; 102] {
    let mut packet = [0u8; 102];

    // First 6 bytes: 0xFF
    packet[..6].fill(0xFF);

    // Next 96 bytes: MAC repeated 16 times
    for i in 0..16 {
        for j in 0..6 {
            packet[6 + i * 6 + j] = mac[j];
        }
    }

    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_mac() {
        let bytes = parse_mac("AA:BB:CC:DD:EE:FF").unwrap();
        assert_eq!(bytes, [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
    }

    #[test]
    fn test_parse_mac_dash() {
        let bytes = parse_mac("aa-bb-cc-dd-ee-ff").unwrap();
        assert_eq!(bytes, [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]);
    }

    #[test]
    fn test_magic_packet() {
        let mac = [0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF];
        let packet = build_magic_packet(&mac);

        // First 6 bytes are 0xFF
        assert_eq!(&packet[..6], &[0xFF; 6]);

        // Next 96 bytes are MAC repeated 16 times
        for i in 0..16 {
            assert_eq!(&packet[6 + i * 6..6 + i * 6 + 6], &mac);
        }
    }
}

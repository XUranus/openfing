use std::net::{IpAddr, SocketAddr};

const SNMP_TIMEOUT_MS: u64 = 2000;

/// SNMP response info
#[derive(Debug, Clone)]
pub struct SnmpInfo {
    pub sys_descr: Option<String>,
    pub sys_object_id: Option<String>,
}

/// Send an SNMP GetRequest for sysDescr and sysObjectID to UDP 161.
/// Uses community string "public" (read-only, standard default).
pub async fn query_snmp(ip: IpAddr) -> Option<SnmpInfo> {
    let addr = SocketAddr::new(ip, 161);
    let timeout = std::time::Duration::from_millis(SNMP_TIMEOUT_MS);

    let socket = tokio::net::UdpSocket::bind("0.0.0.0:0").await.ok()?;
    socket.connect(addr).await.ok()?;

    // Build SNMP GetRequest for sysDescr (1.3.6.1.2.1.1.1.0) and sysObjectID (1.3.6.1.2.1.1.2.0)
    let query = build_snmp_get_request();
    socket.send(&query).await.ok()?;

    let mut buf = [0u8; 4096];
    let n = match tokio::time::timeout(timeout, socket.recv(&mut buf)).await {
        Ok(Ok(n)) if n > 10 => n,
        _ => return None,
    };

    parse_snmp_response(&buf[..n])
}

/// Build an SNMP GetRequest for sysDescr and sysObjectID
fn build_snmp_get_request() -> Vec<u8> {
    // OID 1.3.6.1.2.1.1.1.0 = sysDescr
    let oid_sys_descr: Vec<u8> = vec![0x2b, 0x06, 0x01, 0x02, 0x01, 0x01, 0x01, 0x00];
    // OID 1.3.6.1.2.1.1.2.0 = sysObjectID
    let oid_sys_object: Vec<u8> = vec![0x2b, 0x06, 0x01, 0x02, 0x01, 0x01, 0x02, 0x00];

    // Build VarBind list
    let varbind1 = build_varbind(&oid_sys_descr);
    let varbind2 = build_varbind(&oid_sys_object);
    let varbind_list = concat_tlv(0x30, &[varbind1, varbind2]);

    // Build GetRequest PDU
    let request_id = encode_int(0x00); // request-id
    let error_status = encode_int(0x00); // error-status
    let error_index = encode_int(0x00); // error-index
    let get_request = concat_tlv(0xA0, &[request_id, error_status, error_index, varbind_list]);

    // Build SNMP message
    let version = encode_int(0x00); // SNMPv1
    let community = encode_octet_string(b"public");
    concat_tlv(0x30, &[version, community, get_request])
}

/// Build a VarBind (OID + NULL value for GetRequest)
fn build_varbind(oid: &[u8]) -> Vec<u8> {
    let oid_tlv = encode_oid(oid);
    let null_value = vec![0x05, 0x00]; // ASN.1 NULL
    concat_tlv(0x30, &[oid_tlv, null_value])
}

/// Encode an OID value (already in encoded form, e.g., 0x2b = 1.3)
fn encode_oid(oid: &[u8]) -> Vec<u8> {
    let mut result = vec![0x06]; // OID tag
    result.push(oid.len() as u8);
    result.extend_from_slice(oid);
    result
}

/// Encode an ASN.1 INTEGER
fn encode_int(value: i32) -> Vec<u8> {
    let mut result = vec![0x02]; // INTEGER tag
    if value == 0 {
        result.push(1);
        result.push(0);
    } else if (0..=127).contains(&value) {
        result.push(1);
        result.push(value as u8);
    } else {
        result.push(4);
        result.extend_from_slice(&value.to_be_bytes());
    }
    result
}

/// Encode an ASN.1 OCTET STRING
fn encode_octet_string(data: &[u8]) -> Vec<u8> {
    let mut result = vec![0x04]; // OCTET STRING tag
    result.extend(encode_length(data.len()));
    result.extend_from_slice(data);
    result
}

/// Encode ASN.1 length
fn encode_length(len: usize) -> Vec<u8> {
    if len < 0x80 {
        vec![len as u8]
    } else if len < 0x100 {
        vec![0x81, len as u8]
    } else {
        vec![0x82, (len >> 8) as u8, len as u8]
    }
}

/// Concatenate multiple TLV values under a single tag
fn concat_tlv(tag: u8, values: &[Vec<u8>]) -> Vec<u8> {
    let total_len: usize = values.iter().map(|v| v.len()).sum();
    let mut result = vec![tag];
    result.extend(encode_length(total_len));
    for v in values {
        result.extend_from_slice(v);
    }
    result
}

/// Parse an SNMP response and extract sysDescr and sysObjectID.
///
/// `decode_tlv` returns `(content_length, total_consumed)` where
/// `total_consumed = 1 (tag) + length_encoding_bytes + content_length`.
/// Content starts at `offset + (total_consumed - content_length)`.
fn parse_snmp_response(data: &[u8]) -> Option<SnmpInfo> {
    // Verify outer SEQUENCE tag
    if data.is_empty() || data[0] != 0x30 {
        return None;
    }

    // Advance past outer SEQUENCE tag (data[0]=0x30) + length encoding
    let mut offset = 1;
    let (_, len_bytes) = decode_length(&data[offset..])?;
    offset += len_bytes;

    // Skip version (INTEGER)
    let (_, consumed) = decode_tlv(&data[offset..])?;
    offset += consumed;

    // Skip community (OCTET STRING)
    let (_, consumed) = decode_tlv(&data[offset..])?;
    offset += consumed;

    // GetResponse PDU (tag 0xA2)
    if offset >= data.len() || data[offset] != 0xA2 {
        return None;
    }
    offset += 1;
    let (pdu_len, len_bytes) = decode_length(&data[offset..])?;
    offset += len_bytes;
    let pdu_end = match offset.checked_add(pdu_len) {
        Some(end) if end <= data.len() => end,
        _ => return None,
    };

    // Skip request-id, error-status, error-index (3 INTEGERs)
    for _ in 0..3 {
        if offset >= pdu_end {
            return None;
        }
        let (_, consumed) = decode_tlv(&data[offset..])?;
        offset += consumed;
    }

    // VarBindList (SEQUENCE)
    if offset >= data.len() || data[offset] != 0x30 {
        return None;
    }
    let (vbl_content_len, vbl_header_len) = {
        let (cl, tc) = decode_tlv(&data[offset..])?;
        (cl, tc - cl) // header_len = tag(1) + length_encoding
    };
    offset += vbl_header_len; // skip tag+length, now at content
    let _vbl_end = match offset.checked_add(vbl_content_len) {
        Some(end) if end <= data.len() => end,
        _ => return None,
    };

    let mut sys_descr = None;
    let mut sys_object_id = None;

    let oid_sys_descr: &[u8] = &[0x2b, 0x06, 0x01, 0x02, 0x01, 0x01, 0x01, 0x00];
    let oid_sys_object: &[u8] = &[0x2b, 0x06, 0x01, 0x02, 0x01, 0x01, 0x02, 0x00];

    // Parse each VarBind
    while offset < _vbl_end {
        if data[offset] != 0x30 {
            break;
        }
        let (vb_content_len, vb_total) = decode_tlv(&data[offset..])?;
        let vb_end = match offset.checked_add(vb_total) {
            Some(end) if end <= data.len() && vb_total >= vb_content_len => end,
            _ => break,
        };
        let mut inner = offset + (vb_total - vb_content_len); // skip VarBind SEQUENCE header

        // Parse OID
        if inner >= vb_end || data[inner] != 0x06 {
            offset = vb_end;
            continue;
        }
        let (oid_len, oid_total) = decode_tlv(&data[inner..])?;
        if oid_total < oid_len {
            break;
        }
        let oid_data_start = inner + (oid_total - oid_len);
        let oid_end = match oid_data_start.checked_add(oid_len) {
            Some(end) if end <= vb_end => end,
            _ => break,
        };
        let oid = &data[oid_data_start..oid_end];
        inner = oid_end;

        // Parse value
        if inner >= vb_end {
            offset = vb_end;
            continue;
        }

        if oid == oid_sys_descr {
            if let Some(s) = decode_octet_string_value(&data[inner..]) {
                sys_descr = Some(s);
            }
        } else if oid == oid_sys_object {
            if let Some(s) = decode_octet_string_value(&data[inner..]) {
                sys_object_id = Some(s);
            }
        }

        offset = vb_end;
    }

    if sys_descr.is_some() || sys_object_id.is_some() {
        Some(SnmpInfo {
            sys_descr,
            sys_object_id,
        })
    } else {
        None
    }
}

/// Decode an ASN.1 TLV and return (value, bytes_consumed)
fn decode_tlv(data: &[u8]) -> Option<(usize, usize)> {
    if data.is_empty() {
        return None;
    }
    let (len, consumed) = decode_length(&data[1..])?;
    let total = 1usize.checked_add(consumed)?.checked_add(len)?;
    Some((len, total))
}

/// Decode ASN.1 length field, return (length, bytes_consumed)
fn decode_length(data: &[u8]) -> Option<(usize, usize)> {
    if data.is_empty() {
        return None;
    }
    let first = data[0];
    if first < 0x80 {
        Some((first as usize, 1))
    } else if first == 0x81 {
        if data.len() < 2 {
            return None;
        }
        Some((data[1] as usize, 2))
    } else if first == 0x82 {
        if data.len() < 3 {
            return None;
        }
        let len = ((data[1] as usize) << 8) | (data[2] as usize);
        Some((len, 3))
    } else {
        None
    }
}

/// Decode an OCTET STRING value from raw bytes starting at the tag
fn decode_octet_string_value(data: &[u8]) -> Option<String> {
    if data.is_empty() || data[0] != 0x04 {
        return None;
    }
    let (len, consumed) = decode_length(&data[1..])?;
    let start = 1 + consumed;
    if start + len > data.len() {
        return None;
    }
    String::from_utf8(data[start..start + len].to_vec()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_snmp_request() {
        let pkt = build_snmp_get_request();
        // Should start with SEQUENCE tag
        assert_eq!(pkt[0], 0x30);
        // Should contain "public" community
        let public_str = b"public";
        assert!(pkt.windows(public_str.len()).any(|w| w == public_str));
    }

    #[test]
    fn test_encode_int_zero() {
        let encoded = encode_int(0);
        assert_eq!(encoded, vec![0x02, 0x01, 0x00]);
    }

    #[test]
    fn test_encode_int_positive() {
        let encoded = encode_int(42);
        assert_eq!(encoded, vec![0x02, 0x01, 0x2A]);
    }

    #[test]
    fn test_encode_octet_string() {
        let encoded = encode_octet_string(b"hello");
        assert_eq!(encoded, vec![0x04, 0x05, b'h', b'e', b'l', b'l', b'o']);
    }

    #[test]
    fn test_decode_length_short() {
        assert_eq!(decode_length(&[0x10]).unwrap(), (0x10, 1));
    }

    #[test]
    fn test_decode_length_medium() {
        assert_eq!(decode_length(&[0x81, 0xFF]).unwrap(), (255, 2));
    }

    #[test]
    fn test_parse_snmp_response_invalid() {
        assert!(parse_snmp_response(&[]).is_none());
        assert!(parse_snmp_response(&[0x30]).is_none());
    }

    #[test]
    fn test_parse_real_snmp_response() {
        // A real-ish SNMP GetResponse for sysDescr = "Linux server 5.15.0"
        let response = build_test_snmp_response("Linux server 5.15.0");
        let info = parse_snmp_response(&response).expect("parse should return Some");
        assert_eq!(info.sys_descr.unwrap(), "Linux server 5.15.0");
    }

    fn build_test_snmp_response(sys_descr: &str) -> Vec<u8> {
        // Build a minimal SNMP GetResponse
        let version = encode_int(0x00);
        let community = encode_octet_string(b"public");

        let request_id = encode_int(0x00);
        let error_status = encode_int(0x00);
        let error_index = encode_int(0x00);

        // VarBind: sysDescr OID + value
        let oid = encode_oid(&[0x2b, 0x06, 0x01, 0x02, 0x01, 0x01, 0x01, 0x00]);
        let value = encode_octet_string(sys_descr.as_bytes());
        let varbind = concat_tlv(0x30, &[oid, value]);
        let varbind_list = concat_tlv(0x30, &[varbind]);

        let response_pdu = concat_tlv(0xA2, &[request_id, error_status, error_index, varbind_list]);

        concat_tlv(0x30, &[version, community, response_pdu])
    }
}

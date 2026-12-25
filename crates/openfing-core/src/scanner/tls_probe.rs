//! HTTPS certificate inspection.
//!
//! Many routers, cameras, NAS boxes and printers present self-signed HTTPS
//! certificates whose Subject/Issuer contains the vendor and model (e.g.
//! `O=ZTE Corporation, CN=ZXHN E1630`). Even on Android, where MAC addresses
//! are hidden, this gives us a strong vendor/model signal.

use reqwest::tls::TlsInfo;
use std::net::IpAddr;
use std::sync::OnceLock;
use std::time::Duration;
use tracing::debug;

const TLS_TIMEOUT_MS: u64 = 2500;

/// Certificate identity fields extracted from the peer's leaf certificate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TlsCertInfo {
    pub subject_cn: Option<String>,
    pub subject_org: Option<String>,
    pub subject_ou: Option<String>,
    pub issuer_cn: Option<String>,
    pub issuer_org: Option<String>,
}

impl TlsCertInfo {
    /// Concatenate identity fields for free-form vendor inference.
    pub fn vendor_text(&self) -> String {
        [
            self.subject_org.as_deref(),
            self.subject_ou.as_deref(),
            self.subject_cn.as_deref(),
            self.issuer_org.as_deref(),
            self.issuer_cn.as_deref(),
        ]
        .into_iter()
        .flatten()
        .filter(|s| !s.trim().is_empty())
        .collect::<Vec<_>>()
        .join(" ")
    }

    /// Candidate model name from the subject CN, skipping generic/localhost CNs.
    pub fn model_hint(&self, ip: IpAddr) -> Option<String> {
        let cn = self.subject_cn.as_deref()?.trim();
        if cn.is_empty() || cn.len() > 64 {
            return None;
        }
        let lower = cn.to_ascii_lowercase();
        let generic = [
            "localhost",
            "self-signed",
            "self signed",
            "unknown",
            "default",
            "ssl",
            "tls",
            "certificate",
            "server",
            "router",
            "gateway",
        ];
        if lower == ip.to_string()
            || cn.starts_with('*')
            || generic.contains(&lower.as_str())
            || lower.starts_with("192.168.")
            || lower.starts_with("10.")
        {
            return None;
        }
        Some(cn.to_string())
    }
}

/// Probe HTTPS ports and parse the leaf certificate.
pub async fn probe_https_cert_ports(ip: IpAddr) -> Option<TlsCertInfo> {
    for port in [443u16, 8443u16] {
        if let Some(info) = probe_https_cert(ip, port).await {
            debug!("TLS cert from {}:{}: {:?}", ip, port, info);
            return Some(info);
        }
    }
    None
}

/// Fetch the peer certificate from `https://ip:port/` and parse it.
static TLS_CLIENT: OnceLock<Option<reqwest::Client>> = OnceLock::new();

fn tls_client() -> Option<&'static reqwest::Client> {
    TLS_CLIENT
        .get_or_init(|| {
            reqwest::Client::builder()
                .danger_accept_invalid_certs(true)
                .tls_info(true)
                .no_proxy()
                .timeout(Duration::from_millis(TLS_TIMEOUT_MS))
                .build()
                .ok()
        })
        .as_ref()
}

pub async fn probe_https_cert(ip: IpAddr, port: u16) -> Option<TlsCertInfo> {
    let timeout = Duration::from_millis(TLS_TIMEOUT_MS);
    let client = tls_client()?;

    let host = if ip.is_ipv6() {
        format!("[{ip}]")
    } else {
        ip.to_string()
    };
    let url = format!("https://{host}:{port}/");

    let result = tokio::time::timeout(timeout, async {
        let response = client.get(&url).send().await.ok()?;
        let tls = response.extensions().get::<TlsInfo>()?.clone();
        let der = tls.peer_certificate()?;
        parse_certificate(der)
    })
    .await;

    result.ok().flatten()
}

/// Parse a DER-encoded X.509 certificate enough to extract Subject/Issuer names.
/// This deliberately implements only the small ASN.1 subset needed here to avoid
/// pulling a full X.509 stack into the Android build.
pub fn parse_certificate(der: &[u8]) -> Option<TlsCertInfo> {
    let (tag, cert_body, _) = read_tlv(der)?;
    if tag != 0x30 {
        return None;
    }
    let (tag, tbs_body, _) = read_tlv(cert_body)?;
    if tag != 0x30 {
        return None;
    }

    let mut rest = tbs_body;
    // Optional [0] EXPLICIT version
    let (tag, _, next) = read_tlv(rest)?;
    if tag == 0xA0 {
        rest = next;
    }
    // serialNumber INTEGER
    let (tag, _, next) = read_tlv(rest)?;
    if tag != 0x02 {
        return None;
    }
    rest = next;
    // signature AlgorithmIdentifier SEQUENCE
    let (tag, _, next) = read_tlv(rest)?;
    if tag != 0x30 {
        return None;
    }
    rest = next;
    // issuer Name
    let (tag, issuer_body, next) = read_tlv(rest)?;
    if tag != 0x30 {
        return None;
    }
    rest = next;
    // validity SEQUENCE
    let (tag, _, next) = read_tlv(rest)?;
    if tag != 0x30 {
        return None;
    }
    rest = next;
    // subject Name
    let (tag, subject_body, _) = read_tlv(rest)?;
    if tag != 0x30 {
        return None;
    }

    let issuer = parse_name(issuer_body);
    let subject = parse_name(subject_body);
    Some(TlsCertInfo {
        subject_cn: subject.cn,
        subject_org: subject.org,
        subject_ou: subject.ou,
        issuer_cn: issuer.cn,
        issuer_org: issuer.org,
    })
}

#[derive(Default)]
struct NameFields {
    cn: Option<String>,
    org: Option<String>,
    ou: Option<String>,
}

fn parse_name(mut body: &[u8]) -> NameFields {
    let mut fields = NameFields::default();
    while !body.is_empty() {
        let Some((tag, set_body, rest)) = read_tlv(body) else {
            break;
        };
        body = rest;
        if tag != 0x31 {
            continue;
        }
        let mut set = set_body;
        while !set.is_empty() {
            let Some((tag, seq_body, rest)) = read_tlv(set) else {
                break;
            };
            set = rest;
            if tag != 0x30 {
                continue;
            }
            let Some((tag, oid, rest)) = read_tlv(seq_body) else {
                continue;
            };
            if tag != 0x06 {
                continue;
            }
            let Some((_, value, _)) = read_tlv(rest) else {
                continue;
            };
            let decoded = decode_der_string(value);
            if decoded.is_empty() {
                continue;
            }
            match oid {
                [0x55, 0x04, 0x03] if fields.cn.is_none() => fields.cn = Some(decoded),
                [0x55, 0x04, 0x0A] if fields.org.is_none() => fields.org = Some(decoded),
                [0x55, 0x04, 0x0B] if fields.ou.is_none() => fields.ou = Some(decoded),
                _ => {}
            }
        }
    }
    fields
}

#[allow(clippy::chunks_exact_to_as_chunks)]
fn decode_der_string(value: &[u8]) -> String {
    // BMPString (UTF-16BE)
    if value.len() >= 2 && value.len() % 2 == 0 && value.contains(&0) {
        let units: Vec<u16> = value
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        if let Ok(s) = String::from_utf16(&units) {
            return s.trim().to_string();
        }
    }
    String::from_utf8_lossy(value).trim().to_string()
}

fn read_tlv(data: &[u8]) -> Option<(u8, &[u8], &[u8])> {
    if data.len() < 2 {
        return None;
    }
    let tag = data[0];
    let first = data[1];
    let (len, header_len) = if first & 0x80 == 0 {
        (first as usize, 2)
    } else {
        let n = (first & 0x7f) as usize;
        if n == 0 || n > 4 || data.len() < 2 + n {
            return None;
        }
        let mut len = 0usize;
        for &b in &data[2..2 + n] {
            len = (len << 8) | b as usize;
        }
        (len, 2 + n)
    };
    if header_len.checked_add(len)? > data.len() {
        return None;
    }
    Some((
        tag,
        &data[header_len..header_len + len],
        &data[header_len + len..],
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_subject_and_issuer_from_der_certificate() {
        let der = include_bytes!("../../tests/fixtures/zte-cert.der");
        let info = parse_certificate(der).expect("certificate should parse");
        assert_eq!(info.subject_cn.as_deref(), Some("ZXHN E1630"));
        assert_eq!(info.subject_org.as_deref(), Some("ZTE Corporation"));
        assert_eq!(info.subject_ou.as_deref(), Some("CPE"));
        assert_eq!(info.issuer_org.as_deref(), Some("ZTE Corporation"));
        assert_eq!(
            crate::fingerprint::infer_vendor_from_text(&info.vendor_text()).as_deref(),
            Some("ZTE")
        );
    }

    #[test]
    fn rejects_malformed_der() {
        assert!(parse_certificate(&[]).is_none());
        assert!(parse_certificate(&[0x30, 0x05, 0x30, 0x01]).is_none());
        assert!(parse_certificate(b"not a certificate").is_none());
    }

    #[test]
    fn skips_generic_model_hints() {
        let ip: IpAddr = "192.168.2.1".parse().unwrap();
        let info = TlsCertInfo {
            subject_cn: Some("localhost".into()),
            ..Default::default()
        };
        assert!(info.model_hint(ip).is_none());
        let info = TlsCertInfo {
            subject_cn: Some("ZXHN E1630".into()),
            ..Default::default()
        };
        assert_eq!(info.model_hint(ip).as_deref(), Some("ZXHN E1630"));
    }
}

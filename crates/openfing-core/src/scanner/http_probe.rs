use std::net::{IpAddr, SocketAddr};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tracing::debug;

const HTTP_TIMEOUT_MS: u64 = 3000;
const MAX_RESPONSE_BYTES: usize = 4096;

/// HTTP probe result from a web-enabled device
#[derive(Debug, Clone)]
pub struct HttpProbeResult {
    pub server: Option<String>,
    pub title: Option<String>,
}

/// Probe an HTTP port on a device to extract the Server header and HTML title.
/// This identifies routers, cameras, printers, NAS devices, etc.
pub async fn probe_http(ip: IpAddr, port: u16) -> Option<HttpProbeResult> {
    let addr = SocketAddr::new(ip, port);
    let timeout = std::time::Duration::from_millis(HTTP_TIMEOUT_MS);

    let mut stream = match tokio::time::timeout(timeout, TcpStream::connect(addr)).await {
        Ok(Ok(s)) => s,
        _ => return None,
    };

    // Send HTTP GET request
    let request = format!(
        "GET / HTTP/1.0\r\nHost: {ip}\r\nUser-Agent: Mozilla/5.0\r\nConnection: close\r\n\r\n"
    );

    if stream.write_all(request.as_bytes()).await.is_err() {
        return None;
    }

    // Read response
    let mut buf = vec![0u8; MAX_RESPONSE_BYTES];
    let n = match tokio::time::timeout(timeout, stream.read(&mut buf)).await {
        Ok(Ok(n)) if n > 0 => n,
        _ => return None,
    };

    let response = String::from_utf8_lossy(&buf[..n]);

    Some(HttpProbeResult {
        server: extract_server_header(&response),
        title: extract_html_title(&response),
    })
}

/// Probe common HTTP ports on a device.
/// Returns the first successful probe result.
pub async fn probe_http_ports(ip: IpAddr) -> Option<HttpProbeResult> {
    // Skip HTTPS ports — plain TCP probe cannot negotiate TLS
    let ports = [80, 8080, 8000, 8888];

    for &port in &ports {
        if let Some(result) = probe_http(ip, port).await {
            debug!("HTTP probe on {}:{} succeeded", ip, port);
            return Some(result);
        }
    }

    None
}

/// Extract the Server header value from an HTTP response
fn extract_server_header(response: &str) -> Option<String> {
    for line in response.lines() {
        let lower = line.to_lowercase();
        if lower.starts_with("server:") {
            let value = line[7..].trim().to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

/// Find an ASCII pattern case-insensitively without changing byte offsets.
fn find_ascii_case_insensitive(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    let h = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.is_empty() || from > h.len() || h.len() - from < n.len() {
        return None;
    }
    h[from..]
        .windows(n.len())
        .position(|window| window.eq_ignore_ascii_case(n))
        .map(|offset| offset + from)
}

/// Extract the HTML <title> tag content from an HTTP response
fn extract_html_title(response: &str) -> Option<String> {
    let start_tag = "<title>";
    let end_tag = "</title>";

    let start = find_ascii_case_insensitive(response, start_tag, 0)? + start_tag.len();
    let end = find_ascii_case_insensitive(response, end_tag, start)?;

    let title = response[start..end].trim();
    if title.is_empty() {
        None
    } else {
        Some(title.to_string())
    }
}

/// Classify device type from HTTP Server header
pub fn classify_by_server_header(server: &str) -> Option<crate::model::DeviceType> {
    use crate::model::DeviceType;

    let s = server.to_lowercase();

    // Embedded web servers — common in routers, cameras, IoT
    if s.contains("goahead")
        || s.contains("lighttpd")
        || s.contains("mini_httpd")
        || s.contains("httpd")
        || s.contains("bozotic")
    {
        // These are ambiguous — could be router, camera, or IoT
        return None;
    }

    // Router-specific server strings
    if s.contains("routeros")
        || s.contains("mikrotik")
        || s.contains("ubiquiti")
        || s.contains("openwrt")
        || s.contains("dd-wrt")
        || s.contains("netgear")
        || s.contains("tp-link")
        || s.contains("d-link")
        || s.contains("linksys")
    {
        return Some(DeviceType::Router);
    }

    // Camera-specific server strings
    if s.contains("hikvision") || s.contains("dahua") || s.contains("ip camera") {
        return Some(DeviceType::Camera);
    }

    // NAS-specific server strings
    if s.contains("synology") || s.contains("qnap") || s.contains("nas") {
        return Some(DeviceType::NAS);
    }

    // Full web servers — usually indicate a server
    if s.contains("apache")
        || s.contains("nginx")
        || s.contains("iis")
        || s.contains("caddy")
        || s.contains("tomcat")
        || s.contains("jetty")
    {
        return Some(DeviceType::Server);
    }

    None
}

/// Classify device type from HTTP title
pub fn classify_by_http_title(title: &str) -> Option<crate::model::DeviceType> {
    use crate::model::DeviceType;

    let t = title.to_lowercase();

    // Routers
    if t.contains("router")
        || t.contains("gateway")
        || t.contains("modem")
        || t.contains("tp-link")
        || t.contains("d-link")
        || t.contains("netgear")
        || t.contains("openwrt")
        || t.contains("dd-wrt")
        || t.contains("mikrotik")
        || t.contains("ubiquiti")
        || (t.contains("asus") && t.contains("router"))
    {
        return Some(DeviceType::Router);
    }

    // Printers
    if t.contains("printer")
        || t.contains("laserjet")
        || t.contains("pixma")
        || t.contains("workforce")
        || t.contains("epson")
        || t.contains("brother")
        || t.contains("hp laser")
        || (t.contains("canon") && t.contains("print"))
    {
        return Some(DeviceType::Printer);
    }

    // Cameras
    if t.contains("camera")
        || t.contains("webcam")
        || t.contains("ip cam")
        || t.contains("hikvision")
        || t.contains("dahua")
        || t.contains("doorbell")
    {
        return Some(DeviceType::Camera);
    }

    // NAS
    if t.contains("nas")
        || t.contains("synology")
        || t.contains("qnap")
        || t.contains("diskstation")
        || t.contains("storage")
    {
        return Some(DeviceType::NAS);
    }

    // Smart TV
    if t.contains("smart tv")
        || t.contains("roku")
        || t.contains("chromecast")
        || t.contains("fire tv")
        || t.contains("apple tv")
    {
        return Some(DeviceType::SmartTV);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_server_header() {
        let response =
            "HTTP/1.1 200 OK\r\nServer: Apache/2.4.41\r\nContent-Type: text/html\r\n\r\n<html>";
        assert_eq!(extract_server_header(response).unwrap(), "Apache/2.4.41");
    }

    #[test]
    fn test_extract_server_header_case_insensitive() {
        let response = "HTTP/1.1 200 OK\r\nserver: nginx/1.18.0\r\n\r\n";
        assert_eq!(extract_server_header(response).unwrap(), "nginx/1.18.0");
    }

    #[test]
    fn test_extract_html_title() {
        let response = "<html><head><title>TP-Link Router</title></head><body></body></html>";
        assert_eq!(extract_html_title(response).unwrap(), "TP-Link Router");
    }

    #[test]
    fn test_extract_html_title_with_whitespace() {
        let response = "<html><head><title>  D-Link Web Management  </title></head></html>";
        assert_eq!(
            extract_html_title(response).unwrap(),
            "D-Link Web Management"
        );
    }

    #[test]
    fn test_extract_html_title_case_insensitive() {
        let response = "<html><head><TITLE>Synology DiskStation</TITLE></head></html>";
        assert_eq!(
            extract_html_title(response).unwrap(),
            "Synology DiskStation"
        );
    }

    #[test]
    fn test_no_title() {
        let response = "HTTP/1.1 200 OK\r\n\r\n<html><body>No title</body></html>";
        assert!(extract_html_title(response).is_none());
    }

    #[test]
    fn test_classify_by_server_header() {
        use crate::model::DeviceType;

        assert_eq!(
            classify_by_server_header("RouterOS/6.48"),
            Some(DeviceType::Router)
        );
        assert_eq!(
            classify_by_server_header("Apache/2.4.41"),
            Some(DeviceType::Server)
        );
        assert_eq!(
            classify_by_server_header("nginx/1.18.0"),
            Some(DeviceType::Server)
        );
        assert_eq!(
            classify_by_server_header("Hikvision-Webs"),
            Some(DeviceType::Camera)
        );
        assert_eq!(classify_by_server_header("GoAhead-Webs"), None); // ambiguous
    }

    #[test]
    fn test_classify_by_http_title() {
        use crate::model::DeviceType;

        assert_eq!(
            classify_by_http_title("TP-Link Router"),
            Some(DeviceType::Router)
        );
        assert_eq!(
            classify_by_http_title("Synology DiskStation"),
            Some(DeviceType::NAS)
        );
        assert_eq!(
            classify_by_http_title("HP LaserJet"),
            Some(DeviceType::Printer)
        );
        assert_eq!(
            classify_by_http_title("Hikvision IP Camera"),
            Some(DeviceType::Camera)
        );
    }
}

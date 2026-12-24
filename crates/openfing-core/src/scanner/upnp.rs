const UPNP_TIMEOUT_MS: u64 = 3000;

/// UPnP device info from SSDP description XML
#[derive(Debug, Clone)]
pub struct UpnpDeviceInfo {
    pub friendly_name: Option<String>,
    pub model_name: Option<String>,
    pub manufacturer: Option<String>,
    pub device_type: Option<String>,
}

/// Given an SSDP LOCATION URL, fetch the device description XML
/// and extract device info fields.
pub async fn fetch_device_description(location_url: &str) -> Option<UpnpDeviceInfo> {
    let timeout = std::time::Duration::from_millis(UPNP_TIMEOUT_MS);

    let response = tokio::time::timeout(timeout, reqwest::get(location_url))
        .await
        .ok()?;

    let body = match response {
        Ok(resp) => resp.text().await.ok()?,
        Err(_) => return None,
    };

    Some(parse_device_description(&body))
}

/// Parse a UPnP device description XML to extract device info.
///
/// We use simple string parsing instead of an XML parser to avoid
/// adding a dependency. UPnP XML is fairly structured and predictable.
fn parse_device_description(xml: &str) -> UpnpDeviceInfo {
    UpnpDeviceInfo {
        friendly_name: extract_xml_text(xml, "friendlyName"),
        model_name: extract_xml_text(xml, "modelName"),
        manufacturer: extract_xml_text(xml, "manufacturer"),
        device_type: extract_xml_text(xml, "deviceType"),
    }
}

/// Extract text content between XML tags.
/// Handles both `<tag>value</tag>` and `<tag />` forms.
fn extract_xml_text(xml: &str, tag: &str) -> Option<String> {
    let open_tag = format!("<{tag}>");
    let close_tag = format!("</{tag}>");

    // Find the opening tag
    let start = xml.find(&open_tag)? + open_tag.len();
    // Find the closing tag
    let end = xml[start..].find(&close_tag)? + start;

    let value = xml[start..end].trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_string())
    }
}

/// Classify device type from UPnP deviceType string
pub fn classify_upnp_device_type(device_type: &str) -> Option<crate::model::DeviceType> {
    use crate::model::DeviceType;

    let dt = device_type.to_lowercase();

    if dt.contains("mediarenderer") || dt.contains("mediaserver") {
        return Some(DeviceType::SmartTV);
    }

    if dt.contains("basic") && dt.contains("camera") {
        return Some(DeviceType::Camera);
    }

    if dt.contains("internetgatewaydevice") || dt.contains("wanconnectiondevice") {
        return Some(DeviceType::Router);
    }

    if dt.contains("printer") || dt.contains("printbasic") {
        return Some(DeviceType::Printer);
    }

    if dt.contains("lighting")
        || dt.contains("switch")
        || dt.contains("thermostat")
        || dt.contains("sensor")
    {
        return Some(DeviceType::IoT);
    }

    if dt.contains("networkaccessdevice") {
        return Some(crate::model::DeviceType::Router);
    }

    None
}

/// Classify device type from UPnP friendlyName and modelName
pub fn classify_upnp_names(
    friendly_name: Option<&str>,
    model_name: Option<&str>,
    manufacturer: Option<&str>,
) -> Option<crate::model::DeviceType> {
    use crate::model::DeviceType;

    let name = friendly_name.unwrap_or("").to_lowercase();
    let model = model_name.unwrap_or("").to_lowercase();
    let mfr = manufacturer.unwrap_or("").to_lowercase();

    let combined = format!("{name} {model} {mfr}");

    // Smart TV
    if combined.contains("tv")
        || combined.contains("roku")
        || combined.contains("chromecast")
        || combined.contains("fire tv")
        || combined.contains("apple tv")
        || combined.contains("smart tv")
    {
        return Some(DeviceType::SmartTV);
    }

    // Router
    if combined.contains("router")
        || combined.contains("gateway")
        || combined.contains("modem")
        || combined.contains("access point")
        || combined.contains("igd")
        || combined.contains("zxhn")
    {
        return Some(DeviceType::Router);
    }

    // Printer
    if combined.contains("printer")
        || combined.contains("laserjet")
        || combined.contains("pixma")
        || combined.contains("workforce")
    {
        return Some(DeviceType::Printer);
    }

    // Camera
    if combined.contains("camera")
        || combined.contains("cam")
        || combined.contains("doorbell")
        || combined.contains("security")
    {
        return Some(DeviceType::Camera);
    }

    // Speaker / Audio
    if combined.contains("speaker")
        || combined.contains("sonos")
        || combined.contains("echo")
        || combined.contains("homepod")
        || combined.contains("soundbar")
    {
        return Some(DeviceType::IoT);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_device_description() {
        let xml = r#"<?xml version="1.0"?>
<root xmlns="urn:schemas-upnp-org:device-1-0">
  <device>
    <deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>
    <friendlyName>Living Room TV</friendlyName>
    <modelName>Samsung TV</modelName>
    <manufacturer>Samsung Electronics</manufacturer>
  </device>
</root>"#;

        let info = parse_device_description(xml);
        assert_eq!(info.friendly_name.unwrap(), "Living Room TV");
        assert_eq!(info.model_name.unwrap(), "Samsung TV");
        assert_eq!(info.manufacturer.unwrap(), "Samsung Electronics");
        assert_eq!(
            info.device_type.unwrap(),
            "urn:schemas-upnp-org:device:MediaRenderer:1"
        );
    }

    #[test]
    fn test_extract_xml_text() {
        let xml = "<modelName>Test Device</modelName>";
        assert_eq!(extract_xml_text(xml, "modelName").unwrap(), "Test Device");
    }

    #[test]
    fn test_classify_upnp_device_type() {
        use crate::model::DeviceType;

        assert_eq!(
            classify_upnp_device_type("urn:schemas-upnp-org:device:MediaRenderer:1"),
            Some(DeviceType::SmartTV)
        );
        assert_eq!(
            classify_upnp_device_type("urn:schemas-upnp-org:device:InternetGatewayDevice:1"),
            Some(DeviceType::Router)
        );
        assert_eq!(
            classify_upnp_device_type("urn:schemas-upnp-org:device:Basic:1"),
            None // "Basic" alone doesn't match
        );
    }

    #[test]
    fn test_classify_upnp_names() {
        use crate::model::DeviceType;

        assert_eq!(
            classify_upnp_names(Some("Living Room TV"), Some("SmartTV"), Some("Samsung")),
            Some(DeviceType::SmartTV)
        );
        assert_eq!(
            classify_upnp_names(Some("TP-Link Router"), None, None),
            Some(DeviceType::Router)
        );
        assert_eq!(
            classify_upnp_names(Some("HP LaserJet"), None, None),
            Some(DeviceType::Printer)
        );
    }
}

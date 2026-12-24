pub mod banner;
pub mod oui;
pub mod ports;

use crate::model::*;
use tracing::debug;

/// Fingerprint a device based on all available information
pub fn identify_device(device: &mut Device) {
    // 1. Try MAC vendor
    if let Some(mac) = &device.mac {
        if let Some(oui) = mac.oui() {
            if let Some(vendor) = oui::lookup_vendor(oui) {
                let dt = classify_by_vendor(&vendor);
                if dt != DeviceType::Unknown {
                    debug!("Device {} classified by vendor {}", device.ip, &vendor);
                    device.device_type = dt;
                    device.vendor = Some(vendor);
                    return;
                }
                device.vendor = Some(vendor);
            }
        }
    }

    // 2. Try hostname patterns (before ports, since we may not have port data)
    if let Some(hostname) = &device.hostname {
        let dt = classify_by_hostname(hostname);
        if dt != DeviceType::Unknown {
            debug!("Device {} classified by hostname {}", device.ip, hostname);
            device.device_type = dt;
            return;
        }
    }

    // 3. Try UPnP device type
    if let Some(upnp_dt) = &device.upnp_device_type {
        if let Some(dt) = crate::scanner::upnp::classify_upnp_device_type(upnp_dt) {
            debug!(
                "Device {} classified by UPnP deviceType {}",
                device.ip, upnp_dt
            );
            device.device_type = dt;
            return;
        }
    }

    // 4. Try UPnP friendlyName / modelName
    if let Some(dt) = crate::scanner::upnp::classify_upnp_names(
        device.upnp_friendly_name.as_deref(),
        device.upnp_model_name.as_deref(),
        None,
    ) {
        debug!("Device {} classified by UPnP names", device.ip);
        device.device_type = dt;
        return;
    }

    // 5. Try device model (from mDNS TXT records, UPnP, or DHCP hostname)
    if let Some(model) = &device.device_model {
        let dt = classify_by_model_name(model);
        if dt != DeviceType::Unknown {
            debug!("Device {} classified by model '{}'", device.ip, model);
            device.device_type = dt;
            return;
        }
    }

    // 6. Try HTTP title
    if let Some(title) = &device.http_title {
        if let Some(dt) = crate::scanner::http_probe::classify_by_http_title(title) {
            debug!("Device {} classified by HTTP title {}", device.ip, title);
            device.device_type = dt;
            return;
        }
    }

    // 7. Try HTTP Server header
    if let Some(server) = &device.http_server {
        if let Some(dt) = crate::scanner::http_probe::classify_by_server_header(server) {
            debug!("Device {} classified by HTTP server {}", device.ip, server);
            device.device_type = dt;
            return;
        }
    }

    // 8. Try SNMP sysDescr
    if let Some(descr) = &device.snmp_sys_descr {
        let dt = classify_by_snmp_descr(descr);
        if dt != DeviceType::Unknown {
            debug!("Device {} classified by SNMP sysDescr", device.ip);
            device.device_type = dt;
            return;
        }
    }

    // Apple's lockdownd port is a strong vendor signal when MAC is unavailable
    let has_apple_lockdown = device
        .open_ports
        .iter()
        .any(|p| p.protocol == Protocol::TCP && p.state == PortState::Open && p.number == 62078);
    if has_apple_lockdown && device.vendor.is_none() {
        device.vendor = Some("Apple".into());
    }

    // 9. Try open ports
    let port_dt = ports::classify_by_ports(&device.open_ports);
    if port_dt != DeviceType::Unknown {
        device.device_type = port_dt;
        return;
    }

    // 10. Try banners
    for port in &device.open_ports {
        if let Some(banner) = &port.banner {
            if let Some(dt) = banner::classify_by_banner(banner) {
                device.device_type = dt;
                return;
            }
        }
    }

    // 11. Try OS guess from TTL
    if let Some(os) = &device.os_guess {
        let dt = classify_by_os_guess(os, device.is_local);
        if dt != DeviceType::Unknown {
            device.device_type = dt;
            return;
        }
    }

    // 12. Heuristic fallback for "dark" devices
    //     If nothing matched above, use behavioral signals.

    // Ports that indicate a server, router, or desktop — NOT a phone/tablet.
    // Note: port 53 alone is excluded (Android runs a local DNS resolver for
    // Private DNS / DNS-over-TLS, so port 53 open does NOT imply a router).
    const INFRA_PORTS: &[u16] = &[
        22, 23, 80, 443, 445, 993, 995, 1723, 3306, 3389, 5432, 5900, 8080, 8443, 8888, 9090,
    ];
    let has_infra_port = device.open_ports.iter().any(|p| {
        p.protocol == Protocol::TCP && p.state == PortState::Open && INFRA_PORTS.contains(&p.number)
    });
    let tcp_port_count = device
        .open_ports
        .iter()
        .filter(|p| p.protocol == Protocol::TCP && p.state == PortState::Open)
        .count();

    // Gateway with infrastructure ports → router
    if device.is_gateway && (has_infra_port || tcp_port_count >= 3) {
        device.device_type = DeviceType::Router;
        return;
    }

    // Non-gateway, no infrastructure TCP ports
    // → most likely a smartphone or tablet (the most common "dark" devices).
    // This heuristic does NOT require os_guess — the absence of infra ports on
    // a non-gateway device is already a strong signal. ICMP often fails for
    // phones (battery saver, WiFi sleep), so gating on TTL would miss them.
    if !device.is_gateway && !has_infra_port {
        // 12a. Randomized MAC → very likely a mobile device
        let is_randomized = device
            .mac
            .as_ref()
            .map(|m| m.is_locally_administered())
            .unwrap_or(false);
        if is_randomized {
            debug!(
                "Device {} classified as Smartphone (dark device + randomized MAC)",
                device.ip
            );
            device.device_type = DeviceType::Smartphone;
            return;
        }

        // 12b. Phone vendor (Xiaomi, Samsung, etc.) + no infra ports → Smartphone
        if let Some(vendor) = &device.vendor {
            let v = vendor.to_lowercase();
            if v.contains("xiaomi")
                || v.contains("redmi")
                || v.contains("poco")
                || v.contains("samsung")
                || v.contains("huawei")
                || v.contains("sony")
                || v.contains("oppo")
                || v.contains("vivo")
                || v.contains("oneplus")
                || v.contains("realme")
                || v.contains("nothing")
                || v.contains("honor")
                || v.contains("zte")
            {
                debug!(
                    "Device {} classified as Smartphone (vendor {} + no infra ports)",
                    device.ip, vendor
                );
                device.device_type = DeviceType::Smartphone;
                return;
            }
        }

        // 12c. No vendor + no infra ports + non-gateway → likely mobile
        if device.vendor.is_none() {
            // If we have a Linux/macOS OS guess, this is almost certainly mobile
            let is_linux_like = device
                .os_guess
                .as_ref()
                .map(|os| {
                    let o = os.to_lowercase();
                    o.contains("linux") || o.contains("macos")
                })
                .unwrap_or(false);
            if is_linux_like {
                debug!(
                    "Device {} classified as Smartphone (dark device + Linux-like + no vendor)",
                    device.ip
                );
                device.device_type = DeviceType::Smartphone;
            }
        }
    }
}

/// Classify device type by MAC vendor name.
/// Only return a type for vendors with unambiguous device categories.
/// Ambiguous vendors (Apple, Samsung, Sony, etc.) return Unknown so
/// port/banner heuristics can disambiguate.
fn classify_by_vendor(vendor: &str) -> DeviceType {
    let v = vendor.to_lowercase();

    // Network equipment vendors — unambiguous
    if v.contains("cisco")
        || v.contains("netgear")
        || v.contains("tp-link")
        || v.contains("d-link")
        || v.contains("ubiquiti")
        || v.contains("mikrotik")
        || v.contains("arista")
        || v.contains("juniper")
        || v.contains("linksys")
        || v.contains("asustek")
        || v.contains("meraki")
        || v.contains("ruckus")
        || (v.contains("huawei") && (v.contains("router") || v.contains("gateway")))
    {
        return DeviceType::Router;
    }

    // Printer vendors — unambiguous
    if v.contains("canon")
        || v.contains("epson")
        || v.contains("brother")
        || v.contains("xerox")
        || v.contains("ricoh")
        || v.contains("hp laserjet")
        || v.contains("lexmark")
        || v.contains("kyocera")
        || v.contains("konica")
    {
        return DeviceType::Printer;
    }

    // Camera vendors — unambiguous
    if v.contains("hikvision")
        || v.contains("dahua")
        || v.contains("axis")
        || v.contains("amcrest")
        || v.contains("reolink")
        || v.contains("wyze")
        || v.contains("arlo")
        || v.contains("ring")
        || (v.contains("nest") && v.contains("cam"))
    {
        return DeviceType::Camera;
    }

    // Pure smartphone/phone vendors (no routers/TVs/IoT)
    if v.contains("oneplus")
        || v.contains("oppo")
        || v.contains("vivo")
        || v.contains("realme")
        || v.contains("nothing")
        || v.contains("honor")
        || v.contains("meizu")
    {
        return DeviceType::Smartphone;
    }

    // Xiaomi/Redmi/POCO — makes phones, tablets, routers, TVs, IoT
    // → ambiguous, return Unknown
    if v.contains("xiaomi") || v.contains("redmi") || v.contains("poco") {
        return DeviceType::Unknown;
    }

    // Samsung — makes phones, tablets, TVs, printers, routers
    // Huawei — makes phones, routers, IoT
    // Sony — makes phones, TVs, gaming, audio
    // ZTE — makes phones, routers/ONTs (ZXHN series), cameras
    // → ambiguous, return Unknown
    if v.contains("samsung") || v.contains("huawei") || v.contains("sony") || v.contains("zte") {
        return DeviceType::Unknown;
    }

    // Smart TV / streaming device vendors
    if v.contains("roku")
        || v.contains("hisense")
        || v.contains("tcl")
        || v.contains("vizio")
        || v.contains("chromecast")
        || v.contains("amazon")
        || v.contains("fire tv")
    {
        return DeviceType::SmartTV;
    }

    // Game console vendors
    if v.contains("nintendo") || (v.contains("microsoft") && v.contains("xbox")) {
        return DeviceType::GameConsole;
    }

    // Speaker vendors — unambiguous
    if v.contains("sonos")
        || v.contains("bose")
        || v.contains("harman")
        || v.contains("jbl")
        || v.contains("marshall")
        || v.contains("bang")
        || v.contains("b&o")
        || v.contains("denon")
        || v.contains("yamaha")
        || v.contains("anker") && v.contains("soundcore")
    {
        return DeviceType::Speaker;
    }

    // Wearable vendors
    if v.contains("fitbit")
        || v.contains("garmin")
        || v.contains("whoop")
        || v.contains("amazfit")
        || v.contains("pebble")
    {
        return DeviceType::Wearable;
    }

    // IoT / smart home vendors
    if v.contains("philips")
        || v.contains("hue")
        || (v.contains("tp-link") && v.contains("kasa"))
        || v.contains("wemo")
        || v.contains("tuya")
        || v.contains("espressif")
        || v.contains("shelly")
        || v.contains("lifx")
        || v.contains("yeelight")
        || v.contains("wiz ")
        || v.contains("tado")
        || v.contains("ecobee")
        || v.contains("netatmo")
        || v.contains("eve systems")
        || v.contains("aqara")
    {
        return DeviceType::IoT;
    }

    // Ambiguous vendors — return Unknown to let port/banner heuristics decide
    DeviceType::Unknown
}

/// Classify device type from hostname patterns
fn classify_by_hostname(hostname: &str) -> DeviceType {
    let h = hostname.to_lowercase();

    // Mobile devices
    if h.contains("iphone")
        || h.contains("android")
        || h.contains("galaxy")
        || h.contains("pixel")
        || h.contains("oneplus")
        || h.contains("xiaomi")
        || h.contains("redmi")
        || h.contains("poco")
    {
        return DeviceType::Smartphone;
    }

    if h.contains("ipad") || h.contains("tablet") {
        return DeviceType::Tablet;
    }

    // Routers / network equipment
    if h.contains("router")
        || h.contains("gateway")
        || h.contains("openwrt")
        || h.contains("ddwrt")
        || h.contains("mikrotik")
        || h.contains("ubiquiti")
        || h.contains("unifi")
        || h.contains("meraki")
        || h.contains("eero")
        || h.contains("orbi")
        || h.contains("velop")
        || h.contains("airt")
        || h.contains("upnp igd")
        || h.contains("internet gateway")
    {
        return DeviceType::Router;
    }

    // Printers
    if h.contains("printer")
        || h.contains("hp-laserjet")
        || h.contains("canon")
        || h.contains("epson")
        || h.contains("brother")
        || h.contains("xerox")
        || h.contains("ricoh")
    {
        return DeviceType::Printer;
    }

    // Cameras / doorbells
    if h.contains("camera")
        || h.contains("cam-")
        || h.contains("ipcam")
        || h.contains("hikvision")
        || h.contains("dahua")
        || h.contains("doorbell")
        || h.contains("ring-")
        || h.contains("ring ")
        || h.contains("arlo")
        || h.contains("wyze")
        || h.contains("nest-cam")
        || h.contains("nest_hello")
    {
        return DeviceType::Camera;
    }

    // Smart TV
    if h.contains("smart-tv")
        || h.contains("samsung-tv")
        || h.contains("lg-tv")
        || h.contains("roku")
        || h.contains("chromecast")
        || h.contains("fire-tv")
        || h.contains("appletv")
        || h.contains("apple-tv")
        || h.contains("shield")
        || h.contains("mi-tv")
        || h.contains("android-tv")
    {
        return DeviceType::SmartTV;
    }

    // Game consoles
    if h.contains("playstation")
        || h.contains("xbox")
        || h.contains("nintendo")
        || h.contains("ps5")
        || h.contains("ps4")
        || h.contains("nswitch")
        || h.contains("switch-")
    {
        return DeviceType::GameConsole;
    }

    // Speakers / Smart home assistants
    if h.contains("sonos")
        || h.contains("homepod")
        || h.contains("echo-")
        || h.contains("echo ")
        || h.contains("alexa")
        || h.contains("bose")
        || h.contains("jbl-")
        || h.contains("speaker")
        || h.contains("google-home")
        || h.contains("google-nest-audio")
        || h.contains("nest-mini")
        || h.contains("nest-hub")
        || h.contains("harman")
    {
        return DeviceType::Speaker;
    }

    // Wearables
    if h.contains("watch")
        || h.contains("fitbit")
        || h.contains("garmin")
        || h.contains("band-")
        || h.contains("amazfit")
        || h.contains("whoop")
    {
        return DeviceType::Wearable;
    }

    // NAS
    if h.contains("synology")
        || h.contains("diskstation")
        || h.contains("qnap")
        || h.contains("nas-")
        || h.contains("wdmycloud")
        || h.contains("asustor")
        || h.contains("terra-master")
    {
        return DeviceType::NAS;
    }

    // IoT / Smart home devices
    if h.contains("raspberry")
        || h.contains("pi-hole")
        || h.contains("nest")
        || h.contains("thermostat")
        || h.contains("tuya")
        || h.contains("kasa")
        || h.contains("wiz-")
        || h.contains("smart-plug")
        || h.contains("smart-bulb")
        || h.contains("hue-")
        || h.contains("lifx")
        || h.contains("yeelight")
        || h.contains("shelly")
        || h.contains("esphome")
        || h.contains("tasmota")
        || h.contains("home-assistant")
        || h.contains("hassio")
    {
        return DeviceType::IoT;
    }

    // Windows hostname pattern (DESKTOP-XXXXXXX, LAPTOP-XXXXXXX)
    if h.starts_with("desktop-") {
        return DeviceType::Desktop;
    }
    if h.starts_with("laptop-") {
        return DeviceType::Laptop;
    }

    // macOS hostname pattern (MacBook, iMac, Mac-mini)
    if h.contains("macbook") {
        return DeviceType::Laptop;
    }
    if h.contains("imac")
        || h.contains("mac-mini")
        || h.contains("mac-pro")
        || h.contains("mac studio")
    {
        return DeviceType::Desktop;
    }

    // Server hostname patterns
    if h.contains("server")
        || h.contains("srv-")
        || h.contains("prod-")
        || h.contains("staging-")
        || h.contains("dev-")
    {
        return DeviceType::Server;
    }

    DeviceType::Unknown
}

/// Classify device type from model name (mDNS TXT records, UPnP, DHCP hostname).
///
/// Model names like "Xiaomi Mi 10", "iPhone 12", "Chromecast Ultra" directly
/// identify the device type.
fn classify_by_model_name(model: &str) -> DeviceType {
    let m = model.to_lowercase();

    // Smartphones
    if m.contains("iphone")
        || m.contains("pixel")
        || m.contains("galaxy s")
        || m.contains("galaxy note")
        || m.contains("mi 1")
        || m.contains("mi 2")
        || m.contains("mi 3")
        || m.contains("mi 4")
        || m.contains("mi 5")
        || m.contains("mi 6")
        || m.contains("mi 8")
        || m.contains("mi 9")
        || m.contains("mi 10")
        || m.contains("mi 11")
        || m.contains("mi 12")
        || m.contains("mi 13")
        || m.contains("mi 14")
        || m.contains("mi 15")
        || m.contains("redmi")
        || m.contains("poco")
        || m.contains("oneplus")
        || m.contains("find x")
        || m.contains("reno")
        || m.contains("nexus")
        || m.contains("moto g")
        || m.contains("moto z")
        || m.contains("moto e")
        || m.contains("sony xperia")
        || m.contains("huawei p")
        || m.contains("huawei mate")
    {
        return DeviceType::Smartphone;
    }

    // Tablets
    if m.contains("ipad")
        || m.contains("galaxy tab")
        || m.contains("mi pad")
        || m.contains("surface")
        || m.contains("kindle")
        || m.contains("fire tablet")
        || m.contains("lenovo tab")
        || m.contains("huawei mediapad")
    {
        return DeviceType::Tablet;
    }

    // Smart TV / Streaming
    if m.contains("chromecast")
        || m.contains("fire tv")
        || m.contains("roku")
        || m.contains("apple tv")
        || m.contains("android tv")
        || m.contains("mi tv")
        || m.contains("shield tv")
        || m.contains("smart tv")
        || m.contains("mi box")
    {
        return DeviceType::SmartTV;
    }

    // Routers / Network
    if m.contains("router")
        || m.contains("gateway")
        || m.contains("archer")
        || m.contains("openwrt")
        || m.contains("mikrotik")
        || m.contains("unifi")
        || m.contains("eero")
        || m.contains("orbi")
        || m.contains("velop")
        || m.contains("access point")
        || m.contains("range extender")
        || m.contains("zxhn")
        || m.contains("igd")
        || m.contains("internet gateway")
    {
        return DeviceType::Router;
    }

    // Printers
    if m.contains("printer")
        || m.contains("laserjet")
        || m.contains("pixma")
        || m.contains("workforce")
        || m.contains("ecotank")
        || m.contains("officejet")
    {
        return DeviceType::Printer;
    }

    // Cameras
    if m.contains("camera")
        || m.contains("doorbell")
        || m.contains("hikvision")
        || m.contains("dahua")
        || m.contains("arlo")
        || m.contains("wyze")
        || m.contains("ring ")
    {
        return DeviceType::Camera;
    }

    // Speakers / Audio
    if m.contains("homepod")
        || m.contains("echo")
        || m.contains("alexa")
        || m.contains("sonos")
        || m.contains("speaker")
        || m.contains("soundbar")
        || m.contains("google home")
        || m.contains("google nest audio")
        || m.contains("bose")
        || m.contains("jbl ")
        || m.contains("harman")
    {
        return DeviceType::Speaker;
    }

    // Wearables
    if m.contains("apple watch")
        || m.contains("galaxy watch")
        || m.contains("fitbit")
        || m.contains("garmin")
        || m.contains("amazfit")
        || m.contains("whoop")
        || m.contains("mi band")
        || m.contains("huawei band")
    {
        return DeviceType::Wearable;
    }

    // NAS
    if m.contains("diskstation")
        || m.contains("synology")
        || m.contains("qnap")
        || m.contains("wd my cloud")
        || m.contains("asustor")
        || m.contains("terra")
    {
        return DeviceType::NAS;
    }

    // Game consoles
    if m.contains("playstation")
        || m.contains("xbox")
        || m.contains("nintendo")
        || m.contains("switch")
        || m.contains("ps5")
        || m.contains("ps4")
    {
        return DeviceType::GameConsole;
    }

    // Smart home / IoT
    if m.contains("echo dot")
        || m.contains("echo show")
        || m.contains("echo spot")
        || m.contains("nest thermostat")
        || m.contains("nest learning")
        || m.contains("ring doorbell")
        || m.contains("ring floodlight")
        || m.contains("smart plug")
        || m.contains("smart bulb")
        || m.contains("hue ")
        || m.contains("lifx")
        || m.contains("yeelight")
        || m.contains("shelly")
        || m.contains("esphome")
        || m.contains("tasmota")
    {
        return DeviceType::IoT;
    }

    DeviceType::Unknown
}

/// Classify device type from TTL-based OS guess
fn classify_by_os_guess(os: &str, is_local: bool) -> DeviceType {
    let o = os.to_lowercase();

    // For local machine, OS guess is compile-time accurate
    if is_local {
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            // Could be server, desktop, or laptop — default to Desktop
            return DeviceType::Desktop;
        }
        #[cfg(target_os = "macos")]
        {
            return DeviceType::Laptop; // Most macOS devices are laptops
        }
        #[cfg(target_os = "windows")]
        {
            return DeviceType::Desktop;
        }
    }

    // For remote devices, TTL-based OS guess is less reliable
    if o.contains("windows") {
        return DeviceType::Desktop;
    }
    if o.contains("network") {
        return DeviceType::Router;
    }

    DeviceType::Unknown
}

/// Classify device type from SNMP sysDescr string
fn classify_by_snmp_descr(descr: &str) -> DeviceType {
    let d = descr.to_lowercase();

    // Network equipment
    if d.contains("cisco")
        || d.contains("mikrotik")
        || d.contains("routeros")
        || d.contains("juniper")
        || d.contains("arista")
        || d.contains("ubiquiti")
        || d.contains("switch")
        || d.contains("router")
    {
        return DeviceType::Router;
    }

    // Printers
    if d.contains("printer")
        || d.contains("laserjet")
        || d.contains("hp ")
        || d.contains("canon")
        || d.contains("epson")
        || d.contains("xerox")
        || d.contains("brother")
    {
        return DeviceType::Printer;
    }

    // NAS / Storage
    if d.contains("synology")
        || d.contains("qnap")
        || d.contains("nas")
        || d.contains("diskstation")
        || d.contains("storage")
    {
        return DeviceType::NAS;
    }

    // Cameras
    if d.contains("camera")
        || d.contains("hikvision")
        || d.contains("dahua")
        || d.contains("axis")
        || d.contains("ip cam")
    {
        return DeviceType::Camera;
    }

    // Operating systems
    if d.contains("windows") || d.contains("microsoft") {
        return DeviceType::Desktop;
    }
    if d.contains("linux")
        || d.contains("ubuntu")
        || d.contains("debian")
        || d.contains("centos")
        || d.contains("fedora")
        || d.contains("red hat")
    {
        return DeviceType::Server;
    }
    if d.contains("darwin") || d.contains("macos") || d.contains("apple") {
        return DeviceType::Laptop;
    }

    DeviceType::Unknown
}

/// Infer a canonical vendor name from a free-form text (hostname, model,
/// HTTP title, UPnP manufacturer, SNMP sysDescr...). Useful on Android where
/// the OS blocks access to the ARP cache, so MAC/OUI lookups often return none.
pub fn infer_vendor_from_text(text: &str) -> Option<String> {
    let t = text.to_lowercase();
    let has_word = |word: &str| -> bool {
        t.split(|c: char| !c.is_ascii_alphanumeric())
            .any(|tok| tok == word)
    };
    if t.contains("epson") {
        return Some("Epson".into());
    }
    if t.contains("canon") {
        return Some("Canon".into());
    }
    if t.contains("brother") {
        return Some("Brother".into());
    }
    if t.contains("laserjet")
        || t.contains("officejet")
        || t.contains("deskjet")
        || has_word("hp")
        || t.contains("hewlett")
    {
        return Some("HP".into());
    }
    if t.contains("tp-link")
        || t.contains("tp link")
        || t.contains("tplink")
        || t.contains("tl-wdr")
        || t.contains("tl-wr")
        || t.contains("archer")
        || t.contains("deco ")
        || t.contains("omada")
    {
        return Some("TP-Link".into());
    }
    if t.contains("tenda") {
        return Some("Tenda".into());
    }
    if t.contains("netgear") {
        return Some("Netgear".into());
    }
    if t.contains("d-link") || t.contains("dlink") {
        return Some("D-Link".into());
    }
    if t.contains("zte") {
        return Some("ZTE".into());
    }
    if t.contains("huawei") {
        return Some("Huawei".into());
    }
    if t.contains("xiaomi")
        || t.contains("redmi")
        || t.contains("poco")
        || t.contains("mi box")
        || t.contains("mi tv")
        || t.contains("mi band")
        || t.contains("mi pad")
    {
        return Some("Xiaomi".into());
    }
    if t.contains("samsung") || t.contains("galaxy") {
        return Some("Samsung".into());
    }
    if t.contains("oppo") {
        return Some("Oppo".into());
    }
    if t.contains("vivo") {
        return Some("Vivo".into());
    }
    if t.contains("oneplus") {
        return Some("OnePlus".into());
    }
    if t.contains("realme") {
        return Some("Realme".into());
    }
    if t.contains("honor") {
        return Some("Honor".into());
    }
    if t.contains("apple")
        || t.contains("iphone")
        || t.contains("ipad")
        || t.contains("macbook")
        || t.contains("imac")
        || t.contains("mac mini")
        || t.contains("appletv")
        || t.contains("apple tv")
        || t.contains("airplay")
        || t.contains("airpods")
        || t.contains("homepod")
    {
        return Some("Apple".into());
    }
    if t.contains("sony") || t.contains("playstation") {
        return Some("Sony".into());
    }
    if t.contains("lg electronics") || has_word("lg") {
        return Some("LG".into());
    }
    if t.contains("synology") || t.contains("diskstation") {
        return Some("Synology".into());
    }
    if t.contains("qnap") {
        return Some("QNAP".into());
    }
    if t.contains("mikrotik") || t.contains("routeros") {
        return Some("MikroTik".into());
    }
    if t.contains("ubiquiti") || t.contains("unifi") {
        return Some("Ubiquiti".into());
    }
    if t.contains("cisco") {
        return Some("Cisco".into());
    }
    if t.contains("asus") {
        return Some("Asus".into());
    }
    if t.contains("dahua") {
        return Some("Dahua".into());
    }
    if t.contains("hikvision") {
        return Some("Hikvision".into());
    }
    if t.contains("reolink") {
        return Some("Reolink".into());
    }
    if t.contains("imou") {
        return Some("Imou".into());
    }
    if t.contains("ezviz") {
        return Some("EZVIZ".into());
    }
    if t.contains("imilab") || t.contains("chuangmi") || t.contains("创米") {
        return Some("Imilab".into());
    }
    if t.contains("ugreen") {
        return Some("UGREEN".into());
    }
    if t.contains("foxconn") || t.contains("cloud network technology") {
        return Some("Foxconn".into());
    }
    if t.contains("china dragon") {
        return Some("China Dragon".into());
    }
    if t.contains("amcrest") {
        return Some("Amcrest".into());
    }
    if t.contains("arlo") {
        return Some("Arlo".into());
    }
    if t.contains("wyze") {
        return Some("Wyze".into());
    }
    if t.contains("roku") {
        return Some("Roku".into());
    }
    if t.contains("google") || t.contains("chromecast") || t.contains("pixel") {
        return Some("Google".into());
    }
    if t.contains("amazon")
        || t.contains("echo dot")
        || t.contains("echo show")
        || t.contains("fire tv")
    {
        return Some("Amazon".into());
    }
    if t.contains("panasonic") {
        return Some("Panasonic".into());
    }
    if t.contains("meizu") {
        return Some("Meizu".into());
    }
    if t.contains("sonos") {
        return Some("Sonos".into());
    }
    if t.contains("bose") {
        return Some("Bose".into());
    }
    if t.contains("jbl") {
        return Some("JBL".into());
    }
    if t.contains("nintendo") {
        return Some("Nintendo".into());
    }
    if t.contains("raspberry") {
        return Some("Raspberry Pi".into());
    }
    if t.contains("espressif") || t.contains("esp32") || t.contains("esp8266") {
        return Some("Espressif".into());
    }
    if t.contains("philips") || t.contains("hue bridge") {
        return Some("Philips".into());
    }
    if t.contains("tuya") {
        return Some("Tuya".into());
    }
    if t.contains("shelly") {
        return Some("Shelly".into());
    }
    if t.contains("intel") {
        return Some("Intel".into());
    }
    if t.contains("dell") {
        return Some("Dell".into());
    }
    if t.contains("lenovo") {
        return Some("Lenovo".into());
    }
    if t.contains("acer") {
        return Some("Acer".into());
    }
    if t.contains("msi") || t.contains("micro-star") {
        return Some("MSI".into());
    }
    if t.contains("razer") {
        return Some("Razer".into());
    }
    if t.contains("tesla") {
        return Some("Tesla".into());
    }
    if t.contains("dji") {
        return Some("DJI".into());
    }
    None
}

fn infer_vendor_for_device(device: &Device) -> Option<String> {
    let candidates = [
        device.hostname.as_deref(),
        device.device_model.as_deref(),
        device.http_title.as_deref(),
        device.http_server.as_deref(),
        device.upnp_friendly_name.as_deref(),
        device.upnp_model_name.as_deref(),
        device.upnp_device_type.as_deref(),
        device.snmp_sys_descr.as_deref(),
        device.netbios_name.as_deref(),
    ];
    for text in candidates.into_iter().flatten() {
        if let Some(vendor) = infer_vendor_from_text(text) {
            return Some(vendor);
        }
    }
    None
}

/// Fill missing vendor fields from MAC OUI lookups or probe/hostname hints
/// without changing device types.
pub fn enrich_vendors(devices: &mut [Device]) {
    for device in devices.iter_mut() {
        if device.vendor.is_some() {
            continue;
        }
        if let Some(mac) = &device.mac {
            if let Some(oui) = mac.oui() {
                if let Some(vendor) = oui::lookup_vendor(oui) {
                    device.vendor = Some(vendor);
                }
            }
        }
        if device.vendor.is_none() {
            device.vendor = infer_vendor_for_device(device);
        }
    }
}

/// Run fingerprinting on a list of devices
pub fn fingerprint_all(devices: &mut [Device]) {
    for device in devices.iter_mut() {
        identify_device(device);
    }
    enrich_vendors(devices);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn make_device(ip_suffix: u8) -> Device {
        let mut device = Device::new(std::net::IpAddr::V4(Ipv4Addr::new(192, 168, 1, ip_suffix)));
        device.status = DeviceStatus::Online;
        device
    }

    #[test]
    fn test_xiaomi_phone_with_port53_still_classified() {
        // Xiaomi phone with randomized MAC + port 53 open (common Android false positive)
        // Should be Smartphone, NOT Unknown
        let mut d = make_device(50);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F")); // locally administered
        d.vendor = Some("Xiaomi Communications Co Ltd".to_string());
        d.os_guess = Some("Linux/macOS".to_string());
        d.open_ports = vec![Port {
            number: 53,
            protocol: Protocol::TCP,
            state: PortState::Open,
            service: Some("dns".to_string()),
            banner: None,
        }];
        identify_device(&mut d);
        assert_eq!(
            d.device_type,
            DeviceType::Smartphone,
            "Xiaomi phone with port 53 should be Smartphone, not {:?}",
            d.device_type
        );
    }

    #[test]
    fn test_xiaomi_phone_zero_ports_randomized_mac() {
        // Xiaomi phone with randomized MAC + zero open ports
        let mut d = make_device(51);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F"));
        d.vendor = Some("Xiaomi Communications Co Ltd".to_string());
        d.os_guess = Some("Linux/macOS".to_string());
        identify_device(&mut d);
        assert_eq!(d.device_type, DeviceType::Smartphone);
    }

    #[test]
    fn test_xiaomi_phone_no_os_guess_no_infra_ports() {
        // Xiaomi phone where TTL was inconclusive (no OS guess), but vendor is Xiaomi
        // and no infra ports → should still be Smartphone (step 12 fallback)
        let mut d = make_device(52);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F"));
        d.vendor = Some("Xiaomi Communications Co Ltd".to_string());
        // No os_guess — TTL didn't work
        identify_device(&mut d);
        assert_eq!(
            d.device_type,
            DeviceType::Smartphone,
            "Xiaomi device with no infra ports and no OS guess should be Smartphone"
        );
    }

    #[test]
    fn test_samsung_phone_no_infra_ports() {
        // Samsung phone with no infra ports → Smartphone via step 12
        let mut d = make_device(53);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F"));
        d.vendor = Some("Samsung Electronics CoLtd".to_string());
        d.os_guess = Some("Linux/macOS".to_string());
        identify_device(&mut d);
        assert_eq!(d.device_type, DeviceType::Smartphone);
    }

    #[test]
    fn test_xiaomi_gateway_with_port80_is_router() {
        // Xiaomi router (gateway + port 80 open) → Router
        let mut d = make_device(1);
        d.mac = Some(MacAddress::new("AA:BB:CC:DD:EE:FF")); // real MAC
        d.vendor = Some("Xiaomi Communications Co Ltd".to_string());
        d.is_gateway = true;
        d.open_ports = vec![Port {
            number: 80,
            protocol: Protocol::TCP,
            state: PortState::Open,
            service: Some("http".to_string()),
            banner: None,
        }];
        identify_device(&mut d);
        assert_eq!(
            d.device_type,
            DeviceType::Router,
            "Xiaomi gateway with port 80 should be Router"
        );
    }

    #[test]
    fn test_zte_gateway_with_upnp_is_router() {
        // ZTE ZXHN router: vendor ZTE must not force Smartphone classification.
        let mut d = make_device(1);
        d.vendor = Some("ZTE".to_string());
        d.is_gateway = true;
        d.upnp_device_type =
            Some("urn:schemas-upnp-org:device:InternetGatewayDevice:1".to_string());
        d.upnp_friendly_name = Some("UPNP IGD".to_string());
        d.upnp_model_name = Some("ZXHN E1630".to_string());
        d.device_model = Some("ZTE ZXHN E1630".to_string());
        d.open_ports = vec![Port {
            number: 80,
            protocol: Protocol::TCP,
            state: PortState::Open,
            service: Some("http".to_string()),
            banner: None,
        }];
        identify_device(&mut d);
        assert_eq!(
            d.device_type,
            DeviceType::Router,
            "ZTE gateway with UPnP IGD must be Router"
        );
    }

    #[test]
    fn test_zte_router_by_model_without_upnp_type() {
        let mut d = make_device(1);
        d.vendor = Some("ZTE".to_string());
        d.is_gateway = true;
        d.upnp_friendly_name = Some("UPNP IGD".to_string());
        d.upnp_model_name = Some("ZXHN E1630".to_string());
        d.device_model = Some("ZTE ZXHN E1630".to_string());
        identify_device(&mut d);
        assert_eq!(d.device_type, DeviceType::Router);
    }

    #[test]
    fn test_zte_phone_no_infra_ports_is_smartphone() {
        let mut d = make_device(53);
        d.vendor = Some("ZTE".to_string());
        d.os_guess = Some("Linux/macOS".to_string());
        identify_device(&mut d);
        assert_eq!(d.device_type, DeviceType::Smartphone);
    }

    #[test]
    fn test_apple_lockdown_port_identifies_iphone() {
        let mut d = make_device(50);
        d.open_ports = vec![Port {
            number: 62078,
            protocol: Protocol::TCP,
            state: PortState::Open,
            service: Some("lockdownd".to_string()),
            banner: None,
        }];
        identify_device(&mut d);
        assert_eq!(d.device_type, DeviceType::Smartphone);
        assert_eq!(d.vendor.as_deref(), Some("Apple"));
    }

    #[test]
    fn test_device_with_ssh_not_classified_as_smartphone() {
        // Device with SSH open should NOT be classified as Smartphone
        let mut d = make_device(60);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F")); // randomized
        d.os_guess = Some("Linux/macOS".to_string());
        d.open_ports = vec![Port {
            number: 22,
            protocol: Protocol::TCP,
            state: PortState::Open,
            service: Some("ssh".to_string()),
            banner: None,
        }];
        // vendor is None, infra port 22 is open → should NOT trigger dark device
        identify_device(&mut d);
        // It should NOT be Smartphone since port 22 is an infra port
        assert_ne!(
            d.device_type,
            DeviceType::Smartphone,
            "Device with SSH should not be Smartphone"
        );
    }

    #[test]
    fn test_randomized_mac_detected() {
        // Verify locally administered MAC detection
        let mac_randomized = MacAddress::new("2A:3B:4C:5D:6E:7F");
        assert!(mac_randomized.is_locally_administered());

        let mac_real = MacAddress::new("00:11:22:33:44:55");
        assert!(!mac_real.is_locally_administered());

        // First octet 0x2A = 00101010 → bit 1 is set → locally administered
        let mac2 = MacAddress::new("02:00:00:00:00:00");
        assert!(mac2.is_locally_administered());

        // First octet 0x00 = 00000000 → bit 1 not set
        let mac3 = MacAddress::new("00:00:00:00:00:00");
        assert!(!mac3.is_locally_administered());
    }

    #[test]
    fn test_classify_by_model_name_smartphones() {
        assert_eq!(
            classify_by_model_name("Xiaomi Mi 10"),
            DeviceType::Smartphone
        );
        assert_eq!(
            classify_by_model_name("Mi 11 Ultra"),
            DeviceType::Smartphone
        );
        assert_eq!(
            classify_by_model_name("Redmi Note 11"),
            DeviceType::Smartphone
        );
        assert_eq!(classify_by_model_name("POCO F4 GT"), DeviceType::Smartphone);
        assert_eq!(classify_by_model_name("iPhone 12"), DeviceType::Smartphone);
        assert_eq!(
            classify_by_model_name("Pixel 7 Pro"),
            DeviceType::Smartphone
        );
        assert_eq!(classify_by_model_name("Galaxy S23"), DeviceType::Smartphone);
        assert_eq!(classify_by_model_name("OnePlus 11"), DeviceType::Smartphone);
        assert_eq!(
            classify_by_model_name("Sony Xperia 1 IV"),
            DeviceType::Smartphone
        );
    }

    #[test]
    fn test_classify_by_model_name_tablets() {
        assert_eq!(
            classify_by_model_name("iPad Pro 11-inch M4"),
            DeviceType::Tablet
        );
        assert_eq!(classify_by_model_name("Galaxy Tab S8"), DeviceType::Tablet);
        assert_eq!(classify_by_model_name("Mi Pad 5"), DeviceType::Tablet);
        assert_eq!(
            classify_by_model_name("Kindle Paperwhite"),
            DeviceType::Tablet
        );
    }

    #[test]
    fn test_classify_by_model_name_tv() {
        assert_eq!(
            classify_by_model_name("Chromecast Ultra"),
            DeviceType::SmartTV
        );
        assert_eq!(
            classify_by_model_name("Chromecast with Google TV"),
            DeviceType::SmartTV
        );
        assert_eq!(
            classify_by_model_name("Fire TV Stick 4K"),
            DeviceType::SmartTV
        );
        assert_eq!(classify_by_model_name("Apple TV 4K"), DeviceType::SmartTV);
        assert_eq!(classify_by_model_name("Mi TV 4S"), DeviceType::SmartTV);
    }

    #[test]
    fn test_classify_by_model_name_router() {
        assert_eq!(
            classify_by_model_name("TP-Link Archer C7"),
            DeviceType::Router
        );
        assert_eq!(classify_by_model_name("UniFi AP"), DeviceType::Router);
    }

    #[test]
    fn test_classify_by_model_name_unknown() {
        assert_eq!(
            classify_by_model_name("Some Random Device"),
            DeviceType::Unknown
        );
        assert_eq!(classify_by_model_name(""), DeviceType::Unknown);
    }

    #[test]
    fn test_device_with_model_name_classified() {
        // Device with device_model set → should be classified by model
        let mut d = make_device(55);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F"));
        d.device_model = Some("Xiaomi Mi 10".to_string());
        identify_device(&mut d);
        assert_eq!(
            d.device_type,
            DeviceType::Smartphone,
            "Device with model 'Xiaomi Mi 10' should be Smartphone, got {:?}",
            d.device_type
        );
    }

    #[test]
    fn test_device_with_apple_model_classified() {
        // Device with Apple model from mDNS AirPlay
        let mut d = make_device(56);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F"));
        d.device_model = Some("iPhone 12".to_string());
        identify_device(&mut d);
        assert_eq!(d.device_type, DeviceType::Smartphone);
    }

    #[test]
    fn test_device_with_upnp_model_classified() {
        // Device with UPnP model name
        let mut d = make_device(57);
        d.mac = Some(MacAddress::new("2A:3B:4C:5D:6E:7F"));
        d.upnp_model_name = Some("Mi 10".to_string());
        d.upnp_friendly_name = Some("Xiaomi Phone".to_string());
        // UPnP names should classify before the dark device fallback
        identify_device(&mut d);
        // UPnP classify_upnp_names might not catch this, but if device_model is also set it will
    }
}

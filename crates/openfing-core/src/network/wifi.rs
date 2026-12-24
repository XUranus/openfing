//! WiFi network scanning and channel analysis.
//!
//! On Linux: uses `iw` to scan for nearby WiFi networks.
//! On Android: uses WifiManager API via JNI.

use serde::{Deserialize, Serialize};
use tracing::info;

/// A detected WiFi network
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiNetwork {
    pub ssid: String,
    pub bssid: String,
    pub signal_dbm: i32,
    pub channel: u32,
    pub frequency_mhz: u32,
    pub encryption: String,
    pub is_connected: bool,
}

/// Channel congestion analysis
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelInfo {
    pub channel: u32,
    pub band: String,
    pub ap_count: u32,
    pub congestion: String,
}

/// WiFi analysis report
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WifiAnalysis {
    pub networks: Vec<WifiNetwork>,
    pub channels: Vec<ChannelInfo>,
    pub recommended_2ghz: u32,
    pub recommended_5ghz: u32,
    pub connected_ssid: Option<String>,
    pub connected_channel: Option<u32>,
    pub connected_signal: Option<i32>,
}

// ──────────────────────── Android (JNI) ────────────────────────

#[cfg(target_os = "android")]
mod android_wifi {
    use super::*;
    use jni::objects::{JObject, JValue};
    use jni::{AttachGuard, JavaVM};

    /// Get the JavaVM pointer that Tauri/Wry stored during JNI_OnLoad.
    ///
    /// Tauri's WryActivity stores the VM in a static field accessible via
    /// `JNI_OnLoad`. We retrieve it by calling `GetCreatedJavaVMs` through
    /// the `jni` crate's helper.
    fn get_java_vm() -> anyhow::Result<JavaVM> {
        // Tauri's WryActivity registers the VM on load. Get it from the OS.
        let vm = unsafe {
            // jni::JavaVM::from_raw works because Tauri already called
            // JavaVM::new() during JNI_OnLoad.
            // We use the ndk crate's approach: get the VM pointer from the
            // system via `android_sys::get_java_vm()`.
            // Simpler: call libc dlsym to get the cached pointer.
            get_jvm_from_activity()?
        };
        Ok(vm)
    }

    /// Retrieve the JavaVM by calling through JNI's `GetCreatedJavaVMs`
    /// which returns the VM that Tauri already created.
    ///
    /// Uses RTLD_DEFAULT to search all already-loaded libraries (libart.so
    /// is already mapped by the system's zygote process — no need to dlopen).
    unsafe fn get_jvm_from_activity() -> anyhow::Result<JavaVM> {
        type GetCreatedJavaVMsFn = unsafe extern "C" fn(
            *mut *mut jni::sys::JavaVM,
            jni::sys::jsize,
            *mut jni::sys::jsize,
        ) -> jni::sys::jint;

        let sym = libc::dlsym(
            libc::RTLD_DEFAULT,
            b"JNI_GetCreatedJavaVMs\0".as_ptr().cast(),
        );
        if sym.is_null() {
            let err = std::ffi::CStr::from_ptr(libc::dlerror())
                .to_string_lossy()
                .into_owned();
            anyhow::bail!("JNI_GetCreatedJavaVMs not found via RTLD_DEFAULT: {}", err);
        }
        let get_created_vms: GetCreatedJavaVMsFn = std::mem::transmute(sym);

        let mut vm_ptr: *mut jni::sys::JavaVM = std::ptr::null_mut();
        let mut count: jni::sys::jsize = 0;
        let status = get_created_vms(&mut vm_ptr, 1, &mut count);
        if status != 0 || vm_ptr.is_null() {
            anyhow::bail!("No JavaVM found (status={}, count={})", status, count);
        }

        Ok(JavaVM::from_raw(vm_ptr)
            .map_err(|e| anyhow::anyhow!("JavaVM::from_raw failed: {}", e))?)
    }

    /// Call Kotlin's WifiHelper.scan(context) and parse the JSON result.
    pub fn scan_wifi_android() -> anyhow::Result<Vec<WifiNetwork>> {
        let vm = get_java_vm()?;
        let mut env: AttachGuard = vm.attach_current_thread()?;

        // Get the MainActivity instance: MainActivity.getInstance()
        let activity_class = env.find_class("com/openfing/desktop/MainActivity")?;
        let activity_obj = env
            .call_static_method(
                activity_class,
                "getInstance",
                "()Lcom/openfing/desktop/MainActivity;",
                &[],
            )?
            .l()?;
        if activity_obj.is_null() {
            anyhow::bail!("WryActivity instance is null");
        }

        // Call WifiHelper.scan(context) — context is the Activity (extends Context)
        let wifi_class = env.find_class("com/openfing/desktop/WifiHelper")?;
        let result_obj = env
            .call_static_method(
                wifi_class,
                "scan",
                "(Landroid/content/Context;)Ljava/lang/String;",
                &[JValue::Object(&activity_obj)],
            )?
            .l()?;

        let result_jstring = jni::objects::JString::from(result_obj);
        let result_str: String = env.get_string(&result_jstring)?.into();

        // Parse JSON: {"networks": [...], "error": "..."}
        let parsed: serde_json::Value = serde_json::from_str(&result_str)
            .map_err(|e| anyhow::anyhow!("Failed to parse WiFi JSON: {}", e))?;

        // Check for error from Kotlin side
        if let Some(err) = parsed["error"].as_str() {
            if !err.is_empty() {
                anyhow::bail!("{}", err);
            }
        }

        let empty = vec![];
        let nets = parsed["networks"].as_array().unwrap_or(&empty);
        let mut networks = Vec::new();
        for net in nets {
            networks.push(WifiNetwork {
                ssid: net["ssid"].as_str().unwrap_or("").to_string(),
                bssid: net["bssid"].as_str().unwrap_or("").to_string(),
                signal_dbm: net["signal_dbm"].as_i64().unwrap_or(-100) as i32,
                channel: net["channel"].as_u64().unwrap_or(0) as u32,
                frequency_mhz: net["frequency_mhz"].as_u64().unwrap_or(0) as u32,
                encryption: net["encryption"].as_str().unwrap_or("Unknown").to_string(),
                is_connected: net["is_connected"].as_bool().unwrap_or(false),
            });
        }
        info!("Android WiFi scan found {} networks", networks.len());
        Ok(networks)
    }
}

// ──────────────────────── Linux (iw) ────────────────────────

#[cfg(target_os = "linux")]
mod linux_wifi {
    use super::*;
    use std::process::Command;

    pub fn scan_wifi_linux(interface: &str) -> anyhow::Result<Vec<WifiNetwork>> {
        let iw_result = Command::new("iw").args(["dev", interface, "scan"]).output();
        match iw_result {
            Ok(output) if output.status.success() => {
                let stdout = String::from_utf8_lossy(&output.stdout);
                let networks = parse_iw_scan(&stdout);
                info!("WiFi scan found {} networks via iw", networks.len());
                Ok(networks)
            }
            Ok(output) => {
                let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
                // Fall back to NetworkManager if iw is not usable (often missing
                // CAP_NET_ADMIN or the iw package is not installed).
                if let Some(networks) = scan_wifi_nmcli() {
                    info!("WiFi scan found {} networks via nmcli", networks.len());
                    return Ok(networks);
                }
                anyhow::bail!(
                    "WiFi scan failed: {}. Install `iw` and grant CAP_NET_ADMIN, or make sure NetworkManager (`nmcli`) is available.",
                    if stderr.is_empty() { "unknown iw error" } else { &stderr }
                );
            }
            Err(e) => {
                if let Some(networks) = scan_wifi_nmcli() {
                    info!("WiFi scan found {} networks via nmcli", networks.len());
                    return Ok(networks);
                }
                anyhow::bail!(
                    "WiFi scanning requires `iw` ({e}) or NetworkManager (`nmcli`). Install one of them and try again."
                );
            }
        }
    }

    pub fn get_connected_info_linux(interface: &str) -> Option<WifiNetwork> {
        if let Ok(output) = Command::new("iw").args(["dev", interface, "link"]).output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                if let Some(info) = parse_iw_link(&stdout) {
                    return Some(info);
                }
            }
        }
        scan_wifi_nmcli().and_then(|nets| nets.into_iter().find(|n| n.is_connected))
    }

    pub fn find_wifi_interface_linux() -> Option<String> {
        if let Ok(output) = Command::new("iw").args(["dev"]).output() {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    let trimmed = line.trim();
                    if trimmed.starts_with("Interface") {
                        return trimmed.split_whitespace().nth(1).map(|s| s.to_string());
                    }
                }
            }
        }
        // Fallback: ask NetworkManager for a wifi device.
        let output = Command::new("nmcli")
            .args(["-t", "-f", "DEVICE,TYPE", "dev"])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        for line in stdout.lines() {
            let (dev, kind) = line.split_once(':')?;
            if kind == "wifi" {
                return Some(dev.to_string());
            }
        }
        None
    }

    fn split_nmcli_fields(line: &str) -> Vec<String> {
        let mut fields = Vec::new();
        let mut current = String::new();
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                ':' => fields.push(std::mem::take(&mut current)),
                _ => current.push(c),
            }
        }
        fields.push(current);
        fields
    }

    fn scan_wifi_nmcli() -> Option<Vec<WifiNetwork>> {
        let output = Command::new("nmcli")
            .args([
                "-t",
                "-f",
                "IN-USE,SSID,BSSID,CHAN,FREQ,SIGNAL,SECURITY",
                "dev",
                "wifi",
                "list",
            ])
            .output()
            .ok()?;
        if !output.status.success() {
            return None;
        }
        let stdout = String::from_utf8_lossy(&output.stdout);
        let mut networks = Vec::new();
        for line in stdout.lines() {
            let fields = split_nmcli_fields(line);
            if fields.len() < 7 {
                continue;
            }
            let in_use = fields[0].trim() == "*";
            let ssid = fields[1].clone();
            let bssid = fields[2].to_lowercase();
            let channel = fields[3]
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            let frequency_mhz = fields[4]
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            let signal_pct = fields[5].parse::<i32>().unwrap_or(0).clamp(0, 100);
            let signal_dbm = -100 + signal_pct / 2;
            let security = fields[6].trim();
            let encryption = if security.is_empty() || security == "--" {
                "Open".to_string()
            } else if security.contains("WPA3") {
                if security.contains("WPA2") {
                    "WPA2/WPA3".to_string()
                } else {
                    "WPA3".to_string()
                }
            } else if security.contains("WPA2") {
                "WPA2".to_string()
            } else if security.contains("WPA") {
                "WPA".to_string()
            } else if security.contains("WEP") {
                "WEP".to_string()
            } else {
                security.to_string()
            };
            networks.push(WifiNetwork {
                ssid,
                bssid,
                signal_dbm,
                channel,
                frequency_mhz,
                encryption,
                is_connected: in_use,
            });
        }
        if networks.is_empty() {
            None
        } else {
            Some(networks)
        }
    }

    fn parse_iw_scan(output: &str) -> Vec<WifiNetwork> {
        let mut networks = Vec::new();
        let mut current_bssid = String::new();
        let mut current_freq: u32 = 0;
        let mut current_signal: i32 = -100;
        let mut current_ssid = String::new();
        let mut current_encryption = String::new();
        let mut in_bss = false;

        for line in output.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("BSS ") {
                if in_bss && !current_bssid.is_empty() {
                    networks.push(WifiNetwork {
                        ssid: current_ssid.clone(),
                        bssid: current_bssid.clone(),
                        signal_dbm: current_signal,
                        channel: freq_to_channel(current_freq),
                        frequency_mhz: current_freq,
                        encryption: current_encryption.clone(),
                        is_connected: false,
                    });
                }
                if let Some(mac) = trimmed.split_whitespace().nth(1) {
                    current_bssid = mac.trim_end_matches(',').to_string();
                }
                current_freq = 0;
                current_signal = -100;
                current_ssid.clear();
                current_encryption.clear();
                in_bss = true;
            } else if trimmed.starts_with("freq:") {
                if let Some(f) = trimmed.split(':').nth(1) {
                    current_freq = f.trim().parse().unwrap_or(0);
                }
            } else if trimmed.starts_with("signal:") {
                let parts: Vec<&str> = trimmed.split(':').collect();
                if parts.len() >= 2 {
                    let val = parts[1].split_whitespace().next().unwrap_or("-100");
                    current_signal = val.parse::<f64>().unwrap_or(-100.0) as i32;
                }
            } else if trimmed.starts_with("SSID:") {
                current_ssid = trimmed
                    .strip_prefix("SSID:")
                    .unwrap_or("")
                    .trim()
                    .to_string();
            } else if trimmed.contains("WPA") || trimmed.contains("WEP") || trimmed.contains("RSN")
            {
                if trimmed.contains("WPA3") || trimmed.contains("RSN") {
                    current_encryption = "WPA2/WPA3".to_string();
                } else if trimmed.contains("WPA2") {
                    current_encryption = "WPA2".to_string();
                } else if trimmed.contains("WPA") {
                    current_encryption = "WPA".to_string();
                } else if trimmed.contains("WEP") {
                    current_encryption = "WEP".to_string();
                }
            } else if trimmed.starts_with("capability:") && current_encryption.is_empty() {
                current_encryption = "Open".to_string();
            }
        }
        if in_bss && !current_bssid.is_empty() {
            networks.push(WifiNetwork {
                ssid: current_ssid.clone(),
                bssid: current_bssid.clone(),
                signal_dbm: current_signal,
                channel: freq_to_channel(current_freq),
                frequency_mhz: current_freq,
                encryption: current_encryption.clone(),
                is_connected: false,
            });
        }
        networks
    }

    fn parse_iw_link(output: &str) -> Option<WifiNetwork> {
        let mut ssid = String::new();
        let mut bssid = String::new();
        let mut signal: i32 = -100;
        let mut freq: u32 = 0;
        for line in output.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("SSID:") {
                ssid = trimmed
                    .strip_prefix("SSID:")
                    .unwrap_or("")
                    .trim()
                    .to_string();
            } else if trimmed.starts_with("Connected to") {
                if let Some(mac) = trimmed.split_whitespace().nth(2) {
                    bssid = mac.to_string();
                }
            } else if trimmed.starts_with("signal:") {
                let parts: Vec<&str> = trimmed.split(':').collect();
                if parts.len() >= 2 {
                    let val = parts[1].split_whitespace().next().unwrap_or("-100");
                    signal = val.parse::<f64>().unwrap_or(-100.0) as i32;
                }
            } else if trimmed.starts_with("freq:") {
                if let Some(f) = trimmed.split(':').nth(1) {
                    freq = f.trim().parse().unwrap_or(0);
                }
            }
        }
        if ssid.is_empty() && bssid.is_empty() {
            return None;
        }
        Some(WifiNetwork {
            ssid,
            bssid,
            signal_dbm: signal,
            channel: freq_to_channel(freq),
            frequency_mhz: freq,
            encryption: String::new(),
            is_connected: true,
        })
    }
}

// ──────────────────────── Public API ────────────────────────

pub fn scan_wifi(interface: &str) -> anyhow::Result<Vec<WifiNetwork>> {
    #[cfg(target_os = "android")]
    {
        let _ = interface; // unused on Android
        android_wifi::scan_wifi_android()
    }
    #[cfg(target_os = "linux")]
    {
        linux_wifi::scan_wifi_linux(interface)
    }
    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        let _ = interface;
        anyhow::bail!("WiFi scanning is only supported on Linux and Android")
    }
}

pub fn get_connected_info(interface: &str) -> Option<WifiNetwork> {
    #[cfg(target_os = "android")]
    {
        let _ = interface;
        // Android fills `is_connected` in scan results; handled by run_wifi_analysis.
        None
    }
    #[cfg(target_os = "linux")]
    {
        linux_wifi::get_connected_info_linux(interface)
    }
    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        let _ = interface;
        None
    }
}

pub fn analyze_channels(networks: &[WifiNetwork]) -> (Vec<ChannelInfo>, u32, u32) {
    let mut channel_counts: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    for net in networks {
        *channel_counts.entry(net.channel).or_insert(0) += 1;
    }
    let mut channels: Vec<ChannelInfo> = channel_counts
        .into_iter()
        .map(|(ch, count)| {
            let band = if ch <= 14 { "2.4GHz" } else { "5GHz" };
            let congestion = if count >= 5 {
                "High"
            } else if count >= 3 {
                "Medium"
            } else {
                "Low"
            };
            ChannelInfo {
                channel: ch,
                band: band.to_string(),
                ap_count: count,
                congestion: congestion.to_string(),
            }
        })
        .collect();
    channels.sort_by_key(|c| c.channel);
    let recommended_2ghz = channels
        .iter()
        .filter(|c| c.band == "2.4GHz")
        .min_by_key(|c| c.ap_count)
        .map(|c| c.channel)
        .unwrap_or(1);
    let recommended_5ghz = channels
        .iter()
        .filter(|c| c.band == "5GHz")
        .min_by_key(|c| c.ap_count)
        .map(|c| c.channel)
        .unwrap_or(36);
    (channels, recommended_2ghz, recommended_5ghz)
}

pub fn run_wifi_analysis(interface: &str) -> anyhow::Result<WifiAnalysis> {
    let networks = scan_wifi(interface)?;
    let (channels, rec_2ghz, rec_5ghz) = analyze_channels(&networks);
    let connected =
        get_connected_info(interface).or_else(|| networks.iter().find(|n| n.is_connected).cloned());
    Ok(WifiAnalysis {
        networks,
        channels,
        recommended_2ghz: rec_2ghz,
        recommended_5ghz: rec_5ghz,
        connected_ssid: connected.as_ref().map(|c| c.ssid.clone()),
        connected_channel: connected.as_ref().map(|c| c.channel),
        connected_signal: connected.as_ref().map(|c| c.signal_dbm),
    })
}

pub fn find_wifi_interface() -> Option<String> {
    #[cfg(target_os = "android")]
    {
        // On Android, interface name is not needed — WifiManager handles it.
        Some("wlan0".to_string())
    }
    #[cfg(target_os = "linux")]
    {
        linux_wifi::find_wifi_interface_linux()
    }
    #[cfg(not(any(target_os = "android", target_os = "linux")))]
    {
        None
    }
}

fn freq_to_channel(freq: u32) -> u32 {
    if (2412..=2484).contains(&freq) {
        if freq == 2484 {
            14
        } else {
            (freq - 2412) / 5 + 1
        }
    } else if (5170..=5825).contains(&freq) {
        (freq - 5000) / 5
    } else if (5955..=7115).contains(&freq) {
        (freq - 5955) / 5 + 1
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_freq_to_channel() {
        assert_eq!(freq_to_channel(2412), 1);
        assert_eq!(freq_to_channel(2437), 6);
        assert_eq!(freq_to_channel(2462), 11);
        assert_eq!(freq_to_channel(2484), 14);
        assert_eq!(freq_to_channel(5180), 36);
        assert_eq!(freq_to_channel(5745), 149);
    }

    #[test]
    fn test_analyze_channels() {
        let networks = vec![
            WifiNetwork {
                ssid: "A".into(),
                bssid: "aa".into(),
                signal_dbm: -50,
                channel: 1,
                frequency_mhz: 2412,
                encryption: "WPA2".into(),
                is_connected: false,
            },
            WifiNetwork {
                ssid: "B".into(),
                bssid: "bb".into(),
                signal_dbm: -60,
                channel: 1,
                frequency_mhz: 2412,
                encryption: "WPA2".into(),
                is_connected: false,
            },
            WifiNetwork {
                ssid: "C".into(),
                bssid: "cc".into(),
                signal_dbm: -55,
                channel: 6,
                frequency_mhz: 2437,
                encryption: "WPA2".into(),
                is_connected: false,
            },
            WifiNetwork {
                ssid: "D".into(),
                bssid: "dd".into(),
                signal_dbm: -70,
                channel: 11,
                frequency_mhz: 2462,
                encryption: "Open".into(),
                is_connected: false,
            },
            WifiNetwork {
                ssid: "E".into(),
                bssid: "ee".into(),
                signal_dbm: -40,
                channel: 36,
                frequency_mhz: 5180,
                encryption: "WPA3".into(),
                is_connected: false,
            },
        ];
        let (channels, rec_2, rec_5) = analyze_channels(&networks);
        assert!(channels.len() >= 3);
        assert_eq!(rec_5, 36);
        assert!(rec_2 == 6 || rec_2 == 11);
    }
}

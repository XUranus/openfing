//! Application settings management.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    pub scan_timeout_ms: u64,
    pub port_scan_concurrency: usize,
    pub auto_scan_on_start: bool,
    pub notify_new_devices: bool,
    /// Notify when a device goes offline
    #[serde(default = "default_true")]
    pub notify_device_offline: bool,
    /// Notify when a device comes back online
    #[serde(default = "default_true")]
    pub notify_device_online: bool,
    /// Notify on internet outage
    #[serde(default = "default_true")]
    pub notify_internet_down: bool,
    pub db_path: String,
    #[serde(default)]
    pub use_extended_ports: bool,
    /// Auto-scan interval in seconds (0 = disabled)
    #[serde(default)]
    pub auto_scan_interval_secs: u64,
    /// Auto-block unknown devices joining the network
    #[serde(default)]
    pub auto_block_unknown: bool,
    /// SMTP email notification config
    #[serde(default)]
    pub email_enabled: bool,
    #[serde(default)]
    pub smtp_server: String,
    #[serde(default)]
    pub smtp_port: u16,
    #[serde(default)]
    pub smtp_username: String,
    #[serde(default)]
    pub smtp_password: String,
    #[serde(default)]
    pub email_from: String,
    #[serde(default)]
    pub email_to: String,
    /// Webhook notification config
    #[serde(default)]
    pub webhook_enabled: bool,
    #[serde(default)]
    pub webhook_url: String,
    /// Per-device daily internet time limit in minutes (0 = unlimited)
    #[serde(default)]
    pub daily_time_limit_mins: u32,
    /// Log level: "trace", "debug", "info", "warn", "error"
    #[serde(default = "default_log_level")]
    pub log_level: String,
    /// Enable the REST API server
    #[serde(default)]
    pub api_enabled: bool,
    /// REST API server port
    #[serde(default = "default_api_port")]
    pub api_port: u16,
    /// REST API key (empty = no auth required)
    #[serde(default)]
    pub api_key: String,
    /// Auto speed test enabled
    #[serde(default)]
    pub auto_speed_test_enabled: bool,
    /// Auto speed test interval in hours (0 = every monitor cycle)
    #[serde(default = "default_auto_speed_test_hours")]
    pub auto_speed_test_interval_hours: u64,
}

fn default_auto_speed_test_hours() -> u64 {
    6
}

fn default_true() -> bool {
    true
}

fn default_log_level() -> String {
    "info".to_string()
}

fn default_api_port() -> u16 {
    9821
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            scan_timeout_ms: 5000,
            port_scan_concurrency: 200,
            auto_scan_on_start: false,
            notify_new_devices: true,
            notify_device_offline: true,
            notify_device_online: true,
            notify_internet_down: true,
            db_path: "openfing.db".to_string(),
            use_extended_ports: false,
            auto_scan_interval_secs: 0,
            auto_block_unknown: false,
            email_enabled: false,
            smtp_server: String::new(),
            smtp_port: 587,
            smtp_username: String::new(),
            smtp_password: String::new(),
            email_from: String::new(),
            email_to: String::new(),
            webhook_enabled: false,
            webhook_url: String::new(),
            daily_time_limit_mins: 0,
            log_level: "info".to_string(),
            api_enabled: false,
            api_port: 9821,
            api_key: String::new(),
            auto_speed_test_enabled: false,
            auto_speed_test_interval_hours: 6,
        }
    }
}

/// Get the settings file path from a config directory
pub fn settings_path(config_dir: &Path) -> PathBuf {
    config_dir.join("settings.json")
}

/// Load settings from a config directory
pub fn load_settings(config_dir: &Path) -> AppSettings {
    let path = settings_path(config_dir);
    if !path.exists() {
        return AppSettings::default();
    }
    match std::fs::read_to_string(&path) {
        Ok(content) => match serde_json::from_str(&content) {
            Ok(settings) => settings,
            Err(e) => {
                tracing::warn!("Failed to parse settings file {}: {}. Using defaults.", path.display(), e);
                AppSettings::default()
            }
        },
        Err(e) => {
            tracing::warn!("Failed to read settings file {}: {}. Using defaults.", path.display(), e);
            AppSettings::default()
        }
    }
}

/// Save settings to a config directory
pub fn save_settings(config_dir: &Path, settings: &AppSettings) -> Result<(), String> {
    let path = settings_path(config_dir);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir: {}", e))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("Failed to serialize settings: {}", e))?;
    std::fs::write(&path, json)
        .map_err(|e| format!("Failed to write settings: {}", e))?;
    tracing::info!("Settings saved to {}", path.display());
    Ok(())
}

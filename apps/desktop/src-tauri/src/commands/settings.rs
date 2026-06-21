use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::Manager;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    pub scan_timeout_ms: u64,
    pub port_scan_concurrency: usize,
    pub auto_scan_on_start: bool,
    pub notify_new_devices: bool,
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
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            scan_timeout_ms: 5000,
            port_scan_concurrency: 200,
            auto_scan_on_start: false,
            notify_new_devices: true,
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
        }
    }
}

/// Get the settings file path (~/.config/openfing/settings.json on Linux)
fn settings_path(app: &tauri::AppHandle) -> PathBuf {
    let config_dir = app
        .path()
        .app_config_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    config_dir.join("settings.json")
}

#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> Result<AppSettings, String> {
    let path = settings_path(&app);
    if !path.exists() {
        return Ok(AppSettings::default());
    }

    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read settings: {}", e))?;

    serde_json::from_str(&content)
        .map_err(|e| format!("Failed to parse settings: {}", e))
}

#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, settings: AppSettings) -> Result<(), String> {
    let path = settings_path(&app);

    // Ensure parent directory exists
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create config dir: {}", e))?;
    }

    let json = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("Failed to serialize settings: {}", e))?;

    std::fs::write(&path, json)
        .map_err(|e| format!("Failed to write settings: {}", e))?;

    tracing::info!("Settings saved to {}", path.display());
    Ok(())
}

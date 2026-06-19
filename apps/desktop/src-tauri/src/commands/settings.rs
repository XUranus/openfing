use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String,
    pub scan_timeout_ms: u64,
    pub port_scan_concurrency: usize,
    pub auto_scan_on_start: bool,
    pub notify_new_devices: bool,
    pub db_path: String,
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
        }
    }
}

#[tauri::command]
pub fn get_settings() -> Result<AppSettings, String> {
    // TODO: Load from config file
    Ok(AppSettings::default())
}

#[tauri::command]
pub fn save_settings(settings: AppSettings) -> Result<(), String> {
    // TODO: Save to config file
    tracing::info!("Settings saved: {:?}", settings);
    Ok(())
}

use openfing_core::settings::AppSettings;
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::Manager;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::reload::Handle;
use tracing_subscriber::registry::Registry;

/// Global reload handle for dynamic log level changes.
static LOG_RELOAD_HANDLE: OnceLock<Handle<EnvFilter, Registry>> = OnceLock::new();

pub fn set_reload_handle(handle: Handle<EnvFilter, Registry>) {
    let _ = LOG_RELOAD_HANDLE.set(handle);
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

#[tauri::command]
pub fn set_log_level(level: String) -> Result<(), String> {
    let handle = LOG_RELOAD_HANDLE
        .get()
        .ok_or("Log reload handle not initialized")?;
    let filter = EnvFilter::try_new(&level)
        .map_err(|e| format!("Invalid log level '{}': {}", level, e))?;
    handle
        .modify(|layer| *layer = filter)
        .map_err(|e| format!("Failed to set log level: {}", e))?;
    tracing::info!("Log level changed to: {}", level);
    Ok(())
}

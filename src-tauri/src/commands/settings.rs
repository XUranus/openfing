use super::scan::AppState;
use openfing_core::api::ApiConfig;
use openfing_core::settings::{self, AppSettings};
use std::path::PathBuf;
use std::sync::OnceLock;
use tauri::Manager;
use tracing_subscriber::registry::Registry;
use tracing_subscriber::reload::Handle;
use tracing_subscriber::EnvFilter;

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

    let content =
        std::fs::read_to_string(&path).map_err(|e| format!("Failed to read settings: {e}"))?;

    serde_json::from_str::<AppSettings>(&content)
        .map(|s| s.sanitized())
        .map_err(|e| format!("Failed to parse settings: {e}"))
}

#[tauri::command]
pub fn save_settings(
    app: tauri::AppHandle,
    settings: AppSettings,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    let config_dir = app
        .path()
        .app_config_dir()
        .unwrap_or_else(|_| PathBuf::from("."));
    let settings = settings.clone().sanitized();
    settings::save_settings(&config_dir, &settings)?;

    // Apply log level immediately (best effort; settings file is already saved).
    let _ = apply_log_level(&settings.log_level);

    // Restart the REST API if enabled/port/key changed.
    sync_api_server(&state, &settings);

    Ok(())
}

/// Apply a log level to the reloadable tracing filter.
pub fn apply_log_level(level: &str) -> Result<(), String> {
    let handle = LOG_RELOAD_HANDLE
        .get()
        .ok_or("Log reload handle not initialized")?;
    let filter =
        EnvFilter::try_new(level).map_err(|e| format!("Invalid log level '{level}': {e}"))?;
    handle
        .modify(|layer| *layer = filter)
        .map_err(|e| format!("Failed to set log level: {e}"))?;
    Ok(())
}

/// Start (or restart) the REST API server according to settings.
pub fn sync_api_server(state: &AppState, settings: &AppSettings) {
    if let Ok(mut guard) = state.api_task.lock() {
        if let Some(handle) = guard.take() {
            handle.abort();
        }
    }

    if !settings.api_enabled {
        return;
    }

    let scanner = state.scanner.clone();
    let config = ApiConfig {
        bind: std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        port: settings.api_port,
        api_key: if settings.api_key.is_empty() {
            None
        } else {
            Some(settings.api_key.clone())
        },
        agent_id: None,
        interface: None,
    };
    let handle = tauri::async_runtime::spawn(async move {
        if let Err(e) = openfing_core::api::start_api_server(scanner, config).await {
            tracing::warn!("API server error: {}", e);
        }
    });
    if let Ok(mut guard) = state.api_task.lock() {
        *guard = Some(handle);
    }
}

#[tauri::command]
pub fn set_log_level(level: String) -> Result<(), String> {
    apply_log_level(&level)?;
    tracing::info!("Log level changed to: {}", level);
    Ok(())
}

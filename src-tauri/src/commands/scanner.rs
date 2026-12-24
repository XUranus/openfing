//! Permission elevation commands.
//!
//! The Tauri app performs network scanning directly (no separate kernel process).
//! On Linux desktop, this sets CAP_NET_RAW/CAP_NET_ADMIN via pkexec.
//! On Android, rootless scanning is used — no elevation is needed.

use super::scan::AppState;
use tauri::State;

/// Request elevated permissions for the application binary.
/// Delegates to the core platform implementation (pkexec/setcap on Linux,
/// osascript on macOS, PowerShell/UAC on Windows, no-op on Android).
#[tauri::command]
pub async fn request_elevation(
    app: tauri::AppHandle,
    _state: State<'_, AppState>,
) -> Result<openfing_core::state::ElevationResult, String> {
    #[cfg(target_os = "android")]
    {
        let _ = app;
        return Ok(openfing_core::state::ElevationResult {
            success: true,
            needs_restart: false,
        });
    }

    #[cfg(not(target_os = "android"))]
    {
        let path = std::env::current_exe()
            .map_err(|e| format!("Failed to determine app binary path: {e}"))?;
        if !path.exists() {
            return Err(format!("App binary not found at: {}", path.display()));
        }
        let path_str = path.to_string_lossy().to_string();
        let result = tokio::task::spawn_blocking(move || {
            openfing_core::state::do_request_elevation(&path_str)
        })
        .await
        .map_err(|e| format!("Elevation task failed: {e}"))??;

        // File capabilities only take effect for a newly executed process.
        // Restart once after granting so the current session gains access
        // instead of prompting again on the next permission check.
        #[cfg(target_os = "linux")]
        if result.success && result.needs_restart {
            let handle = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(600));
                handle.restart();
            });
        }
        #[cfg(not(target_os = "linux"))]
        let _ = app;

        Ok(result)
    }
}

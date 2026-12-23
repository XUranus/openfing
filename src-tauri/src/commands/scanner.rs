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
    _state: State<'_, AppState>,
) -> Result<openfing_core::state::ElevationResult, String> {
    #[cfg(target_os = "android")]
    {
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
        tokio::task::spawn_blocking(move || openfing_core::state::do_request_elevation(&path_str))
            .await
            .map_err(|e| format!("Elevation task failed: {e}"))?
    }
}

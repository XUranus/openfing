//! Permission elevation commands.
//!
//! The Tauri app performs network scanning directly (no separate kernel process).
//! On Linux desktop, this sets CAP_NET_RAW/CAP_NET_ADMIN via pkexec.
//! On Android, rootless scanning is used — no elevation is needed.

use super::scan::AppState;
use tauri::State;

/// Request elevated permissions for the application binary.
/// On Linux desktop: sets CAP_NET_RAW/CAP_NET_ADMIN via pkexec setcap.
/// On Android: returns success immediately (rootless scanning via /proc/net/arp + TCP connect).
#[tauri::command]
pub async fn request_elevation(_state: State<'_, AppState>) -> Result<openfing_core::state::ElevationResult, String> {
    // Android: no elevation needed — rootless scanning is always available
    #[cfg(target_os = "android")]
    {
        return Ok(openfing_core::state::ElevationResult { success: true, needs_restart: false });
    }

    #[cfg(not(target_os = "android"))]
    {
        // Check if we already have permissions (fast, non-blocking)
        {
            let check = unsafe { libc::socket(libc::AF_PACKET, libc::SOCK_RAW, libc::ETH_P_ALL.to_be()) };
            if check >= 0 {
                unsafe { libc::close(check); }
                return Ok(openfing_core::state::ElevationResult { success: true, needs_restart: false });
            }
        }

        let app_path = std::env::current_exe()
            .map_err(|e| format!("Failed to determine app binary path: {}", e))?;

        if !app_path.exists() {
            return Err(format!("App binary not found at: {}", app_path.display()));
        }

        let app_path_str = app_path.to_string_lossy().to_string();

        // Spawn pkexec as a child process (non-blocking)
        let mut child = std::process::Command::new("pkexec")
            .args(["setcap", "cap_net_raw,cap_net_admin+ep", &app_path_str])
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("Failed to run pkexec: {}. Is polkit installed?", e))?;

        // Poll for completion without blocking the tokio runtime
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    if status.success() {
                        let verify = std::process::Command::new("getcap")
                            .arg(&app_path_str)
                            .output();
                        match verify {
                            Ok(v) if String::from_utf8_lossy(&v.stdout).contains("cap_net_raw") => {
                                tracing::info!("Capabilities set successfully on {}", app_path_str);
                                return Ok(openfing_core::state::ElevationResult { success: true, needs_restart: true });
                            }
                            _ => {
                                return Err("setcap succeeded but verification failed. Try running manually:\n  sudo setcap cap_net_raw,cap_net_admin+ep <binary>".to_string());
                            }
                        }
                    } else {
                        let stderr = child.stderr.take().map(|s| {
                            use std::io::Read;
                            let mut buf = String::new();
                            std::io::BufReader::new(s).read_to_string(&mut buf).ok();
                            buf
                        }).unwrap_or_default();
                        let stdout = child.stdout.take().map(|s| {
                            use std::io::Read;
                            let mut buf = String::new();
                            std::io::BufReader::new(s).read_to_string(&mut buf).ok();
                            buf
                        }).unwrap_or_default();
                        let msg = if stderr.is_empty() { stdout } else { stderr };
                        if msg.contains("cancelled") || msg.contains("Not authorized") || msg.contains("dismissed") {
                            return Err("Authorization cancelled by user".to_string());
                        }
                        return Err(format!("Failed to set capabilities: {}", msg.trim()));
                    }
                }
                Ok(None) => {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
                Err(e) => {
                    return Err(format!("pkexec wait error: {}", e));
                }
            }
        }
    }
}

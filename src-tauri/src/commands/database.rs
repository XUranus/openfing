//! Database operations for history, presence tracking, device blocking, and scheduling.
//!
//! These replace the kernel HTTP endpoints that query the SQLite database for
//! past speed tests, scan history, timeline events, ISP records, presence events,
//! blocked devices, and parental control schedule rules.

use super::scan::AppState;
use openfing_core::network::blocker::parse_mac;
use openfing_core::state::{ensure_blocker, PresenceStatusEntry};
use openfing_core::storage::{
    BlockedDevice, IspRecord, PresenceEvent, ScanHistoryEntry, ScheduleRule, SpeedTestEntry,
    TimelineEvent,
};
use tauri::State;

// ── Speed Test History ──────────────────────────────────────────────────────

/// Get recent speed test results, ordered by most recent first.
#[tauri::command]
pub async fn get_speed_history(
    limit: Option<u64>,
    state: State<'_, AppState>,
) -> Result<Vec<SpeedTestEntry>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_speed_history(limit.unwrap_or(50) as usize)
        .map_err(|e| e.to_string())
}

// ── Scan History ────────────────────────────────────────────────────────────

/// Get recent scan history entries (device count, duration, timestamp).
#[tauri::command]
pub async fn get_scan_history(
    limit: Option<u64>,
    state: State<'_, AppState>,
) -> Result<Vec<ScanHistoryEntry>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_scan_history(limit.unwrap_or(50) as usize)
        .map_err(|e| e.to_string())
}

// ── Timeline Events ─────────────────────────────────────────────────────────

/// Get timeline events (new device, device offline, scan completed, etc.)
/// with pagination support.
#[tauri::command]
pub async fn get_timeline(
    limit: Option<u64>,
    offset: Option<u64>,
    state: State<'_, AppState>,
) -> Result<Vec<TimelineEvent>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_events(limit.unwrap_or(50) as usize, offset.unwrap_or(0) as usize)
        .map_err(|e| e.to_string())
}

// ── ISP History ─────────────────────────────────────────────────────────────

/// Get recent ISP benchmark records (speed, public IP, ISP name).
#[tauri::command]
pub async fn get_isp_history(
    limit: Option<u64>,
    state: State<'_, AppState>,
) -> Result<Vec<IspRecord>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_isp_history(limit.unwrap_or(50) as usize)
        .map_err(|e| e.to_string())
}

// ── Presence Tracking ───────────────────────────────────────────────────────

/// Get presence status for all known devices. Combines the latest scan results
/// with the most recent presence event for each device to determine current
/// online/offline status.
#[tauri::command]
pub async fn get_all_presence(
    state: State<'_, AppState>,
) -> Result<Vec<PresenceStatusEntry>, String> {
    let devices = state
        .scanner
        .last_results
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();

    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    let latest = db.get_latest_presence_by_device().unwrap_or_default();

    let mut entries = Vec::new();
    for device in &devices {
        let last_event = latest.get(&device.ip.to_string());

        let is_online = match last_event {
            Some(e) => e.event_type == "online",
            None => device.status == openfing_core::model::DeviceStatus::Online,
        };

        let since = last_event.map(|e| e.timestamp);

        entries.push(PresenceStatusEntry {
            ip: device.ip,
            mac: device.mac.as_ref().map(|m| m.to_string()),
            hostname: device.hostname.clone(),
            vendor: device.vendor.clone(),
            is_online,
            since,
        });
    }

    Ok(entries)
}

/// Get presence history for a specific device (online/offline transitions).
#[tauri::command]
pub async fn get_presence_history(
    ip: String,
    limit: Option<u64>,
    state: State<'_, AppState>,
) -> Result<Vec<PresenceEvent>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_presence_history(&ip, limit.unwrap_or(100) as usize)
        .map_err(|e| e.to_string())
}

// ── Device Blocking ─────────────────────────────────────────────────────────

/// Block a device by IP address (and optionally MAC). Blocked devices can be
/// enforced via ARP spoofing if the blocker is active.
#[tauri::command]
pub async fn block_device(
    ip: String,
    mac: Option<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    {
        let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
        let db = guard.as_ref().ok_or("Database not initialized")?;
        db.block_device(&ip, mac.as_deref(), "manual")
            .map_err(|e| e.to_string())?;
    }

    // Enforce the block via ARP spoofing if the blocker can be initialized
    if let Ok(ip_addr) = ip.parse::<std::net::IpAddr>() {
        if let Some(mac_str) = mac.as_deref() {
            if let Some(mac_addr) = parse_mac(mac_str) {
                if ensure_blocker(&state.scanner) {
                    if let Ok(blocker_guard) = state.scanner.blocker.lock() {
                        if let Some(ref blocker) = *blocker_guard {
                            blocker.block(ip_addr, mac_addr);
                        }
                    }
                }
            }
        }
    }

    Ok(true)
}

/// Unblock a previously blocked device.
#[tauri::command]
pub async fn unblock_device(ip: String, state: State<'_, AppState>) -> Result<bool, String> {
    {
        let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
        let db = guard.as_ref().ok_or("Database not initialized")?;
        db.unblock_device(&ip).map_err(|e| e.to_string())?;
    }

    // Remove the ARP spoofing block if the blocker is active
    if let Ok(ip_addr) = ip.parse::<std::net::IpAddr>() {
        if let Ok(blocker_guard) = state.scanner.blocker.lock() {
            if let Some(ref blocker) = *blocker_guard {
                blocker.unblock(&ip_addr);
            }
        }
    }

    Ok(true)
}

/// Get all currently blocked devices.
#[tauri::command]
pub async fn get_blocked_devices(state: State<'_, AppState>) -> Result<Vec<BlockedDevice>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_blocked_devices().map_err(|e| e.to_string())
}

// ── Device Custom Fields ──────────────────────────────────────────────────────

/// Update user-editable fields (custom name and notes) for a device.
#[tauri::command]
pub async fn update_device_custom_fields(
    ip: String,
    custom_name: Option<String>,
    notes: Option<String>,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.update_device_custom_fields(&ip, custom_name.as_deref(), notes.as_deref())
        .map_err(|e| e.to_string())?;
    Ok(true)
}

// ── Schedule Rules (Parental Controls) ──────────────────────────────────────

/// Get all parental control schedule rules.
#[tauri::command]
pub async fn get_schedule_rules(state: State<'_, AppState>) -> Result<Vec<ScheduleRule>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_schedule_rules().map_err(|e| e.to_string())
}

/// Add a new schedule rule for a device. The device will be blocked during the
/// specified hours on the given days of the week.
///
/// `block_start_hour` and `block_end_hour` are hours in 0..23.
/// `days_of_week` is a string like "Mon,Tue,Wed".
/// Returns the new rule ID.
#[tauri::command]
pub async fn add_schedule_rule(
    device_ip: String,
    block_start_hour: i64,
    block_end_hour: i64,
    days_of_week: String,
    state: State<'_, AppState>,
) -> Result<i64, String> {
    if !(0..=23).contains(&block_start_hour) || !(0..=23).contains(&block_end_hour) {
        return Err("Hours must be in 0..=23".to_string());
    }
    if block_start_hour == block_end_hour {
        return Err("Start and end hour must differ (a 24h rule is not valid)".to_string());
    }
    const VALID_DAYS: &[&str] = &["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    for day in days_of_week.split(',').map(|d| d.trim()) {
        if !day.is_empty() && !VALID_DAYS.contains(&day) {
            return Err(format!(
                "Invalid day '{}'. Expected one of: {}",
                day,
                VALID_DAYS.join(", ")
            ));
        }
    }
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.add_schedule_rule(
        &device_ip,
        block_start_hour as i32,
        block_end_hour as i32,
        &days_of_week,
    )
    .map_err(|e| e.to_string())
}

/// Remove a schedule rule by its ID.
#[tauri::command]
pub async fn remove_schedule_rule(id: i64, state: State<'_, AppState>) -> Result<bool, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.remove_schedule_rule(id).map_err(|e| e.to_string())?;
    Ok(true)
}

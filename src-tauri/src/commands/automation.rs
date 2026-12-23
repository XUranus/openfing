use super::scan::AppState;
use openfing_core::automation::{Action, AutomationRule, Condition, Trigger};
use tauri::State;

#[tauri::command]
pub async fn get_automation_rules(
    state: State<'_, AppState>,
) -> Result<Vec<AutomationRule>, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.get_automation_rules().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn add_automation_rule(
    name: String,
    trigger: Trigger,
    condition: Condition,
    action: Action,
    state: State<'_, AppState>,
) -> Result<i64, String> {
    let trigger_json = serde_json::to_string(&trigger).map_err(|e| e.to_string())?;
    let condition_json = serde_json::to_string(&condition).map_err(|e| e.to_string())?;
    let action_json = serde_json::to_string(&action).map_err(|e| e.to_string())?;
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.add_automation_rule(&name, &trigger_json, &condition_json, &action_json)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_automation_rule(
    id: i64,
    name: String,
    trigger: Trigger,
    condition: Condition,
    action: Action,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let trigger_json = serde_json::to_string(&trigger).map_err(|e| e.to_string())?;
    let condition_json = serde_json::to_string(&condition).map_err(|e| e.to_string())?;
    let action_json = serde_json::to_string(&action).map_err(|e| e.to_string())?;
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.update_automation_rule(id, &name, &trigger_json, &condition_json, &action_json)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub async fn toggle_automation_rule(
    id: i64,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.toggle_automation_rule(id, enabled)
        .map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
pub async fn remove_automation_rule(id: i64, state: State<'_, AppState>) -> Result<bool, String> {
    let guard = state.scanner.db.lock().unwrap_or_else(|e| e.into_inner());
    let db = guard.as_ref().ok_or("Database not initialized")?;
    db.remove_automation_rule(id).map_err(|e| e.to_string())?;
    Ok(true)
}

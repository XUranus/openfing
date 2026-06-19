use openfing_core::network::speed::{run_speed_test, SpeedTestResult};
use openfing_core::platform;
use serde::{Deserialize, Serialize};

#[tauri::command]
pub async fn speed_test() -> Result<SpeedTestResult, String> {
    run_speed_test().await.map_err(|e| e.to_string())
}

#[derive(Serialize, Deserialize)]
pub struct NetworkInfo {
    pub interfaces: Vec<openfing_core::model::NetworkInterface>,
    pub interface_count: usize,
}

#[tauri::command]
pub fn get_network_info() -> Result<NetworkInfo, String> {
    let interfaces = platform::get_interfaces().map_err(|e| e.to_string())?;
    let count = interfaces.len();
    Ok(NetworkInfo {
        interfaces,
        interface_count: count,
    })
}

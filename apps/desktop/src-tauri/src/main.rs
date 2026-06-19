// Prevents additional console window on Windows in release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;

use commands::{scanner, network, settings};
use tracing_subscriber;

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter("openfing=info,warn")
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(scanner::ScannerState::default())
        .invoke_handler(tauri::generate_handler![
            scanner::check_scan_permissions,
            scanner::get_interfaces,
            scanner::scan_network,
            scanner::scan_host,
            network::speed_test,
            network::get_network_info,
            settings::get_settings,
            settings::save_settings,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

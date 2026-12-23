pub mod commands;

use commands::scan::AppState;
use openfing_core::state::ScannerState;
use tauri::{Emitter, Manager};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::reload;
use tracing_subscriber::registry::Registry;
use tracing_subscriber::util::SubscriberInitExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let fmt_layer = tracing_subscriber::fmt::layer().with_target(false);
    let (filter_layer, reload_handle): (_, reload::Handle<EnvFilter, Registry>) = reload::Layer::new(filter);
    commands::settings::set_reload_handle(reload_handle);

    tracing_subscriber::registry()
        .with(filter_layer)
        .with(fmt_layer)
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_os::init())
        .plugin(tauri_plugin_shell::init())
        .invoke_handler(tauri::generate_handler![
            commands::scan::check_scan_permissions,
            commands::scanner::request_elevation,
            commands::scan::get_interfaces,
            commands::scan::scan_network,
            commands::scan::scan_host,
            commands::scan::get_scan_progress,
            commands::scan::get_monitor_events,
            commands::scan::scan_custom_ports,
            commands::scan::scan_udp_ports,
            commands::scan::discover_dhcp_leases,
            commands::network::speed_test,
            commands::network::dns_benchmark,
            commands::network::traceroute,
            commands::network::network_health_check,
            commands::network::get_network_quality_score,
            commands::network::run_isp_benchmark,
            commands::network::wake_on_lan,
            commands::network::get_network_insights,
            commands::network::scan_wifi,
            commands::network::get_wifi_channels,
            commands::network::get_device_bandwidth,
            commands::network::get_bandwidth_history,
            commands::network::get_outage_history,
            commands::network::lookup_mac_vendor,
            commands::security::get_security_findings,
            commands::security::get_router_vulns,
            commands::security::get_camera_findings,
            commands::security::get_privacy_findings,
            commands::security::get_router_security_scores,
            commands::database::get_speed_history,
            commands::database::get_scan_history,
            commands::database::get_timeline,
            commands::database::get_isp_history,
            commands::database::get_all_presence,
            commands::database::get_presence_history,
            commands::database::block_device,
            commands::database::unblock_device,
            commands::database::get_blocked_devices,
            commands::database::get_schedule_rules,
            commands::database::add_schedule_rule,
            commands::database::remove_schedule_rule,
            commands::database::update_device_custom_fields,
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::set_log_level,
            commands::automation::get_automation_rules,
            commands::automation::add_automation_rule,
            commands::automation::update_automation_rule,
            commands::automation::toggle_automation_rule,
            commands::automation::remove_automation_rule,
        ])
        .setup(|app| {
            // Use Tauri's path API (works on both desktop and Android)
            let config_dir = app
                .path()
                .app_config_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."));
            let _ = std::fs::create_dir_all(&config_dir);

            let db_path = config_dir.join("openfing.db").to_string_lossy().to_string();
            let scanner = ScannerState::new(&db_path);

            {
                let settings_dir = config_dir.clone();
                let scanner_clone = scanner.clone();
                let api_settings = openfing_core::settings::load_settings(&settings_dir);
                if api_settings.api_enabled {
                    let api_config = openfing_core::api::ApiConfig {
                        port: api_settings.api_port,
                        api_key: if api_settings.api_key.is_empty() {
                            None
                        } else {
                            Some(api_settings.api_key)
                        },
                    };
                    tokio::spawn(async move {
                        if let Err(e) =
                            openfing_core::api::start_api_server(scanner_clone, api_config).await
                        {
                            tracing::warn!("API server error: {}", e);
                        }
                    });
                }
            }

            app.manage(AppState { scanner });

            #[cfg(desktop)]
            {
                #[cfg(target_os = "macos")]
                app.set_activation_policy(tauri::ActivationPolicy::Accessory);
                let _tray = build_system_tray(app)?;
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(desktop)]
fn build_system_tray(app: &tauri::App) -> Result<tauri::tray::TrayIcon, Box<dyn std::error::Error>> {
    use tauri::menu::{MenuBuilder, MenuItemBuilder};
    use tauri::tray::TrayIconBuilder;

    let scan_item = MenuItemBuilder::with_id("scan", "Scan Devices").build(app)?;
    let show_item = MenuItemBuilder::with_id("show", "Show Window").build(app)?;
    let quit_item = MenuItemBuilder::with_id("quit", "Quit").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&scan_item)
        .item(&show_item)
        .separator()
        .item(&quit_item)
        .build()?;

    let tray = TrayIconBuilder::new()
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&menu)
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            match id {
                "scan" => {
                    let _ = app.emit("start-scan", ());
                }
                "show" => {
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .build(app)?;

    Ok(tray)
}

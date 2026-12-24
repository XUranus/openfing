pub mod commands;

use commands::scan::AppState;
use openfing_core::settings;
use openfing_core::state::ScannerState;
#[cfg(desktop)]
use tauri::Emitter;
use tauri::Manager;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::registry::Registry;
use tracing_subscriber::reload;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

/// Capture the Android JavaVM pointer when the native library is loaded.
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn JNI_OnLoad(
    vm: *mut std::ffi::c_void,
    _reserved: *mut std::ffi::c_void,
) -> i32 {
    openfing_core::network::wifi::set_android_java_vm(vm);
    0x0001_0006 // JNI_VERSION_1_6
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let fmt_layer = tracing_subscriber::fmt::layer().with_target(false);
    let (filter_layer, reload_handle): (_, reload::Handle<EnvFilter, Registry>) =
        reload::Layer::new(filter);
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
            commands::scan::get_devices,
            commands::scan::cancel_scan,
            commands::scan::scan_network,
            commands::scan::scan_host,
            commands::scan::get_scan_progress,
            commands::scan::get_monitor_events,
            commands::scan::scan_custom_ports,
            commands::scan::scan_udp_ports,
            commands::scan::discover_dhcp_leases,
            commands::network::speed_test,
            commands::network::cancel_speed_test,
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

            let app_settings = settings::load_settings(&config_dir);
            if std::env::var_os("RUST_LOG").is_none() {
                let _ = commands::settings::apply_log_level(&app_settings.log_level);
            }

            // Resolve DB path from settings (relative paths live under config_dir).
            let db_path_buf = if app_settings.db_path.trim().is_empty() {
                config_dir.join("openfing.db")
            } else {
                let configured = std::path::PathBuf::from(&app_settings.db_path);
                if configured.is_absolute() {
                    configured
                } else {
                    config_dir.join(configured)
                }
            };
            if let Some(parent) = db_path_buf.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let db_path = db_path_buf.to_string_lossy().to_string();

            let scanner = ScannerState::new_with_config_dir(&db_path, &config_dir);

            // Start the background monitor on Tauri's async runtime.
            let monitor_handle =
                tauri::async_runtime::spawn(openfing_core::monitor::run(scanner.clone()));

            let app_state = AppState {
                scanner,
                api_task: std::sync::Mutex::new(None),
                monitor_task: std::sync::Mutex::new(Some(monitor_handle)),
                speed_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            };
            app.manage(app_state);
            {
                let state_ref = app.state::<AppState>();
                commands::settings::sync_api_server(state_ref.inner(), &app_settings);
            }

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
fn build_system_tray(
    app: &tauri::App,
) -> Result<tauri::tray::TrayIcon, Box<dyn std::error::Error>> {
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

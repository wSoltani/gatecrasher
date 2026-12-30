mod commands;
mod updates;

use std::sync::Arc;

use gatecrasher_core::App;
use tauri::{Emitter, Manager};
use tauri_plugin_log::{Target, TargetKind};

/// The channel the core's events reach the window on.
const EVENT: &str = "gatecrasher";

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.set_focus();
            }
        }))
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .max_file_size(1_000_000)
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: Some(commands::LOG_NAME.into()) }),
                ])
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let core: Arc<App> = App::open(&app.path().app_data_dir()?, move |event| {
                if let Err(error) = handle.emit(EVENT, event) {
                    log::warn!("could not send an event to the window: {error}");
                }
            })?;
            app.manage(core);
            app.manage(updates::Pending::default());
            Ok(())
        })
        .invoke_handler(commands::handler())
        .run(tauri::generate_context!())
        .expect("failed to start Gatecrasher");
}

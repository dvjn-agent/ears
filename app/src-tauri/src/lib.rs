mod commands;
mod host;
mod tray;

use commands::*;
use ears_core::Engine;
use host::TauriHost;
use std::sync::Arc;
use tauri::Manager;

pub fn run() {
    // The engine exists before setup, as the state did; the host gets the app
    // handle in setup, before anything can reach the engine.
    let host = Arc::new(TauriHost::default());
    let engine = Engine::new(host.clone(), host.clone(), host.clone());

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args.get(1).map(|s| s.as_str()) == Some("toggle") {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = commands::toggle_recording(&app).await {
                        eprintln!("toggle error: {e}");
                    }
                });
            }
        }))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_notification::init())
        .manage(engine)
        .manage(host)
        .setup(|app| {
            let handle = app.handle().clone();

            app.state::<Arc<TauriHost>>().attach(handle.clone());
            app.state::<Arc<Engine>>().load();

            tray::setup_tray(&handle)?;

            if std::env::args().nth(1).as_deref() == Some("toggle") {
                let app_clone = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if let Err(e) = commands::toggle_recording(&app_clone).await {
                        eprintln!("auto-toggle error: {e}");
                    }
                });
            }

            if let Some(window) = app.get_webview_window("main") {
                let _ = window.hide();

                let win = window.clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win.hide();
                    }
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            check_provider,
            copy_text,
            list_input_devices,
            switch_mic,
            get_status,
            get_history,
            remove_history_item,
            clear_history,
            cmd_toggle_recording,
        ])
        .run(tauri::generate_context!())
        .expect("error running ears");
}

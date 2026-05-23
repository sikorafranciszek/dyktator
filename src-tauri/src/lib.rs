mod audio;
mod commands;
mod hotkey;
mod injection;
mod postprocess;
mod store;
mod tray;
mod whisper;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

    // Plugins
    builder = builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_shell::init());

    builder
        .setup(|app| {
            // Logging — file rolling daily into %APPDATA%/Dyktator/logs/
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Hide the overlay window on startup; tray manages visibility of main window later.
            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.hide();
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::recording::start_recording,
            commands::recording::stop_recording,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dyktator");
}

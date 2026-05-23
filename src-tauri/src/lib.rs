mod audio;
mod commands;
mod hotkey;
mod injection;
mod postprocess;
mod store;
mod tray;
mod whisper;

use anyhow::Result;
use parking_lot::Mutex;
use std::sync::Arc;
use tauri::Manager;

use crate::whisper::engine::WhisperEngine;

/// Aplikacja trzyma `WhisperEngine` lazy — model jest ~1.5 GB, ładuje się ~5-10s,
/// więc tworzymy go przy pierwszym żądaniu transkrypcji a nie na starcie.
pub struct AppState {
    whisper: Mutex<Option<Arc<WhisperEngine>>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            whisper: Mutex::new(None),
        }
    }

    /// Lazy load — pierwsza transkrypcja czeka na model, kolejne biorą z cache.
    pub fn whisper(&self) -> Result<Arc<WhisperEngine>> {
        let mut slot = self.whisper.lock();
        if let Some(eng) = slot.as_ref() {
            return Ok(Arc::clone(eng));
        }
        let path = crate::whisper::default_model_path()?;
        let eng = Arc::new(WhisperEngine::load(&path)?);
        *slot = Some(Arc::clone(&eng));
        Ok(eng)
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let mut builder = tauri::Builder::default();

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
        .manage(AppState::new())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            if let Some(overlay) = app.get_webview_window("overlay") {
                let _ = overlay.hide();
            }

            // Upewnij się że katalog modeli istnieje (download tam idzie z UI / scripts/).
            if let Ok(dir) = crate::whisper::models_dir() {
                let _ = std::fs::create_dir_all(&dir);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::recording::dev_record_and_transcribe,
            commands::recording::list_microphones,
            commands::recording::whisper_model_status,
            commands::recording::start_recording,
            commands::recording::stop_recording,
            commands::debug::reveal_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dyktator");
}

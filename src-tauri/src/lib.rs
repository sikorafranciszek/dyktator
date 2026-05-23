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
use tauri::{Emitter, Manager, WindowEvent};

use crate::audio::service::RecorderService;
use crate::whisper::engine::WhisperEngine;

/// Stan aplikacji trzymany w `tauri::State`.
/// - `whisper`: lazy-loaded WhisperContext (model ~1.5GB, ładuje się ~5s przy pierwszym żądaniu)
/// - `recorder`: dedykowany audio thread (cpal Stream nie jest Send)
/// - `recording`: flaga „aktualnie nagrywam" do debounce push-to-talk auto-repeat
pub struct AppState {
    whisper: Mutex<Option<Arc<WhisperEngine>>>,
    pub recorder: RecorderService,
    pub recording: Mutex<bool>,
}

impl AppState {
    fn new() -> Self {
        Self {
            whisper: Mutex::new(None),
            recorder: RecorderService::spawn(),
            recording: Mutex::new(false),
        }
    }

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
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(hotkey::on_shortcut_event)
                .build(),
        )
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

            if let Ok(dir) = crate::whisper::models_dir() {
                let _ = std::fs::create_dir_all(&dir);
            }

            // Rejestracja domyślnego hotkeya. Błąd (zajęty skrót) tylko logujemy —
            // user może zarejestrować inny przez Settings (Faza 5).
            match crate::hotkey::register_default(app.handle()) {
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("nie udało się zarejestrować domyślnego skrótu: {e}");
                    let _ = app.emit("hotkey-conflict", e.to_string());
                }
            }

            // Tray icon — działa w tle nawet gdy główne okno jest schowane.
            if let Err(e) = crate::tray::install(app.handle()) {
                tracing::warn!("nie udało się utworzyć tray icon: {e}");
            }

            // Pozycjonuj overlay w prawym dolnym rogu primary monitora.
            // (Pozycja statyczna; zmiana monitora w runtime nie jest obsłużona — defer.)
            if let Some(overlay) = app.get_webview_window("overlay") {
                crate::tray::position_overlay(&overlay);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            // Hidden-on-close dla okna głównego — X minimalizuje do trayu, nie zamyka aplikacji.
            // Aplikację kończy tylko Quit z menu tray lub `app.exit(0)`.
            if window.label() == "main" {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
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

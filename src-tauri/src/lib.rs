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
use crate::store::{HistoryStore, Settings, SettingsStore, WhisperModel};
use crate::whisper::engine::WhisperEngine;

struct LoadedEngine {
    engine: Arc<WhisperEngine>,
    model: WhisperModel,
}

/// Stan aplikacji trzymany w `tauri::State`.
pub struct AppState {
    /// Lazy-loaded WhisperContext; trzyma też `model` żeby wykryć zmianę i reload.
    whisper: Mutex<Option<LoadedEngine>>,
    pub recorder: RecorderService,
    pub recording: Mutex<bool>,
    pub settings: Arc<SettingsStore>,
    pub history: Arc<HistoryStore>,
}

impl AppState {
    fn new(settings: Arc<SettingsStore>, history: Arc<HistoryStore>) -> Self {
        Self {
            whisper: Mutex::new(None),
            recorder: RecorderService::spawn(),
            recording: Mutex::new(false),
            settings,
            history,
        }
    }

    /// Lazy-load lub reload jeśli user wybrał inny model w settings.
    /// Aktualizuje też custom_dictionary (Faza 7) na każde wywołanie.
    pub fn whisper(&self) -> Result<Arc<WhisperEngine>> {
        let s = self.settings.get();
        let desired = s.model;

        let mut slot = self.whisper.lock();
        let need_load = match slot.as_ref() {
            None => true,
            Some(loaded) if loaded.model != desired => {
                tracing::info!(
                    "model changed {:?} → {:?} — reload",
                    loaded.model,
                    desired
                );
                true
            }
            Some(_) => false,
        };

        if need_load {
            let path = crate::whisper::models_dir()?.join(desired.filename());
            let engine = Arc::new(WhisperEngine::load(&path)?);
            *slot = Some(LoadedEngine {
                engine: Arc::clone(&engine),
                model: desired,
            });
        }

        let loaded = slot.as_ref().unwrap();
        // Zawsze updateuj słownik — tani op, gwarantuje świeżość.
        loaded.engine.set_custom_dictionary(s.custom_dictionary.clone());
        Ok(Arc::clone(&loaded.engine))
    }

    /// Wywołane gdy user zmieni model w UI — odznaczamy slot, kolejny `whisper()` zrobi reload.
    pub fn invalidate_whisper(&self) {
        *self.whisper.lock() = None;
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let settings = Arc::new(
        SettingsStore::load_or_default()
            .expect("nie udało się załadować settings (krytyczny błąd)"),
    );
    let history = Arc::new(
        HistoryStore::open().expect("nie udało się otworzyć history.db (krytyczny błąd)"),
    );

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

    let settings_for_state = Arc::clone(&settings);
    let history_for_state = Arc::clone(&history);

    builder
        .manage(AppState::new(settings_for_state, history_for_state))
        .setup(move |app| {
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

            // Apply settings na starcie.
            let s = settings.get();
            match crate::hotkey::register(app.handle(), &s.hotkey) {
                Ok(_) => {}
                Err(e) => {
                    tracing::warn!("nie udało się zarejestrować skrótu '{}': {e}", s.hotkey);
                    let _ = app.emit("hotkey-conflict", e.to_string());
                }
            }

            // Sync autostart z preferencji.
            sync_autostart(app.handle(), s.auto_start);

            if let Err(e) = crate::tray::install(app.handle()) {
                tracing::warn!("nie udało się utworzyć tray icon: {e}");
            }

            if let Some(overlay) = app.get_webview_window("overlay") {
                crate::tray::position_overlay(&overlay);
            }

            Ok(())
        })
        .on_window_event(|window, event| {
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
            commands::settings::get_settings,
            commands::settings::save_settings,
            commands::settings::list_models_on_disk,
            commands::history::history_list,
            commands::history::history_search,
            commands::history::history_delete,
            commands::history::history_clear,
            commands::history::history_paste_again,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Dyktator");
}

fn sync_autostart<R: tauri::Runtime>(app: &tauri::AppHandle<R>, want: bool) {
    use tauri_plugin_autostart::ManagerExt;
    let mgr = app.autolaunch();
    let current = mgr.is_enabled().unwrap_or(false);
    if want && !current {
        if let Err(e) = mgr.enable() {
            tracing::warn!("autostart.enable failed: {e}");
        }
    } else if !want && current {
        if let Err(e) = mgr.disable() {
            tracing::warn!("autostart.disable failed: {e}");
        }
    }
}

/// Publiczny re-export — używane przez `commands::settings::save_settings`.
pub fn apply_settings<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    old: &Settings,
    new: &Settings,
) -> Result<()> {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;

    if old.hotkey != new.hotkey {
        let gs = app.global_shortcut();
        // Unregister stare
        if let Ok(old_shortcut) = old.hotkey.parse::<tauri_plugin_global_shortcut::Shortcut>() {
            let _ = gs.unregister(old_shortcut);
        }
        crate::hotkey::register(app, &new.hotkey)?;
    }

    if old.auto_start != new.auto_start {
        sync_autostart(app, new.auto_start);
    }

    if old.model != new.model {
        // Reload engine przy następnym żądaniu.
        let state = app.state::<AppState>();
        state.invalidate_whisper();
    }

    Ok(())
}

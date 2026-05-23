use anyhow::{anyhow, Context, Result};
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, Runtime};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};

use crate::injection;
use crate::postprocess;
use crate::AppState;

/// Domyślny hotkey push-to-talk. Format zgodny z `Shortcut::from_str` global-hotkey.
pub const DEFAULT_HOTKEY: &str = "CommandOrControl+Shift+Space";

/// Wywoływane z tauri-plugin-global-shortcut handler.
/// Pressed → start nagrywania. Released → stop → transkrybuj → wklej.
/// Cała ciężka praca (transkrypcja + injection) leci na blocking thread żeby nie
/// blokować callbacku hotkeya.
pub fn on_shortcut_event<R: Runtime>(app: &AppHandle<R>, _shortcut: &Shortcut, event: ShortcutEvent) {
    let state = app.state::<AppState>();
    match event.state() {
        ShortcutState::Pressed => {
            // Press może przyjść wielokrotnie podczas trzymania (auto-repeat) — RecorderService
            // sam dropuje stary stream w takim przypadku, ale lepiej ignorować jeśli już recording.
            let mut rec = state.recording.lock();
            if *rec {
                return;
            }
            let device = state.settings.get().microphone;
            match state.recorder.start(device) {
                Ok(()) => {
                    *rec = true;
                    let _ = app.emit("dictation-state", "recording");
                    crate::tray::show_overlay(app);
                    tracing::info!("hotkey pressed → recording started");
                }
                Err(e) => {
                    tracing::error!("start nagrywania failed: {e}");
                    let _ = app.emit("dictation-error", e.to_string());
                }
            }
        }
        ShortcutState::Released => {
            // Released może być fałszywy (np. po Pressed bez aktywnego recording)
            {
                let mut rec = state.recording.lock();
                if !*rec {
                    return;
                }
                *rec = false;
            }

            let app = app.clone();
            // Spawn blocking task — stop+transcribe+inject może zająć 1-2s (CUDA + clipboard delay).
            // Nie blokujemy hotkey thread.
            std::thread::Builder::new()
                .name("dyktator-dictation-task".into())
                .spawn(move || {
                    let result = process_dictation(&app);
                    // Zawsze sprzątamy — niezależnie od OK/Err.
                    let _ = app.emit("dictation-state", "idle");
                    crate::tray::hide_overlay(&app);
                    if let Err(e) = result {
                        tracing::error!("dictation pipeline failed: {e}");
                        let _ = app.emit("dictation-error", e.to_string());
                    }
                })
                .expect("nie udało się uruchomić dictation task thread");
        }
    }
}

fn process_dictation<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    let state = app.state::<AppState>();

    let _ = app.emit("dictation-state", "processing");

    let debug_dir = crate::whisper::models_dir().ok().map(|d| {
        d.parent()
            .map(|p| p.join("debug"))
            .unwrap_or_else(|| d.join("debug"))
    });
    let captured = state
        .recorder
        .stop(debug_dir)
        .context("recorder.stop")?;

    if captured.rms < 0.001 {
        return Err(anyhow!(
            "nagranie ciche (RMS {:.4}) — sprawdź mikrofon",
            captured.rms
        ));
    }

    let engine = state.whisper().context("WhisperEngine load")?;
    let result = engine
        .transcribe(&captured.pcm_16khz)
        .context("transcribe")?;

    if result.text.is_empty() {
        return Err(anyhow!("transkrypcja pusta"));
    }

    let s = state.settings.get();

    // Post-processing: reguły PL + opcjonalnie LLM (Faza 6).
    let processed = postprocess::run(&result.text, &s);
    let final_text = if processed.is_empty() {
        result.text.clone()
    } else {
        processed
    };

    let _ = app.emit("dictation-state", "injecting");

    injection::inject(
        &final_text,
        s.injection_method,
        Duration::from_millis(s.clipboard_restore_delay_ms as u64),
    )
    .context("injection failed")?;

    // History — non-fatal jeśli zapis się nie powiedzie.
    let mode_label = format!("{:?}", s.post_process.mode);
    let model_label = format!("{:?}", s.model);
    if let Err(e) = state.history.insert(
        &result.text,
        &final_text,
        &mode_label,
        &model_label,
        result.audio_seconds,
        result.compute_seconds,
    ) {
        tracing::warn!("history.insert failed (non-fatal): {e}");
    }

    let _ = app.emit("dictation-done", serde_json::json!({
        "text": final_text,
        "audio_seconds": result.audio_seconds,
        "compute_seconds": result.compute_seconds,
    }));

    tracing::info!(
        "dictation OK: {} chars, audio {:.2}s, compute {:.2}s",
        result.text.chars().count(),
        result.audio_seconds,
        result.compute_seconds
    );

    Ok(())
}

/// Rejestracja shortcutu z podanego stringa. Wywoływane na starcie z settings.hotkey
/// oraz przy live zmianie hotkeya (`apply_settings` w lib.rs).
pub fn register<R: Runtime>(app: &AppHandle<R>, spec: &str) -> Result<Arc<Shortcut>> {
    let shortcut = Shortcut::from_str(spec)
        .map_err(|e| anyhow!("nieprawidłowy format skrótu '{spec}': {e:?}"))?;
    app.global_shortcut()
        .register(shortcut)
        .map_err(|e| anyhow!("rejestracja skrótu '{spec}' nieudana ({e}). Prawdopodobnie zajęty przez inną aplikację."))?;
    tracing::info!("zarejestrowany skrót: {spec}");
    Ok(Arc::new(shortcut))
}

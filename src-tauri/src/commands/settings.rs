use crate::store::{Settings, WhisperModel};
use crate::AppState;
use serde::Serialize;
use std::path::PathBuf;
use tauri::{AppHandle, Runtime, State};

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.get()
}

#[tauri::command]
pub fn save_settings<R: Runtime>(
    app: AppHandle<R>,
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<(), String> {
    let old = state.settings.get();
    state
        .settings
        .update(settings.clone())
        .map_err(|e| e.to_string())?;
    crate::apply_settings(&app, &old, &settings).map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct ModelOnDisk {
    pub variant: WhisperModel,
    pub filename: String,
    pub path: String,
    pub exists: bool,
    pub size_mb: Option<f64>,
}

/// Pobiera model whisper.cpp z HuggingFace (asynchronicznie, emit progress events).
#[tauri::command]
pub async fn download_model<R: Runtime>(
    app: AppHandle<R>,
    model: WhisperModel,
) -> Result<String, String> {
    let path: PathBuf = crate::whisper::model_downloader::download(&app, model)
        .await
        .map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

/// Sprawdza które modele są dostępne lokalnie — UI pokazuje "download" przy brakujących.
#[tauri::command]
pub fn list_models_on_disk() -> Result<Vec<ModelOnDisk>, String> {
    let dir = crate::whisper::models_dir().map_err(|e| e.to_string())?;
    let variants = [
        WhisperModel::Small,
        WhisperModel::Medium,
        WhisperModel::LargeV3,
    ];
    Ok(variants
        .into_iter()
        .map(|v| {
            let path = dir.join(v.filename());
            let (exists, size_mb) = match std::fs::metadata(&path) {
                Ok(m) => (true, Some((m.len() as f64) / 1024.0 / 1024.0)),
                Err(_) => (false, None),
            };
            ModelOnDisk {
                variant: v,
                filename: v.filename().to_string(),
                path: path.display().to_string(),
                exists,
                size_mb,
            }
        })
        .collect())
}

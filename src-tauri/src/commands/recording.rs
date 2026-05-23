use crate::audio::capture::AudioCapture;
use crate::AppState;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct TranscriptionResponse {
    pub text: String,
    pub audio_seconds: f32,
    pub compute_seconds: f32,
    /// RMS surowego (przed resample) — niski (<0.001) sugeruje cisza/zły mikrofon.
    pub rms: f32,
    /// Peak amplitude surowego (-1..1).
    pub peak: f32,
    pub source_sample_rate: u32,
    pub raw_wav_path: Option<String>,
    pub resampled_wav_path: Option<String>,
}

/// Dev test — Faza 2.
/// Nagrywa `seconds` sekund, transkrybuje i zwraca tekst + debug stats.
#[tauri::command]
pub fn dev_record_and_transcribe(
    seconds: u32,
    device: Option<String>,
    state: State<'_, AppState>,
) -> Result<TranscriptionResponse, String> {
    let engine = state.whisper().map_err(|e| e.to_string())?;
    let debug_dir = crate::whisper::models_dir()
        .ok()
        .map(|d| d.parent().unwrap_or(&d).join("debug"));

    let cap = AudioCapture::start(device.as_deref()).map_err(|e| e.to_string())?;
    std::thread::sleep(std::time::Duration::from_secs(seconds.max(1) as u64));
    let captured = cap
        .stop(debug_dir.as_deref())
        .map_err(|e| e.to_string())?;

    let res = engine
        .transcribe(&captured.pcm_16khz)
        .map_err(|e| e.to_string())?;
    Ok(TranscriptionResponse {
        text: res.text,
        audio_seconds: res.audio_seconds,
        compute_seconds: res.compute_seconds,
        rms: captured.rms,
        peak: captured.peak,
        source_sample_rate: captured.source_sample_rate,
        raw_wav_path: captured.raw_wav_path.map(|p| p.display().to_string()),
        resampled_wav_path: captured.resampled_wav_path.map(|p| p.display().to_string()),
    })
}

/// Lista mikrofonów do UI.
#[tauri::command]
pub fn list_microphones() -> Result<Vec<String>, String> {
    AudioCapture::list_input_devices().map_err(|e| e.to_string())
}

/// Status modelu Whispera — informuje UI czy plik istnieje.
#[tauri::command]
pub fn whisper_model_status() -> Result<ModelStatus, String> {
    let path = crate::whisper::default_model_path().map_err(|e| e.to_string())?;
    let exists = path.exists();
    let size_mb = if exists {
        std::fs::metadata(&path)
            .ok()
            .map(|m| (m.len() as f64) / 1024.0 / 1024.0)
    } else {
        None
    };
    Ok(ModelStatus {
        path: path.display().to_string(),
        exists,
        size_mb,
    })
}

#[derive(Serialize)]
pub struct ModelStatus {
    pub path: String,
    pub exists: bool,
    pub size_mb: Option<f64>,
}

// --- placeholders for Faza 3 ---

#[tauri::command]
pub fn start_recording() -> Result<(), String> {
    Err("start_recording: not yet implemented (Faza 3)".into())
}

#[tauri::command]
pub fn stop_recording() -> Result<String, String> {
    Err("stop_recording: not yet implemented (Faza 3)".into())
}

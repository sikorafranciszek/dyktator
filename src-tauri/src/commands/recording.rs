// Faza 2-3: implementacja capture → transcribe → inject pipeline.

#[tauri::command]
pub fn start_recording() -> Result<(), String> {
    Err("start_recording: not yet implemented (Faza 2)".into())
}

#[tauri::command]
pub fn stop_recording() -> Result<String, String> {
    Err("stop_recording: not yet implemented (Faza 2)".into())
}

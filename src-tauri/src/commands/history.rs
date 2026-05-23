use crate::injection::{self, InjectionMethod};
use crate::store::HistoryEntry;
use crate::AppState;
use std::time::Duration;
use tauri::State;

#[tauri::command]
pub fn history_list(state: State<'_, AppState>) -> Result<Vec<HistoryEntry>, String> {
    state.history.list(50).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn history_search(
    query: String,
    state: State<'_, AppState>,
) -> Result<Vec<HistoryEntry>, String> {
    let q = query.trim();
    if q.is_empty() {
        return state.history.list(50).map_err(|e| e.to_string());
    }
    state.history.search(q, 50).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn history_delete(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    state.history.delete(id).map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn history_clear(state: State<'_, AppState>) -> Result<usize, String> {
    state.history.clear().map_err(|e| e.to_string())
}

/// Wkleja wpis historii ponownie w aktywnym oknie (jak hotkey).
/// Używa aktualnej metody wklejania z settings.
#[tauri::command]
pub fn history_paste_again(text: String, state: State<'_, AppState>) -> Result<(), String> {
    let s = state.settings.get();
    inject_with_settings(&text, s.injection_method, s.clipboard_restore_delay_ms)
}

fn inject_with_settings(
    text: &str,
    method: InjectionMethod,
    delay_ms: u32,
) -> Result<(), String> {
    injection::inject(text, method, Duration::from_millis(delay_ms as u64))
        .map_err(|e| e.to_string())
}

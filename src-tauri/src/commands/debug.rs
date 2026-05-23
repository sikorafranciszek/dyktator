use std::path::PathBuf;
use std::process::Command;

/// Otwiera Eksploratora plików z zaznaczonym podanym plikiem.
/// `explorer.exe /select,<path>` — natywne Windows API.
#[tauri::command]
pub fn reveal_in_explorer(path: String) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.exists() {
        return Err(format!("plik nie istnieje: {path}"));
    }
    Command::new("explorer.exe")
        .arg(format!("/select,{}", p.display()))
        .spawn()
        .map_err(|e| format!("nie udało się uruchomić explorer.exe: {e}"))?;
    Ok(())
}

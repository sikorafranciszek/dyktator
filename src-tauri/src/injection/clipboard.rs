use anyhow::{Context, Result};
use std::time::Duration;

use super::send_input::send_ctrl_v;

/// Wkleja tekst przez clipboard:
/// 1. Backup obecnej zawartości (text-only — obrazy/inne formaty są tracone, OK)
/// 2. Set nowego tekstu
/// 3. SendInput Ctrl+V
/// 4. Czekaj `restore_delay`, przywróć backup
///
/// `restore_delay` powinien być >= ~200ms żeby aplikacje async (Slack/Electron) zdążyły
/// faktycznie wkleić zanim podmienimy schowek. 500ms jest bezpiecznym defaultem.
pub fn inject(text: &str, restore_delay: Duration) -> Result<()> {
    let mut cb = arboard::Clipboard::new().context("arboard::Clipboard::new")?;

    let backup = cb.get_text().ok(); // None gdy clipboard pusty / nie tekst — OK

    cb.set_text(text)
        .context("nie udało się ustawić tekstu w schowku")?;

    // Drop clipboardu PRZED SendInput — Windows trzyma exclusive lock póki Clipboard żyje,
    // a aplikacja docelowa potrzebuje go odczytać przy Ctrl+V.
    drop(cb);

    send_ctrl_v().context("SendInput Ctrl+V failed")?;

    std::thread::sleep(restore_delay);

    if let Some(old) = backup {
        // Najnowszy clipboard handle (nowy obiekt, nie poprzedni)
        if let Ok(mut cb2) = arboard::Clipboard::new() {
            let _ = cb2.set_text(old);
        }
    }

    Ok(())
}

pub mod clipboard;
pub mod send_input;

use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InjectionMethod {
    /// Domyślne — szybkie, działa wszędzie gdzie dostępne Ctrl+V.
    /// Tymczasowo nadpisuje schowek.
    #[default]
    Clipboard,
    /// Per-character `SendInput` z `KEYEVENTF_UNICODE` — wolniejsze, ale działa
    /// w aplikacjach blokujących wklejanie (niektóre password fields).
    SendInput,
}

pub fn inject(text: &str, method: InjectionMethod, clipboard_restore_delay: Duration) -> Result<()> {
    if text.is_empty() {
        tracing::warn!("inject: pusty tekst — pomijam");
        return Ok(());
    }
    match method {
        InjectionMethod::Clipboard => clipboard::inject(text, clipboard_restore_delay),
        InjectionMethod::SendInput => send_input::send_unicode_text(text).map_err(Into::into),
    }
}

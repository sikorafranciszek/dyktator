use anyhow::{anyhow, Result};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_CONTROL, VK_V,
};

/// Wysyła sekwencję klawiszy `Ctrl+V` (down ctrl, down v, up v, up ctrl) przez SendInput.
/// Używane przez clipboard injector.
pub fn send_ctrl_v() -> Result<()> {
    let mut inputs = [
        keyboard_input(VK_CONTROL, false),
        keyboard_input(VK_V, false),
        keyboard_input(VK_V, true),
        keyboard_input(VK_CONTROL, true),
    ];

    let sent = unsafe { SendInput(&mut inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(anyhow!(
            "SendInput wysłał {} z {} eventów (Ctrl+V niepełne)",
            sent,
            inputs.len()
        ));
    }
    Ok(())
}

/// Wysyła każdy znak tekstu przez `SendInput` z flagą `KEYEVENTF_UNICODE`.
/// Kluczowe dla polskich diakrytyków (ą, ć, ę, ł, ń, ó, ś, ź, ż) — bez tej flagi
/// SendInput interpretuje wValue jako VK code, co dla nie-ASCII zwraca śmieci.
///
/// Używane jako fallback gdy aplikacja docelowa blokuje wklejanie (niektóre password fields,
/// gry pełnoekranowe). Wolniejsze niż clipboard (~5-20ms per znak).
pub fn send_unicode_text(text: &str) -> Result<()> {
    // Zbieramy WSZYSTKIE INPUT do jednego bufora i wysyłamy raz — pojedynczy SendInput
    // jest atomowy względem innych input events, mniej szansy na race.
    let mut inputs: Vec<INPUT> = Vec::with_capacity(text.encode_utf16().count() * 2);

    for unit in text.encode_utf16() {
        inputs.push(unicode_input(unit, false));
        inputs.push(unicode_input(unit, true));
    }

    if inputs.is_empty() {
        return Ok(());
    }

    let sent = unsafe { SendInput(&mut inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        return Err(anyhow!(
            "SendInput wysłał {} z {} eventów (tekst niepełny)",
            sent,
            inputs.len()
        ));
    }
    Ok(())
}

fn keyboard_input(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    let flags = if up {
        KEYEVENTF_KEYUP
    } else {
        KEYBD_EVENT_FLAGS(0)
    };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn unicode_input(wch: u16, up: bool) -> INPUT {
    let mut flags = KEYEVENTF_UNICODE;
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0), // ignored gdy KEYEVENTF_UNICODE
                wScan: wch,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

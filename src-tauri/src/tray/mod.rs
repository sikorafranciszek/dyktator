use anyhow::Result;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, LogicalPosition, Manager, Runtime, WebviewWindow,
};

pub const MENU_ID_SHOW: &str = "show_settings";
pub const MENU_ID_QUIT: &str = "quit";

const OVERLAY_MARGIN_RIGHT: f64 = 24.0;
const OVERLAY_MARGIN_BOTTOM: f64 = 80.0; // ponad pasek zadań

/// Setupuje tray icon z menu. Wywoływane raz przy starcie aplikacji.
pub fn install<R: Runtime>(app: &AppHandle<R>) -> Result<()> {
    let show = MenuItem::with_id(app, MENU_ID_SHOW, "Pokaż ustawienia", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_ID_QUIT, "Zakończ Dyktator", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let _tray = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .tooltip("Dyktator — Ctrl+Shift+Space")
        .icon(app.default_window_icon().expect("default icon").clone())
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_ID_SHOW => show_main(app),
            MENU_ID_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            // Lewy klik = toggle Settings.
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Pozycjonuje overlay w prawym dolnym rogu primary monitora (24px margin right, 80px bottom).
pub fn position_overlay<R: Runtime>(overlay: &WebviewWindow<R>) {
    let Ok(Some(monitor)) = overlay.current_monitor().or_else(|_| overlay.primary_monitor()) else {
        tracing::warn!("nie udało się pobrać info o monitorze — overlay zostaje na default position");
        return;
    };

    let size = monitor.size();
    let scale = monitor.scale_factor();
    let Ok(win_size) = overlay.outer_size() else {
        return;
    };

    // Pozycja w fizycznych pikselach
    let x = size.width as f64 - win_size.width as f64 - OVERLAY_MARGIN_RIGHT * scale;
    let y = size.height as f64 - win_size.height as f64 - OVERLAY_MARGIN_BOTTOM * scale;

    let _ = overlay.set_position(LogicalPosition::new(x / scale, y / scale));
}

/// Pokaż overlay (push-to-talk start).
pub fn show_overlay<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("overlay") {
        position_overlay(&w);
        let _ = w.show();
    }
}

/// Schowaj overlay (powrót do idle).
pub fn hide_overlay<R: Runtime>(app: &AppHandle<R>) {
    if let Some(w) = app.get_webview_window("overlay") {
        let _ = w.hide();
    }
}

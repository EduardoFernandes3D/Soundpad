//! The icon next to the clock: SoundPad keeps running there after the window is
//! closed, so hotkeys and the voice effect keep working while you play.

use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

/// Tray menu items that change with the app's state.
pub struct TrayMenu {
    voice: CheckMenuItem<Wry>,
}

impl TrayMenu {
    pub fn set_voice(&self, on: bool) {
        let _ = self.voice.set_checked(on);
    }
}

pub fn build(app: &AppHandle, voice_on: bool) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Abrir SoundPad", true, None::<&str>)?;
    let voice = CheckMenuItem::with_id(
        app,
        "voice",
        "Processamento de voz",
        true,
        voice_on,
        None::<&str>,
    )?;
    let stop = MenuItem::with_id(app, "stop", "Parar tudo", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Sair do SoundPad", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &open,
            &PredefinedMenuItem::separator(app)?,
            &voice,
            &stop,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("SoundPad")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_window(app),
            "voice" => crate::toggle_voice(app),
            "stop" => crate::stop_everything(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(TrayMenu { voice });
    Ok(())
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

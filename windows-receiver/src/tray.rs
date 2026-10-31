//! The tray icon and its menu (Windows only).

use crate::app::App;
use serde_json::json;
use std::sync::Arc;
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, GetMessageW, TranslateMessage, MSG};

/// Shows the tray icon and runs the Windows message loop. Does not return.
pub fn run(app: Arc<App>, url: String) -> anyhow::Result<()> {
    let portuguese = user_language_is_portuguese();
    let (open_text, mute_text, quit_text) = if portuguese {
        ("Abrir", "Silenciar / ligar o celular", "Sair")
    } else {
        ("Open", "Mute / unmute the phone", "Quit")
    };

    let menu = Menu::new();
    let open = MenuItem::with_id("open", open_text, true, None);
    let mute = MenuItem::with_id("mute", mute_text, true, None);
    let quit = MenuItem::with_id("quit", quit_text, true, None);
    menu.append_items(&[&open, &mute, &PredefinedMenuItem::separator(), &quit])?;

    let icon = Icon::from_rgba(crate::icon::rgba(32), 32, 32)?;
    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("Material Mic")
        .with_icon(icon)
        .build()?;

    {
        let url = url.clone();
        let app = app.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| match event.id.0.as_str() {
            "open" => crate::launch::open_ui(&url),
            "mute" => {
                let c = &app.server.controller;
                let muted = c.state()["muted"].as_bool().unwrap_or(false);
                c.set(json!({"muted": !muted}));
            }
            "quit" => std::process::exit(0),
            _ => {}
        }));
    }
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            crate::launch::open_ui(&url);
        }
    }));

    // The icon only works while this thread keeps pumping Windows messages.
    unsafe {
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}

fn user_language_is_portuguese() -> bool {
    // The window follows the browser's language; the tray menu follows the Windows one.
    let mut buffer = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
    len > 0 && String::from_utf16_lossy(&buffer[..(len as usize - 1)]).to_lowercase().starts_with("pt")
}

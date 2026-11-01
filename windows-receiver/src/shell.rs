//! The tray icon and the window (Windows only). One event loop runs both, so the window is
//! ours: it needs no Edge, only the WebView2 that Windows 10 and 11 already have.

use crate::app::App;
use serde_json::json;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy, EventLoopWindowTarget};
use tao::window::{Icon as WindowIcon, Theme, Window, WindowBuilder};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder};

#[derive(Debug, Clone, Copy)]
enum UiEvent {
    Show,
    Mute,
    Quit,
}

/// The open window. The page goes first so it is dropped before the window that holds it.
struct UiWindow {
    _page: WebView,
    window: Window,
}

/// Shows the tray icon and runs the event loop. Does not return.
pub fn run(app: Arc<App>, url: String, show_now: bool) -> ! {
    let portuguese = user_language_is_portuguese();
    let (open_text, mute_text, quit_text) = if portuguese {
        ("Abrir", "Silenciar / ligar o celular", "Sair")
    } else {
        ("Open", "Mute / unmute the phone", "Quit")
    };

    let event_loop = EventLoopBuilder::<UiEvent>::with_user_event().build();
    let proxy = Arc::new(Mutex::new(event_loop.create_proxy()));
    let send = |proxy: &Arc<Mutex<EventLoopProxy<UiEvent>>>, event: UiEvent| {
        let _ = proxy.lock().unwrap().send_event(event);
    };

    let menu = Menu::new();
    let open = MenuItem::with_id("open", open_text, true, None);
    let mute = MenuItem::with_id("mute", mute_text, true, None);
    let quit = MenuItem::with_id("quit", quit_text, true, None);
    let _ = menu.append_items(&[&open, &mute, &PredefinedMenuItem::separator(), &quit]);
    let tray = Icon::from_rgba(crate::icon::rgba(32), 32, 32).ok().and_then(|icon| {
        TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Material Mic")
            .with_icon(icon)
            .build()
            .ok()
    });

    {
        let proxy = proxy.clone();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let ui_event = match event.id.0.as_str() {
                "open" => UiEvent::Show,
                "mute" => UiEvent::Mute,
                "quit" => UiEvent::Quit,
                _ => return,
            };
            let _ = proxy.lock().unwrap().send_event(ui_event);
        }));
    }
    {
        let proxy = proxy.clone();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let _ = proxy.lock().unwrap().send_event(UiEvent::Show);
            }
        }));
    }
    {
        let proxy = proxy.clone();
        app.set_show_handler(move || {
            let _ = proxy.lock().unwrap().send_event(UiEvent::Show);
        });
    }
    if show_now {
        send(&proxy, UiEvent::Show);
    }

    let mut context = WebContext::new(data_dir());
    let mut tray = tray;
    let mut window: Option<UiWindow> = None;
    event_loop.run(move |event, target, flow| {
        *flow = ControlFlow::Wait;
        match event {
            Event::UserEvent(UiEvent::Show) => {
                if let Some(w) = window.as_ref() {
                    w.window.set_visible(true);
                    w.window.set_minimized(false);
                    w.window.set_focus();
                } else {
                    window = open_window(target, &mut context, &url);
                    if window.is_none() {
                        // No WebView2 on this PC: the default browser still works.
                        crate::launch::open_in_browser(&url);
                    }
                }
            }
            Event::UserEvent(UiEvent::Mute) => {
                let c = &app.server.controller;
                let muted = c.state()["muted"].as_bool().unwrap_or(false);
                c.set(json!({"muted": !muted}));
            }
            Event::UserEvent(UiEvent::Quit) => {
                // Drop the icon first, or Windows leaves a dead one in the tray.
                tray = None;
                *flow = ControlFlow::Exit;
            }
            Event::WindowEvent { event: WindowEvent::CloseRequested, window_id, .. } => {
                if window.as_ref().is_some_and(|w| w.window.id() == window_id) {
                    window = None;
                }
            }
            _ => {}
        }
        let _ = &tray;
    })
}

fn open_window(target: &EventLoopWindowTarget<UiEvent>, context: &mut WebContext, url: &str) -> Option<UiWindow> {
    let window = WindowBuilder::new()
        .with_title("Material Mic")
        .with_inner_size(LogicalSize::new(460.0, 780.0))
        .with_min_inner_size(LogicalSize::new(380.0, 560.0))
        .with_window_icon(WindowIcon::from_rgba(crate::icon::rgba(64), 64, 64).ok())
        .build(target)
        .ok()?;
    // Paint the window in the system theme right away, so there is no white flash in dark mode.
    let background = if window.theme() == Theme::Dark { (24, 27, 27, 255) } else { (250, 251, 251, 255) };
    let origin = format!("{}/", url.split("/?").next().unwrap_or(url));
    let page = WebViewBuilder::new_with_web_context(context)
        .with_url(url)
        .with_background_color(background)
        .with_hotkeys_zoom(false)
        // The window only ever shows the receiver's own page.
        .with_navigation_handler(move |next| next.starts_with(&origin))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .build(&window)
        .ok()?;
    Some(UiWindow { _page: page, window })
}

/// Where WebView2 keeps its files: not next to the .exe, which may be in a read-only folder.
fn data_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|dir| PathBuf::from(dir).join("MaterialMic").join("webview"))
}

fn user_language_is_portuguese() -> bool {
    // The window follows the system language too; the tray menu has no page to ask.
    let mut buffer = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
    len > 0 && String::from_utf16_lossy(&buffer[..(len as usize - 1)]).to_lowercase().starts_with("pt")
}

//! Material Mic receiver core: protocol, crypto, pairing, sessions, playback and the window.
//! The wire format is described in `docs/PROTOCOL.md`.

pub mod accent;
pub mod app;
pub mod autostart;
pub mod cable;
pub mod chime;
pub mod crypto;
pub mod agc;
pub mod denoise;
pub mod fx;
pub mod gfx;
pub mod icon;
pub mod beacon;
#[cfg(windows)]
pub mod bluetooth;
pub mod logo;
pub mod output;
pub mod phonefx;
pub mod qrpair;
pub mod playback;
pub mod probe;
pub mod server;
pub mod setup;
#[cfg(windows)]
pub mod setup_os;
#[cfg(windows)]
pub mod single;
pub mod spectrum;
pub mod store;
pub mod strings;
pub mod theme;
pub mod tray_pin;
pub mod thumbs;
pub mod ui;
pub mod update;
pub mod util;
pub mod wake;
#[cfg(windows)]
pub mod winshell;
pub mod wire;

/// Opens a web page in the default browser.
#[cfg(windows)]
pub fn open_link(url: &str) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, target) = (wide("open"), wide(url));
    unsafe {
        ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
    }
}

#[cfg(not(windows))]
pub fn open_link(url: &str) {
    println!("Open: {url}");
}

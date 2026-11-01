//! The Windows side: the window, the tray icon and the message loop (Windows only).
//!
//! The window is a plain Win32 window. The picture is drawn by `ui` into a memory buffer and
//! copied to the window; there is no web view, no GPU and no UI toolkit. While the window is
//! closed it does not exist at all, so only the tray icon and the audio remain in memory.

use crate::app::{Action, App, Snapshot};
use crate::gfx::Canvas;
use crate::strings::{self, Strings};
use crate::theme::{self, Palette};
use crate::ui::{Input, Ui, DEFAULT_SIZE, MIN_SIZE};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, ScreenToClient, SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, PAINTSTRUCT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::GetCurrentProcess;
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TRACKMOUSEEVENT};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, FindWindowExW, GetClientRect, GetCursorPos, GetMessageW, IsIconic, KillTimer, LoadCursorW,
    PostMessageW, PostQuitMessage, RegisterClassExW, RegisterWindowMessageW, SetCursor, SetForegroundWindow,
    SetTimer, SetWindowPos, ShowWindow, TrackPopupMenu, TranslateMessage, MINMAXINFO, MSG, WNDCLASSEXW,
};

// Windows constants, written here so their types are never in doubt.
const WM_NULL: u32 = 0x0000;
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_SETCURSOR: u32 = 0x0020;
const WM_KEYDOWN: u32 = 0x0100;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_APP: u32 = 0x8000;
const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_WINDOW: u32 = WM_APP + 2;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const CW_USEDEFAULT: i32 = i32::MIN;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const SIZE_MINIMIZED: usize = 1;
const HTCLIENT: isize = 1;
const VK_ESCAPE: usize = 0x1B;
const TME_LEAVE: u32 = 2;
const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOACTIVATE: u32 = 0x0010;
const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;
const MF_STRING: u32 = 0;
const MF_SEPARATOR: u32 = 0x0800;
const HWND_MESSAGE: isize = -3;
const TIMER_POLL: usize = 1;
const TIMER_ANIM: usize = 2;
const TIMER_TRIM: usize = 10;
const CMD_OPEN: usize = 1;
const CMD_MUTE: usize = 2;
const CMD_QUIT: usize = 3;
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn lo(v: isize) -> i32 {
    (v & 0xffff) as u16 as i16 as i32
}
fn hi(v: isize) -> i32 {
    ((v >> 16) & 0xffff) as u16 as i16 as i32
}

struct Win {
    hwnd: HWND,
    canvas: Canvas,
    ui: Ui,
    input: Input,
    scale: f32,
    hot: u32,
    hand: bool,
    tracking: bool,
    last_frame: Instant,
}

struct Shell {
    app: Arc<App>,
    strings: &'static Strings,
    tray: HWND,
    win: Option<Win>,
    snap: Snapshot,
    dark: bool,
    accent: Option<[u8; 3]>,
    start: Instant,
    last_theme_check: Instant,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// Runs `f` on the shell, unless it is already in use further up the call stack (a message that
/// arrives while we are busy with another one is then handled by Windows' default).
fn with_shell<R>(f: impl FnOnce(&mut Shell) -> R) -> Option<R> {
    SHELL.with(|cell| cell.try_borrow_mut().ok().and_then(|mut guard| guard.as_mut().map(f)))
}

fn palette_now(sh: &Shell) -> Palette {
    theme::palette(sh.accent, sh.dark)
}

// ----- starting ----------------------------------------------------------------------------

/// If another receiver is running, asks it to show its window and returns true.
pub fn show_running_instance() -> bool {
    unsafe {
        let class = wide("MaterialMic.Tray");
        let found = FindWindowExW(HWND_MESSAGE as HWND, null_mut(), class.as_ptr(), null());
        if found.is_null() {
            return false;
        }
        PostMessageW(found, WM_SHOW_WINDOW, 0, 0);
        true
    }
}

fn user_language() -> String {
    let mut buffer = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
    if len > 1 {
        String::from_utf16_lossy(&buffer[..(len as usize - 1)])
    } else {
        "en".into()
    }
}

/// Builds a Windows icon from the program's own drawing of it.
fn make_icon(size: u32) -> *mut core::ffi::c_void {
    let rgba = crate::icon::rgba(size);
    let mut bgra = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        bgra.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    let mask = vec![0u8; (((size + 15) / 16) * 2 * size) as usize];
    unsafe { CreateIcon(GetModuleHandleW(null()), size as i32, size as i32, 1, 32, mask.as_ptr(), bgra.as_ptr()) }
}

/// Shows the tray icon and runs the message loop. Does not return.
pub fn run(app: Arc<App>, show_now: bool) -> ! {
    unsafe {
        SetProcessDpiAwarenessContext(-4isize as _);
        let hinst = GetModuleHandleW(null());
        let icon = make_icon(32);
        let small = make_icon(16);

        let register = |name: &str, proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT| {
            let name = wide(name);
            let class = WNDCLASSEXW {
                cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                style: 0,
                lpfnWndProc: Some(proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: icon,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW as *const u16),
                hbrBackground: null_mut(),
                lpszMenuName: null(),
                lpszClassName: name.as_ptr(),
                hIconSm: small,
            };
            RegisterClassExW(&class);
        };
        register("MaterialMic.Tray", tray_proc);
        register("MaterialMic.Window", win_proc);

        let tray = CreateWindowExW(
            0,
            wide("MaterialMic.Tray").as_ptr(),
            wide("Material Mic").as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE as HWND,
            null_mut(),
            hinst,
            null(),
        );

        let strings = strings::for_language(&user_language());
        let snap = app.snapshot();
        SHELL.with(|cell| {
            *cell.borrow_mut() = Some(Shell {
                app,
                strings,
                tray,
                win: None,
                snap,
                dark: crate::accent::apps_use_dark(),
                accent: crate::accent::system_accent_rgb(),
                start: Instant::now(),
                last_theme_check: Instant::now(),
            });
        });
        add_tray_icon(tray, icon);
        // Give back the memory used while starting, now and once a minute while only the tray runs.
        SetTimer(tray, TIMER_TRIM, 3000, None);
        if show_now {
            PostMessageW(tray, WM_SHOW_WINDOW, 0, 0);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        remove_tray_icon(tray);
    }
    std::process::exit(0)
}

fn tray_data(hwnd: HWND, icon: *mut core::ffi::c_void) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = icon;
    for (i, c) in "Material Mic".encode_utf16().enumerate() {
        nid.szTip[i] = c;
    }
    nid
}

unsafe fn add_tray_icon(hwnd: HWND, icon: *mut core::ffi::c_void) {
    let nid = tray_data(hwnd, icon);
    Shell_NotifyIconW(NIM_ADD, &nid);
}

unsafe fn remove_tray_icon(hwnd: HWND) {
    let nid = tray_data(hwnd, null_mut());
    Shell_NotifyIconW(NIM_DELETE, &nid);
}

fn trim_memory() {
    unsafe {
        K32EmptyWorkingSet(GetCurrentProcess());
    }
}

// ----- the tray window -----------------------------------------------------------------------

unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    static TASKBAR_CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let taskbar = *TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    match msg {
        WM_TRAY => {
            match lparam as u32 & 0xffff {
                x if x == 0x0202 => show_window(),
                x if x == WM_RBUTTONUP => tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_SHOW_WINDOW => {
            show_window();
            0
        }
        WM_TIMER if wparam == TIMER_TRIM => {
            SetTimer(hwnd, TIMER_TRIM, 60_000, None);
            if with_shell(|sh| sh.win.is_none()).unwrap_or(false) {
                trim_memory();
            }
            0
        }
        m if m == taskbar => {
            add_tray_icon(hwnd, make_icon(16));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn tray_menu(hwnd: HWND) {
    let Some(strings) = with_shell(|sh| sh.strings) else { return };
    let menu = CreatePopupMenu();
    AppendMenuW(menu, MF_STRING, CMD_OPEN, wide(strings.tray_open).as_ptr());
    AppendMenuW(menu, MF_STRING, CMD_MUTE, wide(strings.tray_mute).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, CMD_QUIT, wide(strings.tray_quit).as_ptr());
    let mut at = POINT { x: 0, y: 0 };
    GetCursorPos(&mut at);
    // Without this, the menu does not close when the person clicks elsewhere.
    SetForegroundWindow(hwnd);
    let chosen = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_RETURNCMD, at.x, at.y, 0, hwnd, null());
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    match chosen as usize {
        CMD_OPEN => show_window(),
        CMD_MUTE => {
            with_shell(|sh| {
                if let Some(phone) = &sh.snap.phone {
                    sh.app.act(Action::Mute(!phone.muted));
                }
            });
        }
        CMD_QUIT => {
            PostQuitMessage(0);
        }
        _ => {}
    }
}

// ----- the window ----------------------------------------------------------------------------

fn client_to_window(client: (f32, f32), scale: f32, dpi: u32) -> (i32, i32) {
    let mut rect = RECT { left: 0, top: 0, right: (client.0 * scale).round() as i32, bottom: (client.1 * scale).round() as i32 };
    unsafe { AdjustWindowRectExForDpi(&mut rect, WS_OVERLAPPEDWINDOW, 0, 0, dpi) };
    (rect.right - rect.left, rect.bottom - rect.top)
}

fn show_window() {
    // Already open: bring it forward.
    let existing = with_shell(|sh| sh.win.as_ref().map(|w| w.hwnd)).flatten();
    if let Some(hwnd) = existing {
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        }
        return;
    }
    let Some(started) = with_shell(|sh| {
        sh.snap = sh.app.snapshot();
        sh.dark = crate::accent::apps_use_dark();
        sh.accent = crate::accent::system_accent_rgb();
        (sh.strings, palette_now(sh))
    }) else {
        return;
    };
    let (strings, pal) = started;
    unsafe {
        let dpi = GetDpiForSystem();
        let (w, h) = client_to_window(DEFAULT_SIZE, dpi as f32 / 96.0, dpi);
        let hwnd = CreateWindowExW(
            0,
            wide("MaterialMic.Window").as_ptr(),
            wide(strings.app).as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            w,
            h,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        let dpi = GetDpiForWindow(hwnd).max(96);
        let scale = dpi as f32 / 96.0;
        let (w, h) = client_to_window(DEFAULT_SIZE, scale, dpi);
        SetWindowPos(hwnd, null_mut(), 0, 0, w, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        let (cw, ch) = ((client.right - client.left).max(1) as u32, (client.bottom - client.top).max(1) as u32);
        let Some(canvas) = Canvas::new(cw, ch, scale) else {
            DestroyWindow(hwnd);
            return;
        };
        style_title_bar(hwnd, &pal);
        let win = Win {
            hwnd,
            canvas,
            ui: Ui::new(pal, strings),
            input: Input { mouse: (-100.0, -100.0), ..Input::default() },
            scale,
            hot: 0,
            hand: false,
            tracking: false,
            last_frame: Instant::now(),
        };
        with_shell(|sh| sh.win = Some(win));
        SetTimer(hwnd, TIMER_POLL, 100, None);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
    }
}

/// Dark or light title bar in the window's own colors (Windows 11 shows the colors; Windows 10 the mode).
unsafe fn style_title_bar(hwnd: HWND, pal: &Palette) {
    let dark: i32 = pal.dark as i32;
    DwmSetWindowAttribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const i32 as *const _, 4);
    let colorref = |c: [u8; 4]| c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16;
    let caption = colorref(pal.surface);
    let text = colorref(pal.on_surface);
    DwmSetWindowAttribute(hwnd, DWMWA_CAPTION_COLOR, &caption as *const u32 as *const _, 4);
    DwmSetWindowAttribute(hwnd, DWMWA_TEXT_COLOR, &text as *const u32 as *const _, 4);
}

fn close_window(hwnd: HWND) {
    // Take the window out first: destroying it sends messages that come back to us.
    let win = with_shell(|sh| sh.win.take()).flatten();
    unsafe {
        DestroyWindow(hwnd);
    }
    drop(win);
    trim_memory();
}

/// Runs one dry frame with the given mouse or keyboard change, does what was asked and repaints
/// if anything on screen changed.
fn pump(sh: &mut Shell, edit: impl FnOnce(&mut Input)) {
    let Some(win) = sh.win.as_mut() else { return };
    let now = Instant::now();
    win.input.dt = now.duration_since(win.last_frame).as_secs_f32().min(0.1);
    win.last_frame = now;
    win.input.now_ms = sh.start.elapsed().as_millis() as u64;
    edit(&mut win.input);
    win.canvas.set_dry(true);
    let out = win.ui.frame(&mut win.canvas, &sh.snap, &win.input);
    win.canvas.set_dry(false);
    win.input.pressed = false;
    win.input.released = false;
    win.input.wheel = 0.0;
    win.input.escape = false;
    let redraw = out.hot != win.hot || out.busy || out.animating || !out.actions.is_empty();
    win.hot = out.hot;
    win.hand = out.hand;
    let hwnd = win.hwnd;
    if !out.actions.is_empty() {
        for action in out.actions {
            sh.app.act(action);
        }
        sh.snap = sh.app.snapshot();
    }
    if redraw {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

fn paint(sh: &mut Shell, hdc: *mut core::ffi::c_void) {
    let Some(win) = sh.win.as_mut() else { return };
    let now = Instant::now();
    win.input.dt = now.duration_since(win.last_frame).as_secs_f32().min(0.1);
    win.last_frame = now;
    win.input.now_ms = sh.start.elapsed().as_millis() as u64;
    let out = win.ui.frame(&mut win.canvas, &sh.snap, &win.input);
    win.hand = out.hand;
    unsafe {
        if out.animating {
            SetTimer(win.hwnd, TIMER_ANIM, 16, None);
        } else {
            KillTimer(win.hwnd, TIMER_ANIM);
        }
    }
    let (w, h) = (win.canvas.width(), win.canvas.height());
    // The canvas holds red, green, blue; Windows wants blue, green, red.
    let pixels = win.canvas.pixels_mut();
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: w as i32,
        biHeight: -(h as i32),
        biPlanes: 1,
        biBitCount: 32,
        biCompression: 0,
        biSizeImage: 0,
        biXPelsPerMeter: 0,
        biYPelsPerMeter: 0,
        biClrUsed: 0,
        biClrImportant: 0,
    };
    unsafe {
        SetDIBitsToDevice(hdc, 0, 0, w, h, 0, 0, 0, h, pixels.as_ptr() as *const _, &info, 0);
    }
}

/// Every 100 ms: look for changes in the receiver, the theme and the accent color.
fn poll(sh: &mut Shell) {
    let Some(hwnd) = sh.win.as_ref().map(|w| w.hwnd) else { return };
    let snap = sh.app.snapshot();
    let mut changed = snap != sh.snap;
    sh.snap = snap;
    if sh.last_theme_check.elapsed() > Duration::from_secs(1) {
        sh.last_theme_check = Instant::now();
        let (dark, accent) = (crate::accent::apps_use_dark(), crate::accent::system_accent_rgb());
        if dark != sh.dark || accent != sh.accent {
            sh.dark = dark;
            sh.accent = accent;
            let pal = palette_now(sh);
            if let Some(win) = sh.win.as_mut() {
                win.ui.set_theme(pal);
                unsafe { style_title_bar(hwnd, &pal) };
            }
            changed = true;
        }
    }
    if changed && unsafe { IsIconic(hwnd) } == 0 {
        unsafe { InvalidateRect(hwnd, null(), 0) };
    }
}

unsafe extern "system" fn win_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_shell(|sh| paint(sh, hdc));
            EndPaint(hwnd, &ps);
            0
        }
        WM_ERASEBKGND => 1,
        WM_SIZE => {
            if wparam != SIZE_MINIMIZED {
                let (w, h) = (lo(lparam).max(1) as u32, hi(lparam).max(1) as u32);
                with_shell(|sh| {
                    if let Some(win) = sh.win.as_mut() {
                        let scale = win.scale;
                        win.canvas.resize(w, h, scale);
                    }
                });
                InvalidateRect(hwnd, null(), 0);
            }
            0
        }
        WM_GETMINMAXINFO => {
            let dpi = GetDpiForWindow(hwnd).max(96);
            let (w, h) = client_to_window(MIN_SIZE, dpi as f32 / 96.0, dpi);
            let info = lparam as *mut MINMAXINFO;
            if !info.is_null() {
                (*info).ptMinTrackSize = POINT { x: w, y: h };
            }
            0
        }
        WM_DPICHANGED => {
            let dpi = (wparam & 0xffff) as u32;
            with_shell(|sh| {
                if let Some(win) = sh.win.as_mut() {
                    win.scale = dpi as f32 / 96.0;
                }
            });
            let r = &*(lparam as *const RECT);
            SetWindowPos(hwnd, null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = (lo(lparam), hi(lparam));
            let mut track = false;
            with_shell(|sh| {
                let Some(win) = sh.win.as_mut() else { return };
                track = !win.tracking;
                win.tracking = true;
                let s = win.scale;
                pump(sh, |i| i.mouse = (x as f32 / s, y as f32 / s));
            });
            if track {
                let mut e = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut e);
            }
            0
        }
        WM_MOUSELEAVE => {
            with_shell(|sh| {
                if let Some(win) = sh.win.as_mut() {
                    win.tracking = false;
                }
                pump(sh, |i| i.mouse = (-100.0, -100.0));
            });
            0
        }
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with_shell(|sh| {
                let s = sh.win.as_ref().map(|w| w.scale).unwrap_or(1.0);
                let (x, y) = (lo(lparam) as f32 / s, hi(lparam) as f32 / s);
                pump(sh, |i| {
                    i.mouse = (x, y);
                    i.down = true;
                    i.pressed = true;
                });
            });
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            with_shell(|sh| {
                let s = sh.win.as_ref().map(|w| w.scale).unwrap_or(1.0);
                let (x, y) = (lo(lparam) as f32 / s, hi(lparam) as f32 / s);
                pump(sh, |i| {
                    i.mouse = (x, y);
                    i.down = false;
                    i.released = true;
                });
            });
            0
        }
        WM_MOUSEWHEEL => {
            let delta = hi(wparam as isize) as f32 / 120.0;
            let mut at = POINT { x: lo(lparam), y: hi(lparam) };
            ScreenToClient(hwnd, &mut at);
            with_shell(|sh| {
                let s = sh.win.as_ref().map(|w| w.scale).unwrap_or(1.0);
                pump(sh, |i| {
                    i.mouse = (at.x as f32 / s, at.y as f32 / s);
                    i.wheel = delta;
                });
            });
            0
        }
        WM_KEYDOWN => {
            if wparam == VK_ESCAPE {
                with_shell(|sh| pump(sh, |i| i.escape = true));
            }
            0
        }
        WM_SETCURSOR => {
            if lparam & 0xffff == HTCLIENT {
                let hand = with_shell(|sh| sh.win.as_ref().map(|w| w.hand)).flatten().unwrap_or(false);
                let id = if hand { IDC_HAND } else { IDC_ARROW };
                SetCursor(LoadCursorW(null_mut(), id as *const u16));
                return 1;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_TIMER => {
            match wparam {
                TIMER_POLL => {
                    with_shell(poll);
                }
                TIMER_ANIM => {
                    InvalidateRect(hwnd, null(), 0);
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            close_window(hwnd);
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// A Windows release build has no console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

//! Material Mic setup: installs, updates and (as `Uninstall.exe` in the install folder) removes the
//! receiver. The window is drawn like the app (see `materialmic::setup`); the work is in
//! `materialmic::setup_os`. `/S` runs without a window; `/uninstall` removes the app.

#[cfg(not(windows))]
fn main() {
    println!("The Material Mic installer is for Windows.");
}

#[cfg(windows)]
fn main() {
    win::run();
}

#[cfg(windows)]
mod win {
    use materialmic::gfx::Canvas;
    use materialmic::setup::{kind_for, Cmd, Kind, Lang, Setup, Step, SIZE};
    use materialmic::setup_os;
    use materialmic::theme::{self, Palette};
    use std::cell::RefCell;
    use std::ptr::{null, null_mut};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
    use windows_sys::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, ScreenToClient, SetDIBitsToDevice, BITMAPINFO, BITMAPINFOHEADER, PAINTSTRUCT};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SetProcessDpiAwarenessContext};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TrackMouseEvent, TRACKMOUSEEVENT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, GetSystemMetrics, KillTimer, LoadCursorW, LoadIconW,
        PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor, SetForegroundWindow, SetTimer, ShowWindow, TranslateMessage, MSG, WNDCLASSEXW,
    };

    const WM_DESTROY: u32 = 0x0002;
    const WM_PAINT: u32 = 0x000F;
    const WM_CLOSE: u32 = 0x0010;
    const WM_ERASEBKGND: u32 = 0x0014;
    const WM_SETCURSOR: u32 = 0x0020;
    const WM_NCHITTEST: u32 = 0x0084;
    const WM_KEYDOWN: u32 = 0x0100;
    const WM_TIMER: u32 = 0x0113;
    const WM_MOUSEMOVE: u32 = 0x0200;
    const WM_LBUTTONDOWN: u32 = 0x0201;
    const WM_LBUTTONUP: u32 = 0x0202;
    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_APP: u32 = 0x8000;
    const WS_POPUP: u32 = 0x8000_0000;
    const CS_DROPSHADOW: u32 = 0x0002_0000;
    const SW_SHOW: i32 = 5;
    const VK_ESCAPE: usize = 0x1B;
    const VK_RETURN: usize = 0x0D;
    const HTCLIENT: isize = 1;
    const HTCAPTION: isize = 2;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWCP_ROUND: i32 = 2;
    const TIMER: usize = 1;

    /// What the worker thread tells the window.
    #[derive(Default)]
    struct Shared {
        progress: f32,
        step: Option<Step>,
        result: Option<Result<bool, String>>,
    }

    struct App {
        hwnd: HWND,
        setup: Setup,
        canvas: Canvas,
        pal: Palette,
        scale: f32,
        last: Instant,
        timer: bool,
        hand: bool,
        tracking: bool,
        shared: Arc<Mutex<Shared>>,
    }

    thread_local! {
        static APP: RefCell<Option<App>> = const { RefCell::new(None) };
    }

    fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
        APP.with(|a| a.borrow_mut().as_mut().map(f))
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn language() -> Lang {
        let mut buffer = [0u16; 85];
        let len = unsafe { GetUserDefaultLocaleName(buffer.as_mut_ptr(), buffer.len() as i32) };
        if len > 1 {
            Lang::from_locale(&String::from_utf16_lossy(&buffer[..(len as usize - 1)]))
        } else {
            Lang::En
        }
    }

    fn as_uninstaller() -> bool {
        let named = std::env::current_exe()
            .ok()
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
            .map(|n| n.starts_with("uninstall"))
            .unwrap_or(false);
        named || std::env::args().any(|a| a.eq_ignore_ascii_case("/uninstall") || a == "--uninstall")
    }

    fn silent() -> bool {
        std::env::args().any(|a| a.eq_ignore_ascii_case("/S") || a == "--silent")
    }

    pub fn run() {
        let version = env!("CARGO_PKG_VERSION");
        let kind = if as_uninstaller() { Kind::Uninstall } else { kind_for(setup_os::installed_version().as_deref(), version) };
        if silent() {
            let ok = if kind == Kind::Uninstall {
                setup_os::uninstall(false, &|_, _| {}).is_ok()
            } else {
                setup_os::install(&setup_os::Options { cable: false }, &|_, _| {}).is_ok()
            };
            std::process::exit(if ok { 0 } else { 1 });
        }
        let offer = kind != Kind::Uninstall && !setup_os::cable_installed();
        unsafe { window(Setup::new(language(), kind, version, offer)) }
    }

    unsafe fn window(setup: Setup) {
        SetProcessDpiAwarenessContext(-4isize as _);
        let hinst = GetModuleHandleW(null());
        let name = wide("MaterialMic.Setup");
        let icon = LoadIconW(hinst, 1usize as *const u16);
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DROPSHADOW,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), 32512usize as *const u16),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: name.as_ptr(),
            hIconSm: icon,
        };
        RegisterClassExW(&class);

        let scale = (GetDpiForSystem().max(96)) as f32 / 96.0;
        let (w, h) = ((SIZE.0 * scale).round() as i32, (SIZE.1 * scale).round() as i32);
        let (sw, sh) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let title = wide("Material Mic");
        let hwnd = CreateWindowExW(0, name.as_ptr(), title.as_ptr(), WS_POPUP, (sw - w) / 2, (sh - h) / 2, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        let round = DWMWCP_ROUND;
        DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as *const _, 4);
        let Some(canvas) = Canvas::new(w as u32, h as u32, scale) else {
            DestroyWindow(hwnd);
            return;
        };
        let pal = theme::palette(materialmic::accent::system_accent_rgb(), materialmic::accent::apps_use_dark());
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                hwnd,
                setup,
                canvas,
                pal,
                scale,
                last: Instant::now(),
                timer: false,
                hand: false,
                tracking: false,
                shared: Arc::new(Mutex::new(Shared::default())),
            })
        });
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        InvalidateRect(hwnd, null(), 0);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    /// Does what the window asked for (never called while the app state is borrowed).
    unsafe fn run_cmd(hwnd: HWND, cmd: Cmd) {
        match cmd {
            Cmd::None => {}
            Cmd::Close => {
                DestroyWindow(hwnd);
            }
            Cmd::Retry => {
                with_app(|a| a.setup.retry());
                InvalidateRect(hwnd, null(), 0);
            }
            Cmd::Finish => {
                let launch = with_app(|a| a.setup.launch && a.setup.kind != Kind::Uninstall).unwrap_or(false);
                if launch {
                    setup_os::launch();
                }
                DestroyWindow(hwnd);
            }
            Cmd::Start => {
                let Some((kind, cable, wipe, shared)) = with_app(|a| {
                    a.setup.working();
                    *a.shared.lock().unwrap_or_else(|p| p.into_inner()) = Shared::default();
                    (a.setup.kind.clone(), a.setup.cable, a.setup.wipe, a.shared.clone())
                }) else {
                    return;
                };
                // The window handle is passed as a number: the worker only posts a message to it.
                let target = hwnd as isize;
                std::thread::spawn(move || {
                    let tell = |p: f32, s: Step| {
                        {
                            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                            sh.progress = p;
                            sh.step = Some(s);
                        }
                        unsafe { PostMessageW(target as HWND, WM_APP, 0, 0) };
                    };
                    let result = if kind == Kind::Uninstall {
                        setup_os::uninstall(wipe, &tell).map(|_| false)
                    } else {
                        setup_os::install(&setup_os::Options { cable }, &tell)
                    };
                    shared.lock().unwrap_or_else(|e| e.into_inner()).result = Some(result);
                    unsafe { PostMessageW(target as HWND, WM_APP, 0, 0) };
                });
                InvalidateRect(hwnd, null(), 0);
            }
        }
    }

    fn point(lparam: LPARAM, scale: f32) -> (f32, f32) {
        let x = (lparam & 0xffff) as u16 as i16 as f32;
        let y = ((lparam >> 16) & 0xffff) as u16 as i16 as f32;
        (x / scale, y / scale)
    }

    unsafe fn paint(hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        let again = with_app(|a| {
            let now = Instant::now();
            let dt = now.duration_since(a.last).as_secs_f32();
            a.last = now;
            let out = a.setup.frame(&mut a.canvas, &a.pal, dt);
            a.hand = out.hand;
            let (w, h) = (a.canvas.width(), a.canvas.height());
            // The canvas holds red, green, blue; Windows wants blue, green, red.
            let pixels = a.canvas.pixels_mut();
            for px in pixels.chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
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
            SetDIBitsToDevice(hdc, 0, 0, w, h, 0, 0, 0, h, pixels.as_ptr() as *const _, &info, 0);
            // Back to red, green, blue for the next picture.
            for px in a.canvas.pixels_mut().chunks_exact_mut(4) {
                px.swap(0, 2);
            }
            (out.animating, a.timer)
        });
        EndPaint(hwnd, &ps);
        if let Some((animating, running)) = again {
            // A picture every 16 ms only while something moves.
            if animating && !running {
                SetTimer(hwnd, TIMER, 16, None);
            } else if !animating && running {
                KillTimer(hwnd, TIMER);
            }
            with_app(|a| a.timer = animating);
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                paint(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_TIMER => {
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_APP => {
                with_app(|a| {
                    let sh = a.shared.lock().unwrap_or_else(|p| p.into_inner());
                    a.setup.progress = sh.progress;
                    a.setup.step = sh.step;
                    match &sh.result {
                        Some(Ok(opened)) => {
                            a.setup.cable_opened = *opened;
                            a.setup.done();
                        }
                        Some(Err(why)) => a.setup.failed(why),
                        None => {}
                    }
                });
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_NCHITTEST => {
                let mut p = POINT { x: (lparam & 0xffff) as u16 as i16 as i32, y: ((lparam >> 16) & 0xffff) as u16 as i16 as i32 };
                ScreenToClient(hwnd, &mut p);
                let caption = with_app(|a| a.setup.is_caption((p.x as f32 / a.scale, p.y as f32 / a.scale))).unwrap_or(false);
                if caption {
                    HTCAPTION
                } else {
                    HTCLIENT
                }
            }
            WM_SETCURSOR => {
                let hand = with_app(|a| a.hand).unwrap_or(false);
                if hand && (lparam & 0xffff) as isize == HTCLIENT {
                    SetCursor(LoadCursorW(null_mut(), 32649usize as *const u16));
                    return 1;
                }
                DefWindowProcW(hwnd, msg, wparam, lparam)
            }
            WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP => {
                let down = msg == WM_LBUTTONDOWN || (msg == WM_MOUSEMOVE && wparam & 1 != 0);
                if msg == WM_LBUTTONDOWN {
                    SetCapture(hwnd);
                } else if msg == WM_LBUTTONUP {
                    ReleaseCapture();
                }
                let cmd = with_app(|a| {
                    if !a.tracking {
                        let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: 2, hwndTrack: hwnd, dwHoverTime: 0 };
                        TrackMouseEvent(&mut t);
                        a.tracking = true;
                    }
                    a.setup.pointer(point(lparam, a.scale), down)
                })
                .unwrap_or(Cmd::None);
                InvalidateRect(hwnd, null(), 0);
                run_cmd(hwnd, cmd);
                0
            }
            WM_MOUSELEAVE => {
                with_app(|a| {
                    a.tracking = false;
                    a.setup.leave();
                });
                InvalidateRect(hwnd, null(), 0);
                0
            }
            WM_KEYDOWN => {
                let cmd = with_app(|a| match wparam {
                    VK_ESCAPE => a.setup.escape(),
                    VK_RETURN => a.setup.enter(),
                    _ => Cmd::None,
                })
                .unwrap_or(Cmd::None);
                run_cmd(hwnd, cmd);
                0
            }
            WM_CLOSE => {
                // The window's own close (Alt+F4) follows the same rule as the X.
                if with_app(|a| a.setup.can_close()).unwrap_or(true) {
                    DestroyWindow(hwnd);
                }
                0
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    #[allow(dead_code)]
    fn unused(_: RECT) {}
}

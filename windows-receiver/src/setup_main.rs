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
    use materialmic::gfx::{with_alpha, Canvas, Rect};
    use materialmic::setup::{kind_for, Cmd, Kind, Lang, Setup, Step, SIZE};
    use materialmic::setup_os;
    use materialmic::theme::{self, Palette};
    use std::cell::RefCell;
    use std::os::windows::process::CommandExt;
    use std::ptr::{null, null_mut};
    use std::sync::{Arc, Mutex};
    use std::time::Instant;
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE as WinSize, WPARAM};
    use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint, GetDC, ReleaseDC, ScreenToClient, SelectObject, BITMAPINFO,
        BITMAPINFOHEADER, BLENDFUNCTION, PAINTSTRUCT,
    };
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::HiDpi::{GetDpiForSystem, SetProcessDpiAwarenessContext};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TRACKMOUSEEVENT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, GetMessageW, GetSystemMetrics, GetWindowRect, KillTimer, LoadCursorW, LoadIconW,
        PostMessageW, PostQuitMessage, RegisterClassExW, SetCursor, SetForegroundWindow, SetTimer, ShowWindow, TranslateMessage, UpdateLayeredWindow,
        MSG, WNDCLASSEXW,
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
    /// The person picked a folder (or cancelled).
    const WM_PICKED: u32 = WM_APP + 1;
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_LAYERED: u32 = 0x0008_0000;
    const WS_EX_TRANSPARENT: u32 = 0x0000_0020;
    const WS_EX_TOPMOST: u32 = 0x0000_0008;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
    const SW_HIDE: i32 = 0;
    const SW_SHOWNOACTIVATE: i32 = 4;
    const SW_SHOW: i32 = 5;
    const VK_TAB: usize = 0x09;
    const VK_SPACE: usize = 0x20;
    const VK_SHIFT: i32 = 0x10;
    const VK_ESCAPE: usize = 0x1B;
    const VK_RETURN: usize = 0x0D;
    const HTCLIENT: isize = 1;
    const HTCAPTION: isize = 2;
    const TIMER: usize = 1;
    /// The room around the card area (logical pixels): the shadow, and where confetti flies.
    const EDGE: f32 = materialmic::setup::MARGIN;
    const OPEN_SECS: f32 = 0.42;
    const CLOSE_SECS: f32 = 0.16;

    /// What the worker thread tells the window.
    #[derive(Default)]
    struct Shared {
        progress: f32,
        step: Option<Step>,
        result: Option<Result<materialmic::cable::Outcome, String>>,
        folder: Option<String>,
        /// The VB-CABLE install has ended (it runs next to the others).
        cable_done: bool,
        /// The folder dialog is open.
        picking: bool,
    }

    struct App {
        hwnd: HWND,
        setup: Setup,
        canvas: Canvas,
        pal: Palette,
        scale: f32,
        last: Instant,
        born: Instant,
        closing: Option<Instant>,
        origin: (i32, i32),
        /// The transparent layer the confetti flies in (over the desktop, clicks go through it).
        overlay: HWND,
        overlay_shown: bool,
        /// The timer now running, in milliseconds (0: none).
        timer: u32,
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

    fn strong_flag() -> bool {
        std::env::args().any(|a| a.eq_ignore_ascii_case("/strong"))
    }
    fn silent() -> bool {
        std::env::args().any(|a| a.eq_ignore_ascii_case("/S") || a == "--silent")
    }

    pub fn run() {
        let version = env!("CARGO_PKG_VERSION");
        // One setup at a time (installing and uninstalling too): bring the open one forward instead.
        if materialmic::single::another_is_running("Local\\MaterialMic.Setup") {
            unsafe {
                let found = FindWindowW(wide("MaterialMic.Setup").as_ptr(), null());
                if !found.is_null() {
                    ShowWindow(found, 9);
                    SetForegroundWindow(found);
                }
            }
            return;
        }
        let kind = if as_uninstaller() { Kind::Uninstall } else { kind_for(setup_os::installed_version().as_deref(), version) };
        if silent() {
            let ok = if kind == Kind::Uninstall {
                setup_os::uninstall(false, &|_, _| {}).is_ok()
            } else {
                setup_os::install(&setup_os::Options { cable: false, desktop: None, autostart: None, update_mode: None, strong: strong_flag() || setup_os::installed_strong() }, &|_, _| {}).is_ok()
            };
            // An update started by the app itself opens it again (in the tray, like at Windows start).
            if ok && kind != Kind::Uninstall && std::env::args().any(|a| a.eq_ignore_ascii_case("/launch")) {
                setup_os::launch_in_tray();
            }
            std::process::exit(if ok { 0 } else { 1 });
        }
        let offer = kind != Kind::Uninstall && !setup_os::cable_installed();
        let mut setup = Setup::new(language(), kind, version, offer);
        setup.dir = setup_os::install_dir().display().to_string();
        setup.shortcut_exists = setup_os::start_menu_link().exists();
        // An update offers to open the app again only if it was open.
        setup.was_running = materialmic::winshell::is_running();
        setup.strong_installed = setup_os::installed_strong();
        setup.strong = setup.strong_installed || strong_flag();
        if matches!(setup.kind, Kind::Update(_) | Kind::Reinstall | Kind::Downgrade(_)) {
            setup.launch = setup.was_running;
        }
        unsafe { window(setup) }
    }

    unsafe fn window(setup: Setup) {
        SetProcessDpiAwarenessContext(-4isize as _);
        let hinst = GetModuleHandleW(null());
        let name = wide("MaterialMic.Setup");
        let icon = LoadIconW(hinst, 1usize as *const u16);
        let class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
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

        // The window is a little bigger than the card: the margin holds its shadow.
        let scale = (GetDpiForSystem().max(96)) as f32 / 96.0;
        let (w, h) = (((SIZE.0 + 2.0 * EDGE) * scale).round() as i32, ((SIZE.1 + 2.0 * EDGE) * scale).round() as i32);
        let (sw, sh) = (GetSystemMetrics(0), GetSystemMetrics(1));
        let origin = ((sw - w) / 2, (sh - h) / 2);
        let title = wide("Material Mic");
        let hwnd = CreateWindowExW(WS_EX_LAYERED, name.as_ptr(), title.as_ptr(), WS_POPUP, origin.0, origin.1, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        let Some(canvas) = Canvas::new(w as u32, h as u32, scale) else {
            DestroyWindow(hwnd);
            return;
        };
        // The confetti layer: invisible and click-through until there is confetti.
        let layer = wide("MaterialMic.Confetti");
        let overlay_class = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(DefWindowProcW),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: layer.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&overlay_class);
        let overlay = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            layer.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        let mut setup = setup;
        // Without the layer the confetti stays inside the window, as before.
        setup.external_confetti = !overlay.is_null();
        let pal = theme::palette(materialmic::accent::system_accent_rgb(), materialmic::accent::apps_use_dark());
        APP.with(|a| {
            *a.borrow_mut() = Some(App {
                hwnd,
                setup,
                canvas,
                pal,
                scale,
                last: Instant::now(),
                born: Instant::now(),
                closing: None,
                origin,
                overlay,
                overlay_shown: false,
                timer: 0,
                hand: false,
                tracking: false,
                shared: Arc::new(Mutex::new(Shared::default())),
            })
        });
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        draw(hwnd);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    /// Asks for a picture soon (one timer at a time, so a stream of mouse moves does not starve it).
    unsafe fn request(hwnd: HWND) {
        let start = with_app(|a| {
            let start = a.timer == 0;
            if start {
                a.timer = 15;
            }
            start
        })
        .unwrap_or(false);
        if start {
            SetTimer(hwnd, TIMER, 15, None);
        }
    }

    /// The window fades and slides away, then goes.
    unsafe fn begin_close(hwnd: HWND) {
        with_app(|a| {
            if a.closing.is_none() {
                a.closing = Some(Instant::now());
            }
        });
        request(hwnd);
    }

    /// Does what the window asked for (never called while the app state is borrowed).
    unsafe fn run_cmd(hwnd: HWND, cmd: Cmd) {
        match cmd {
            Cmd::None => {}
            Cmd::Close => begin_close(hwnd),
            Cmd::Retry => {
                with_app(|a| a.setup.retry());
                request(hwnd);
            }
            Cmd::Finish => {
                let launch = with_app(|a| a.setup.launch && a.setup.kind != Kind::Uninstall).unwrap_or(false);
                if launch {
                    setup_os::launch();
                }
                begin_close(hwnd);
            }
            Cmd::Restart => {
                // The rest of the VB-CABLE setup (and the app) comes back at the next sign-in.
                let _ = std::process::Command::new("shutdown.exe").args(["/r", "/t", "8"]).creation_flags(0x0800_0000).spawn();
                begin_close(hwnd);
            }
            Cmd::PickFolder => {
                let Some((start, shared, lang_pt)) = with_app(|a| (a.setup.dir.clone(), a.shared.clone(), a.setup.lang == Lang::Pt)) else { return };
                {
                    let mut sh = shared.lock().unwrap_or_else(|p| p.into_inner());
                    if sh.picking {
                        return;
                    }
                    sh.picking = true;
                }
                let target = hwnd as isize;
                std::thread::spawn(move || {
                    // Starts in the folder above "Material Mic".
                    let start = std::path::Path::new(&start).parent().map(|p| p.to_path_buf()).unwrap_or_default();
                    let (title, ok) = if lang_pt { ("Escolha onde instalar", "Escolher") } else { ("Choose where to install", "Choose") };
                    let picked = setup_os::pick_folder(&start, target, title, ok);
                    {
                        let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                        sh.picking = false;
                        sh.folder = picked.map(|p| p.display().to_string());
                    }
                    unsafe { PostMessageW(target as HWND, WM_PICKED, 0, 0) };
                });
            }
            Cmd::Start => {
                let Some((kind, cable, wipe, desktop, autostart, update_mode, strong, dir, shared)) = with_app(|a| {
                    a.setup.working();
                    {
                        // A new run, but the folder dialog (if it is open) stays counted.
                        let mut sh = a.shared.lock().unwrap_or_else(|p| p.into_inner());
                        let picking = sh.picking;
                        *sh = Shared::default();
                        sh.picking = picking;
                    }
                    let first = a.setup.kind == Kind::Install;
                    (a.setup.kind.clone(), a.setup.cable, a.setup.wipe, first.then_some(a.setup.desktop), first.then_some(a.setup.autostart), first.then_some(if a.setup.auto_update { materialmic::update::Mode::Auto } else { materialmic::update::Mode::Notify }), a.setup.strong, a.setup.dir.clone(), a.shared.clone())
                }) else {
                    return;
                };
                if kind == Kind::Install {
                    setup_os::set_install_dir(std::path::Path::new(&dir));
                }
                // The window handle is passed as a number: the worker only posts a message to it.
                let target = hwnd as isize;
                std::thread::spawn(move || {
                    let tell = |p: f32, s: Step| {
                        {
                            let mut sh = shared.lock().unwrap_or_else(|e| e.into_inner());
                            if s == Step::CableDone {
                                sh.cable_done = true;
                            } else {
                                sh.progress = p;
                                sh.step = Some(s);
                            }
                        }
                        unsafe { PostMessageW(target as HWND, WM_APP, 0, 0) };
                    };
                    let result = if kind == Kind::Uninstall {
                        setup_os::uninstall(wipe, &tell).map(|_| materialmic::cable::Outcome::None)
                    } else {
                        setup_os::install(&setup_os::Options { cable, desktop, autostart, update_mode, strong }, &tell)
                    };
                    shared.lock().unwrap_or_else(|e| e.into_inner()).result = Some(result);
                    unsafe { PostMessageW(target as HWND, WM_APP, 0, 0) };
                });
                request(hwnd);
            }
        }
    }

    /// A point in the window's pixels as a point on the card (logical pixels).
    fn card_point(x: f32, y: f32, scale: f32) -> (f32, f32) {
        (x / scale - EDGE, y / scale - EDGE)
    }

    fn point(lparam: LPARAM, scale: f32) -> (f32, f32) {
        let x = (lparam & 0xffff) as u16 as i16 as f32;
        let y = ((lparam >> 16) & 0xffff) as u16 as i16 as f32;
        card_point(x, y, scale)
    }

    /// Hands a picture (red, green, blue, alpha; premultiplied) to a layered window, at a place on
    /// the screen (or where it already is) and with an overall opacity.
    unsafe fn present(hwnd: HWND, pixels: &mut [u8], w: u32, h: u32, at: Option<POINT>, alpha: f32) {
        // The canvas holds red, green, blue; Windows wants blue, green, red.
        for px in pixels.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        let screen = GetDC(null_mut());
        let memory = CreateCompatibleDC(screen);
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
        let mut bits: *mut core::ffi::c_void = null_mut();
        let bitmap = CreateDIBSection(screen, &info, 0, &mut bits, null_mut(), 0);
        if !bitmap.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
            let old = SelectObject(memory, bitmap);
            let size = WinSize { cx: w as i32, cy: h as i32 };
            let source = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (alpha.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: 1 };
            let dest = at.as_ref().map(|p| p as *const POINT).unwrap_or(null());
            UpdateLayeredWindow(hwnd, screen, dest, &size, memory, &source, 0, &blend, 2);
            SelectObject(memory, old);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
    }

    /// Draws one picture and hands it to Windows.
    unsafe fn draw(hwnd: HWND) {
        let mut done = false;
        let again = with_app(|a| {
            let now = Instant::now();
            let dt = now.duration_since(a.last).as_secs_f32();
            a.last = now;
            let scale = a.scale;

            // Opening: the window rises with a small bounce; closing: it sinks and fades.
            let open = (a.born.elapsed().as_secs_f32() / OPEN_SECS).clamp(0.0, 1.0);
            let back = {
                let c1 = 1.5;
                1.0 + (c1 + 1.0) * (open - 1.0).powi(3) + c1 * (open - 1.0).powi(2)
            };
            // The person can drag the window: where it is now is where the confetti layer is placed
            // from (while it opens or closes, the program itself moves it, so it is left alone).
            if open >= 1.0 && a.closing.is_none() {
                let mut r: RECT = std::mem::zeroed();
                if GetWindowRect(a.hwnd, &mut r) != 0 {
                    let (dx, dy) = ((r.left - a.origin.0) as f32 / scale, (r.top - a.origin.1) as f32 / scale);
                    if dx != 0.0 || dy != 0.0 {
                        // The confetti already in the air stays on the screen, the window leaves it.
                        a.setup.window_moved(dx, dy);
                    }
                    a.origin = (r.left, r.top);
                }
            }
            let mut alpha = (open * 1.8).clamp(0.0, 1.0);
            let mut slide = (1.0 - back) * 36.0;
            let mut leaving = false;
            if let Some(since) = a.closing {
                let gone = (since.elapsed().as_secs_f32() / CLOSE_SECS).clamp(0.0, 1.0);
                if gone >= 1.0 {
                    done = true;
                    return 0;
                }
                alpha *= (1.0 - gone).powi(2);
                slide += gone * 14.0;
                leaving = true;
            }

            // The shadow, then the card.
            a.canvas.clear([0, 0, 0, 0]);
            // (The card draws its own shadow, and sits in the middle of the area.)
            a.canvas.set_offset(EDGE, EDGE);
            let out = a.setup.frame(&mut a.canvas, &a.pal, dt);
            a.canvas.set_offset(0.0, 0.0);
            a.hand = out.hand;
            let _ = with_alpha;

            let (w, h) = (a.canvas.width(), a.canvas.height());
            let at = if open < 1.0 || leaving { Some(POINT { x: a.origin.0, y: a.origin.1 + (slide * scale) as i32 }) } else { None };
            present(a.hwnd, a.canvas.pixels_mut(), w, h, at, alpha);

            // The confetti: its own layer over the desktop, only as big as the pieces are spread.
            if a.setup.external_confetti {
                match a.setup.confetti_picture(&a.pal, scale) {
                    Some((bx, by, mut picture)) => {
                        let at = POINT {
                            x: a.origin.0 + ((EDGE + bx) * scale).round() as i32,
                            y: a.origin.1 + ((EDGE + by + slide) * scale).round() as i32,
                        };
                        let (pw, ph) = (picture.width(), picture.height());
                        present(a.overlay, picture.pixels_mut(), pw, ph, Some(at), alpha);
                        if !a.overlay_shown {
                            ShowWindow(a.overlay, SW_SHOWNOACTIVATE);
                            a.overlay_shown = true;
                        }
                    }
                    None => {
                        if a.overlay_shown {
                            ShowWindow(a.overlay, SW_HIDE);
                            a.overlay_shown = false;
                        }
                    }
                }
            }
            // 15 ms while something moves; at rest a slow clock (the shapes turn now and then).
            if out.animating || open < 1.0 || leaving {
                15
            } else if out.tick {
                100
            } else {
                0
            }
        });
        if done {
            DestroyWindow(hwnd);
            return;
        }
        let (change, wanted) = with_app(|a| {
            let wanted = again.unwrap_or(0);
            let change = wanted != a.timer;
            a.timer = wanted;
            (change, wanted)
        })
        .unwrap_or((false, 0));
        if change {
            if wanted == 0 {
                KillTimer(hwnd, TIMER);
            } else {
                SetTimer(hwnd, TIMER, wanted, None);
            }
        }
    }

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps: PAINTSTRUCT = std::mem::zeroed();
                BeginPaint(hwnd, &mut ps);
                EndPaint(hwnd, &ps);
                draw(hwnd);
                0
            }
            WM_ERASEBKGND => 1,
            WM_TIMER => {
                draw(hwnd);
                0
            }
            WM_APP => {
                with_app(|a| {
                    let sh = a.shared.lock().unwrap_or_else(|p| p.into_inner());
                    a.setup.progress = sh.progress;
                    a.setup.step = sh.step;
                    a.setup.cable_done = sh.cable_done;
                    match &sh.result {
                        Some(Ok(cable)) => {
                            a.setup.cable_result = *cable;
                            a.setup.strong_failed = materialmic::update::STRONG_FAILED.load(std::sync::atomic::Ordering::Relaxed);
                            a.setup.done();
                        }
                        Some(Err(why)) => a.setup.failed(why),
                        None => {}
                    }
                });
                request(hwnd);
                0
            }
            WM_PICKED => {
                with_app(|a| {
                    let folder = a.shared.lock().unwrap_or_else(|p| p.into_inner()).folder.take();
                    if let Some(folder) = folder {
                        a.setup.set_dir(&folder);
                    }
                });
                request(hwnd);
                0
            }
            WM_NCHITTEST => {
                let mut p = POINT { x: (lparam & 0xffff) as u16 as i16 as i32, y: ((lparam >> 16) & 0xffff) as u16 as i16 as i32 };
                ScreenToClient(hwnd, &mut p);
                let caption = with_app(|a| {
                    let c = card_point(p.x as f32, p.y as f32, a.scale);
                    a.setup.is_caption(c)
                })
                .unwrap_or(false);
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
                request(hwnd);
                run_cmd(hwnd, cmd);
                0
            }
            WM_MOUSELEAVE => {
                with_app(|a| {
                    a.tracking = false;
                    a.setup.leave();
                });
                request(hwnd);
                0
            }
            WM_KEYDOWN => {
                let cmd = with_app(|a| match wparam {
                    VK_ESCAPE => a.setup.escape(),
                    VK_RETURN => a.setup.enter(),
                    VK_SPACE => a.setup.space(),
                    VK_TAB => {
                        a.setup.tab(GetKeyState(VK_SHIFT) < 0);
                        Cmd::None
                    }
                    _ => Cmd::None,
                })
                .unwrap_or(Cmd::None);
                request(hwnd);
                run_cmd(hwnd, cmd);
                0
            }
            WM_CLOSE => {
                // The window's own close (Alt+F4) follows the same rule as the X.
                let cmd = with_app(|a| a.setup.close_cmd()).unwrap_or(Cmd::Close);
                run_cmd(hwnd, cmd);
                0
            }
            WM_DESTROY => {
                with_app(|a| {
                    if !a.overlay.is_null() {
                        DestroyWindow(a.overlay);
                    }
                });
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }
}

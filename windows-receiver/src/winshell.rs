//! The Windows side: the window, the tray icon and the message loop (Windows only).
//!
//! The window is a plain Win32 window. The picture is drawn by `ui` into a memory buffer and
//! copied to the window; there is no web view, no GPU and no UI toolkit. While the window is
//! closed it does not exist at all, so only the tray icon and the audio remain in memory.

use crate::app::{App, Snapshot};
use crate::gfx::Canvas;
use crate::strings::{self, Strings};
use crate::theme::{self, Palette};
use crate::ui::{Input, MenuCmd, Ui, WindowCmd, DEFAULT_SIZE, MENU_H, MENU_SHADOW, MENU_W, MIN_SIZE};
use std::cell::RefCell;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Globalization::GetUserDefaultLocaleName;
use windows_sys::Win32::Graphics::Dwm::{DwmExtendFrameIntoClientArea, DwmFlush, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint, GetDC, GetMonitorInfoW,
    InvalidateRect, MonitorFromPoint, MonitorFromWindow, ReleaseDC, ScreenToClient, SelectObject, SetDIBitsToDevice, BITMAPINFO,
    BITMAPINFOHEADER, BLENDFUNCTION, MONITORINFO, PAINTSTRUCT,
};
use windows_sys::Win32::Media::Audio::PlaySoundW;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThreadId};
use windows_sys::Win32::UI::HiDpi::{
    GetDpiForMonitor, GetDpiForSystem, GetDpiForWindow, GetSystemMetricsForDpi, SetProcessDpiAwarenessContext,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::Shell::{Shell_NotifyIconW, NOTIFYICONDATAW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, CreateIcon, DestroyIcon, PeekMessageW, PostThreadMessageW, SendMessageW, GetClassNameW, GetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW, GetClientRect,
    FindWindowW, GetCursorPos, GetMessageW, GetWindowRect, IsIconic, IsWindowVisible, IsZoomed, KillTimer, LoadCursorW, PostMessageW, PostQuitMessage,
    RegisterClassExW, RegisterWindowMessageW, SetCursor, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow,
    SetWindowsHookExW, SystemParametersInfoW, TranslateMessage, UnhookWindowsHookEx, MSLLHOOKSTRUCT, UpdateLayeredWindow, UpdateLayeredWindowIndirect, UPDATELAYEREDWINDOWINFO, MINMAXINFO, MSG, NCCALCSIZE_PARAMS, WNDCLASSEXW,
};

// Windows constants, written here so their types are never in doubt.
const WM_DESTROY: u32 = 0x0002;
const WM_SIZE: u32 = 0x0005;
const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_QUERYENDSESSION: u32 = 0x0011;
const WM_ENDSESSION: u32 = 0x0016;
const WM_COMMAND: u32 = 0x0111;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_SETCURSOR: u32 = 0x0020;
const WM_NCCALCSIZE: u32 = 0x0083;
const WM_NCHITTEST: u32 = 0x0084;
const WM_KEYDOWN: u32 = 0x0100;
const WM_CHAR: u32 = 0x0102;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WM_SYSCOMMAND: u32 = 0x0112;
const WM_TIMER: u32 = 0x0113;
const WM_HOTKEY: u32 = 0x0312;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MBUTTONDOWN: u32 = 0x0207;
const WM_XBUTTONDOWN: u32 = 0x020B;
const WM_MOUSEWHEEL: u32 = 0x020A;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_DPICHANGED: u32 = 0x02E0;
const WM_APP: u32 = 0x8000;
const WM_TRAY: u32 = WM_APP + 1;
const WM_SHOW_WINDOW: u32 = WM_APP + 2;
const WM_MUTE_CHANGED: u32 = WM_APP + 3;
/// Sent by the frame clock once per screen refresh while something is animating.
const WM_FRAME: u32 = WM_APP + 4;
/// A phone connected (1) or went away (0).
const WM_LINK_CHANGED: u32 = WM_APP + 5;
/// Draw the experimental (layered) window now.
const WM_PAINT_NOW: u32 = WM_APP + 6;
/// The rounded window did not work: go back to the plain one.
const WM_LAYERED_FAILED: u32 = WM_APP + 7;
/// Open the main window again (its style was changed in the preferences).
const WM_REOPEN_WINDOW: u32 = WM_APP + 8;
const WS_OVERLAPPEDWINDOW: u32 = 0x00CF_0000;
const WS_POPUP: u32 = 0x8000_0000;
const WS_EX_TOPMOST: u32 = 0x0000_0008;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;
const WS_EX_LAYERED: u32 = 0x0008_0000;
const CW_USEDEFAULT: i32 = i32::MIN;
const SW_SHOW: i32 = 5;
const SW_RESTORE: i32 = 9;
const SIZE_MINIMIZED: usize = 1;
const SIZE_MAXIMIZED: usize = 2;
const SC_MINIMIZE: usize = 0xF020;
const SC_MAXIMIZE: usize = 0xF030;
const SC_RESTORE: usize = 0xF120;
const HTCLIENT: isize = 1;
const HTCAPTION: isize = 2;
const HTLEFT: isize = 10;
const HTRIGHT: isize = 11;
const HTTOP: isize = 12;
const HTTOPLEFT: isize = 13;
const HTTOPRIGHT: isize = 14;
const HTBOTTOM: isize = 15;
const HTBOTTOMLEFT: isize = 16;
const HTBOTTOMRIGHT: isize = 17;
const VK_ESCAPE: u32 = 0x1B;
const TME_LEAVE: u32 = 2;
const IDC_ARROW: usize = 32512;
const IDC_HAND: usize = 32649;
const SWP_NOMOVE: u32 = 0x0002;
const SWP_NOZORDER: u32 = 0x0004;
const SWP_NOSIZE: u32 = 0x0001;
const SWP_NOACTIVATE: u32 = 0x0010;
const SWP_FRAMECHANGED: u32 = 0x0020;
const NIM_ADD: u32 = 0;
const NIM_MODIFY: u32 = 1;
const NIM_DELETE: u32 = 2;
const WM_SETICON: u32 = 0x0080;
const SM_CXICON: i32 = 11;
const SM_CXSMICON: i32 = 49;
const NIF_MESSAGE: u32 = 1;
const NIF_ICON: u32 = 2;
const NIF_TIP: u32 = 4;
const HWND_MESSAGE: isize = -3;
const TIMER_POLL: usize = 1;
const TIMER_ANIM: usize = 2;
const TIMER_METER: usize = 3;
const TIMER_MENU_WATCH: usize = 4;
/// Frames for things that turn slowly (the logo): about 30 a second.
const TIMER_LOGO: usize = 5;
/// The tray window: moves the tray icon (about 12 frames a second while it turns, else every 2 s).
const TIMER_BEACON: usize = 6;
const TIMER_TRIM: usize = 10;
/// Looks at the mouse a moment after it moved (see `WM_MOUSEMOVE`).
const TIMER_MOVE: usize = 11;
/// Least time between two looks at the mouse of the main window.
const MOVE_EVERY_MS: u128 = 7;
const SW_SHOWNOACTIVATE: i32 = 4;
const MOD_NOREPEAT: u32 = 0x4000;
const WH_MOUSE_LL: i32 = 14;
const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;
const SPI_GETFONTSMOOTHING: u32 = 0x004A;
const SPI_GETFONTSMOOTHINGTYPE: u32 = 0x200A;
const FE_FONTSMOOTHINGCLEARTYPE: u32 = 2;
const SM_CXSIZEFRAME: i32 = 32;
const SM_CYSIZEFRAME: i32 = 33;
const SM_CXPADDEDBORDER: i32 = 92;
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWCP_ROUND: i32 = 2;
/// Width, in logical pixels, of the invisible band along the edges that resizes the window.
const RESIZE_BAND: f32 = 6.0;

#[repr(C)]
struct Margins {
    left: i32,
    right: i32,
    top: i32,
    bottom: i32,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// The main window is the experimental kind (it is never invalidated; it is drawn on request).
static LAYERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static PAINT_QUEUED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Asks for the main window to be drawn again.
fn invalidate(hwnd: HWND) {
    unsafe {
        if LAYERED.load(Ordering::Relaxed) {
            if !PAINT_QUEUED.swap(true, Ordering::Relaxed) {
                PostMessageW(hwnd, WM_PAINT_NOW, 0, 0);
            }
        } else {
            InvalidateRect(hwnd, null(), 0);
        }
    }
}

/// Started with `--classic`: the plain Windows window, whatever the preferences say.
fn classic_forced() -> bool {
    SESSION_CLASSIC.load(Ordering::Relaxed) || std::env::args().any(|a| a == "--classic")
}

/// The rounded window failed to show up during this run (a game taking the screen, a graphics
/// driver busy): the plain one is used until the program is started again, but nothing is saved,
/// so the next start tries the rounded one again.
static LAYERED_FAILS: AtomicU32 = AtomicU32::new(0);
static SESSION_CLASSIC: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
    /// The last frame drawn was still moving (so the time since it is real animation time).
    animating: bool,
    /// Menu only: when it opened and where it ends up (for the opening animation).
    born: Instant,
    origin: (i32, i32),
    /// Menu only: set when it started to close (it fades out before it goes away).
    closing: Option<Instant>,
    /// The frame clock, while something is animating (see `drive`).
    clock: Option<(Arc<std::sync::atomic::AtomicBool>, Arc<std::sync::atomic::AtomicU32>)>,
    /// The main window only: the experimental kind, drawn by us with per-pixel transparency.
    layered: bool,
    /// The experimental window has shown a picture at least once.
    painted: bool,
    /// The slow frame timer is running (see `TIMER_LOGO`).
    ticking: bool,
    /// The last frame showed something that follows the sound (drawn about 60 times a second).
    live: bool,
    /// When the input was last looked at because of the mouse moving, and whether a move is
    /// waiting for that (see `WM_MOUSEMOVE`).
    last_move: Instant,
    move_pending: bool,
}

impl Drop for Win {
    fn drop(&mut self) {
        if let Some((run, _)) = self.clock.take() {
            run.store(false, Ordering::Relaxed);
        }
    }
}

/// Starts or stops the frame clock of a window. While something moves, a helper thread waits for
/// each screen refresh (so frames come at the display's pace, which a plain timer cannot do) and
/// tells the window to draw the next step. When everything is still, nothing runs.
fn drive(win: &mut Win, animating: bool, gap_ms: u32) {
    if animating {
        if let Some((_, gap)) = &win.clock {
            gap.store(gap_ms, Ordering::Relaxed);
            return;
        }
        let run = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let gap = Arc::new(std::sync::atomic::AtomicU32::new(gap_ms));
        win.clock = Some((run.clone(), gap.clone()));
        let hwnd = win.hwnd as isize;
        std::thread::spawn(move || {
            let mut last = Instant::now() - Duration::from_secs(1);
            while run.load(Ordering::Relaxed) {
                unsafe {
                    if DwmFlush() != 0 {
                        std::thread::sleep(Duration::from_millis(16));
                    }
                    if run.load(Ordering::Relaxed) {
                        // Slow animations (the level meter, a window nobody is looking at) skip
                        // refreshes: no need to draw 144 times a second for them.
                        let wait = gap.load(Ordering::Relaxed) as u128;
                        if last.elapsed().as_millis() + 4 >= wait {
                            last = Instant::now();
                            PostMessageW(hwnd as HWND, WM_FRAME, 0, 0);
                        }
                    }
                }
            }
        });
    } else if let Some((run, _)) = win.clock.take() {
        run.store(false, Ordering::Relaxed);
    }
}

/// How the frame clock should run after a frame: whether at all, and the least time between
/// frames. Real animation runs at the screen's pace (a little slower when another program has
/// the focus); the level meter alone needs about 30 a second, and about 10 when unfocused.
fn pace(win: &Win, out: &crate::ui::FrameOut, extra: bool) -> (bool, u32) {
    let moving = out.animating || extra;
    if moving {
        (true, if win.input.unfocused { 33 } else { 0 })
    } else if out.live {
        // A picture that follows the sound: 60 a second is smooth, and more is wasted.
        (true, if win.input.unfocused { 100 } else { 16 })
    } else if out.light {
        (true, if win.input.unfocused { 100 } else { 33 })
    } else {
        (false, 0)
    }
}

/// Starts or stops the slow frame timer of the main window.
fn ticking(win: &mut Win, slow: bool) {
    if slow != win.ticking {
        win.ticking = slow;
        unsafe {
            if slow {
                SetTimer(win.hwnd, TIMER_LOGO, 33, None);
            } else {
                KillTimer(win.hwnd, TIMER_LOGO);
            }
        }
    }
}

struct Shell {
    app: Arc<App>,
    strings: &'static Strings,
    tray: HWND,
    win: Option<Win>,
    /// The tray menu, while it is open.
    menu: Option<Win>,
    /// Open the preferences as soon as the window is there.
    want_prefs: bool,
    /// The shortcuts we last tried to register: (action, modifiers, key). Id = position + 1.
    hotkeys: Vec<(String, u32, u32)>,
    snap: Snapshot,
    dark: bool,
    /// The darkness the open window was last painted with.
    shown_dark: bool,
    shown_accent: Option<[u8; 3]>,
    shown_plain: (bool, u8),
    /// The tray icon has not been told about a color chosen while dragging (it is, afterwards).
    beacon_stale: bool,
    accent: Option<[u8; 3]>,
    start: Instant,
    last_theme_check: Instant,
    /// The last time the window was redrawn only because something small changed, while the
    /// person was using another program.
    last_bg_paint: Instant,
    /// Something changed that the window has not drawn yet (it was not worth it in the background).
    stale: bool,
    /// The icon of the tray and the taskbar: the logo following the phone and the colors.
    beacon: crate::beacon::Beacon,
    beacon_at: Instant,
    /// The beacon timer runs at its fast pace (something is moving).
    beacon_fast: bool,
    beacon_ms: u32,
    /// The tray icon we made last, and the picture it was made from (HICON as a number).
    tray_icon: isize,
    tray_pixels: Vec<u8>,
    /// The taskbar icons we set (large, small) and a number for the picture they show.
    window_icons: [isize; 2],
    window_pixels: [Vec<u8>; 2],
    /// The buttons under the taskbar's picture of the window, and whether the taskbar is dark.
    thumbs: crate::thumbs::Thumbs,
    taskbar_dark: bool,
    /// The next `pump` is for a mouse move: its picture waits for the next screen refresh.
    paced: bool,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

/// Runs `f` on the shell, unless it is already in use further up the call stack (a message that
/// arrives while we are busy with another one is then handled by Windows' default).
fn with_shell<R>(f: impl FnOnce(&mut Shell) -> R) -> Option<R> {
    SHELL.with(|cell| cell.try_borrow_mut().ok().and_then(|mut guard| guard.as_mut().map(f)))
}

/// Dark or light: what the person chose in the preferences, or else what Windows uses.
fn effective_dark(sh: &Shell) -> bool {
    match sh.snap.prefs.theme {
        1 => false,
        2 => true,
        _ => sh.dark,
    }
}

/// The accent color: the one chosen in the preferences, or else the one Windows uses.
fn accent_now(sh: &Shell) -> Option<[u8; 3]> {
    sh.snap.prefs.accent.or(sh.accent)
}

fn palette_now(sh: &Shell) -> Palette {
    // The Start menu icon is made again when the accent color changes (a cheap check).
    crate::setup_os::sync_icon(accent_now(sh));
    theme::palette_styled(accent_now(sh), effective_dark(sh), sh.snap.prefs.plain_surfaces, sh.snap.prefs.scheme)
}

// ----- starting ----------------------------------------------------------------------------

/// If another receiver is running, asks it to show its window and returns true.
/// Whether a receiver is running (it has its tray window).
pub fn is_running() -> bool {
    unsafe {
        let class = wide("MaterialMic.Tray");
        !FindWindowExW(HWND_MESSAGE as HWND, null_mut(), class.as_ptr(), null()).is_null()
    }
}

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

/// Asks the running receiver (this one, from another thread) to close.
pub fn quit_running_instance() -> bool {
    unsafe {
        let class = wide("MaterialMic.Tray");
        let found = FindWindowExW(HWND_MESSAGE as HWND, null_mut(), class.as_ptr(), null());
        if found.is_null() {
            return false;
        }
        PostMessageW(found, WM_CLOSE, 0, 0);
        true
    }
}

/// Waits (up to `ms`) for the program with this id to end.
pub fn wait_for_exit(pid: u32, ms: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    unsafe {
        let handle = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !handle.is_null() {
            WaitForSingleObject(handle, ms);
            CloseHandle(handle);
        }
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
    make_icon_rgba(size, &crate::icon::rgba(size))
}

pub(crate) fn make_icon_rgba(size: u32, rgba: &[u8]) -> *mut core::ffi::c_void {
    let mut bgra = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        bgra.extend_from_slice(&[px[2], px[1], px[0], px[3]]);
    }
    let mask = vec![0u8; (((size + 15) / 16) * 2 * size) as usize];
    unsafe { CreateIcon(GetModuleHandleW(null()), size as i32, size as i32, 1, 32, mask.as_ptr(), bgra.as_ptr()) }
}

/// Shows the tray icon and runs the message loop. Does not return.
pub fn run(app: Arc<App>, show_now: bool) -> ! {
    let for_goodbye = app.clone();
    // Older versions saved "plain window" for good when the rounded one failed once (a game was
    // enough); that is now only for the run it happened in, so the old mark is cleared.
    if app.server.store.settings().classic_window {
        let _ = app.server.store.update_settings(|s| s.classic_window = false);
    }
    unsafe {
        SetProcessDpiAwarenessContext(-4isize as _);
        // An id of its own: the taskbar then shows the picture the window sets (it follows the
        // microphone) and not the one of the exe or of a Start menu shortcut that matches it.
        windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID(wide("AndrewMBx.MaterialMic").as_ptr());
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
        register("MaterialMic.Menu", menu_proc);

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
        // A change of the mute state (from the phone, the window or the shortcut) plays the sound.
        let tray_id = tray as usize;
        app.server.controller.on_mute_change(move |muted| {
            PostMessageW(tray_id as HWND, WM_MUTE_CHANGED, muted as usize, 0);
        });
        app.server.controller.on_link_change(move |connected| {
            PostMessageW(tray_id as HWND, WM_LINK_CHANGED, connected as usize, 0);
        });
        // A phone asking to pair needs an answer: the window comes forward (or opens, from the tray).
        app.ui.on_ask(move || {
            PostMessageW(tray_id as HWND, WM_SHOW_WINDOW, 0, 0);
        });
        SHELL.with(|cell| {
            *cell.borrow_mut() = Some(Shell {
                app,
                strings,
                tray,
                win: None,
                menu: None,
                want_prefs: false,
                hotkeys: Vec::new(),
                snap,
                dark: crate::accent::apps_use_dark(),
                shown_dark: false,
                shown_accent: None,
                shown_plain: (false, 0),
                beacon_stale: false,
                accent: crate::accent::system_accent_rgb(),
                start: Instant::now(),
                last_theme_check: Instant::now(),
                last_bg_paint: Instant::now(),
                stale: false,
                beacon: crate::beacon::Beacon::default(),
                beacon_at: Instant::now(),
                beacon_fast: false,
                beacon_ms: 2000,
                tray_icon: 0,
                tray_pixels: Vec::new(),
                window_icons: [0, 0],
                window_pixels: [Vec::new(), Vec::new()],
                thumbs: crate::thumbs::Thumbs::new(),
                taskbar_dark: crate::accent::system_uses_dark(),
                paced: false,
            });
        });
        add_tray_icon(tray, icon);
        with_shell(sync_hotkey);
        with_shell(kick_beacon);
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
    for_goodbye.say_goodbye();
    std::process::exit(0)
}

/// What the icons should show, from what the phone last reported.
fn beacon_wish(sh: &Shell) -> crate::beacon::Wish {
    let shown = sh.app.server.controller.shown();
    let muted = shown.as_ref().is_some_and(|s| s["muted"].as_bool().unwrap_or(false));
    crate::beacon::Wish { live: shown.is_some() && !muted, muted, still: !sh.snap.prefs.animations }
}

fn icon_size(small: bool) -> u32 {
    unsafe { GetSystemMetricsForDpi(if small { SM_CXSMICON } else { SM_CXICON }, GetDpiForSystem()).max(16) as u32 }
}

/// Starts the beacon timer at its fast pace: something may have changed, look at it soon.
fn kick_beacon(sh: &mut Shell) {
    sh.beacon_at = Instant::now();
    sh.beacon_fast = true;
    sh.beacon_ms = 33;
    unsafe { SetTimer(sh.tray, TIMER_BEACON, 33, None) };
}

/// How often the beacon timer fires: every 33 ms while the icon changes shape, every 80 ms while
/// it only turns, every 2 s when it is still (just looking for changes).
fn set_beacon_pace(sh: &mut Shell, motion: crate::beacon::Motion) {
    use crate::beacon::Motion;
    let (fast, ms) = match motion {
        Motion::Changing => (true, 33),
        Motion::Spinning => (true, 80),
        Motion::Still => (false, 2000),
    };
    if ms != sh.beacon_ms {
        sh.beacon_ms = ms;
        sh.beacon_fast = fast;
        unsafe { SetTimer(sh.tray, TIMER_BEACON, ms, None) };
    }
}

/// True if another program fills the screen it is on (a game, a video).
fn fullscreen_app_in_front() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() {
            return false;
        }
        let mut class = [0u16; 32];
        let n = GetClassNameW(fg, class.as_mut_ptr(), 32).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if class == "Progman" || class == "WorkerW" || class == "Shell_TrayWnd" {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut r) == 0 {
            return false;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(MonitorFromWindow(fg, 2), &mut info) == 0 {
            return false;
        }
        let m = info.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// Brings the tray icon and the taskbar icons in line with the phone and the colors: they turn
/// and change shape together. Returns how much they are moving.
fn refresh_icons(sh: &mut Shell, dt: f32) -> crate::beacon::Motion {
    use crate::beacon::{Motion, Wish};
    let mut wish = beacon_wish(sh);
    // Under a game nothing is worth animating: the icons only take the new state.
    let game = fullscreen_app_in_front();
    if game {
        wish = Wish { still: true, ..wish };
    }
    let motion = sh.beacon.step(dt, wish);
    let pal = palette_now(sh);
    let red = sh.snap.prefs.tray_red;
    unsafe {
        let size = icon_size(true);
        let rgba = sh.beacon.rgba(size, &pal, red);
        if rgba != sh.tray_pixels {
            let icon = make_icon_rgba(size, &rgba);
            if !icon.is_null() {
                let nid = tray_data(sh.tray, icon);
                Shell_NotifyIconW(NIM_MODIFY, &nid);
                let old = std::mem::replace(&mut sh.tray_icon, icon as isize);
                if old != 0 {
                    DestroyIcon(old as *mut core::ffi::c_void);
                }
                sh.tray_pixels = rgba;
            }
        }
        if let Some(hwnd) = sh.win.as_ref().map(|w| w.hwnd) {
            // The taskbar button shows the same picture (large and small), as it changes.
            for (which, small) in [(1usize, false), (0usize, true)] {
                let size = icon_size(small);
                let rgba = sh.beacon.rgba(size, &pal, red);
                if rgba == sh.window_pixels[which ^ 1] {
                    continue;
                }
                let icon = make_icon_rgba(size, &rgba);
                if !icon.is_null() {
                    SendMessageW(hwnd, WM_SETICON, which, icon as isize);
                    let old = std::mem::replace(&mut sh.window_icons[which ^ 1], icon as isize);
                    if old != 0 {
                        DestroyIcon(old as *mut core::ffi::c_void);
                    }
                    sh.window_pixels[which ^ 1] = rgba;
                }
            }
        }
    }
    if game && motion == Motion::Still {
        return Motion::Still;
    }
    motion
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
    // So the icon is not hidden in the taskbar's overflow the first time.
    crate::tray_pin::pin_once();
    // The taskbar may not be ready yet (right after signing in) or may lose the icon: look a few
    // times, and add it again if it is not there. (A change to an icon that does not exist fails.)
    let handle = hwnd as usize;
    std::thread::spawn(move || {
        for wait in [2u64, 5, 12, 30, 60] {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            unsafe {
                let mut probe = tray_data(handle as HWND, null_mut());
                probe.uFlags = NIF_MESSAGE | NIF_TIP;
                if Shell_NotifyIconW(NIM_MODIFY, &probe) == 0 {
                    let nid = tray_data(handle as HWND, make_icon(16));
                    Shell_NotifyIconW(NIM_ADD, &nid);
                }
            }
        }
    });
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

/// Plays the small sound of muting (`muted`) or unmuting, a little different each time.
fn play_chime(muted: bool, vary: bool, classic: bool) {
    play_sound(crate::chime::mute_sound(muted, vary, classic));
}

/// Plays a WAV file made in memory.
fn play_sound(sound: Vec<u8>) {
    // PlaySound reads the sound from memory while it plays, so a few recent ones are kept alive.
    static RING: std::sync::Mutex<Vec<Vec<u8>>> = std::sync::Mutex::new(Vec::new());
    let mut ring = RING.lock().unwrap();
    ring.push(sound);
    if ring.len() > 4 {
        ring.remove(0);
    }
    let data = ring.last().unwrap();
    unsafe {
        PlaySoundW(data.as_ptr() as *const u16, null_mut(), SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

/// A mouse button as a shortcut key (the same numbers as Windows' virtual keys).
fn is_mouse_key(vk: u32) -> bool {
    (0x04..=0x06).contains(&vk)
}

static MOUSE_HOOK: AtomicIsize = AtomicIsize::new(0);
static MOUSE_TARGET: AtomicIsize = AtomicIsize::new(0);
static MOUSE_SWALLOW_UP: AtomicU32 = AtomicU32::new(0);
/// The shortcuts that use a mouse button: (id, modifiers, button).
static MOUSE_KEYS: std::sync::Mutex<Vec<(usize, u32, u32)>> = std::sync::Mutex::new(Vec::new());

/// Watches the mouse for the shortcuts' buttons. Anything else passes through untouched.
unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    const MBUTTONDOWN: usize = 0x0207;
    const MBUTTONUP: usize = 0x0208;
    const XBUTTONDOWN: usize = 0x020B;
    const XBUTTONUP: usize = 0x020C;
    if code == 0 {
        let data = &*(lparam as *const MSLLHOOKSTRUCT);
        let button = match wparam {
            MBUTTONDOWN | MBUTTONUP => Some(0x04),
            XBUTTONDOWN | XBUTTONUP => Some(if (data.mouseData >> 16) & 0xffff == 1 { 0x05 } else { 0x06 }),
            _ => None,
        };
        if let Some(vk) = button {
            let down = wparam == MBUTTONDOWN || wparam == XBUTTONDOWN;
            let mods = modifiers_now();
            let hit = MOUSE_KEYS.try_lock().ok().and_then(|keys| {
                keys.iter().find(|(_, m, k)| *k == vk && (!down || *m == mods)).copied()
            });
            if let Some((id, _, _)) = hit {
                if down {
                    MOUSE_SWALLOW_UP.store(vk, Ordering::Relaxed);
                    PostMessageW(MOUSE_TARGET.load(Ordering::Relaxed) as HWND, WM_HOTKEY, id, 0);
                    return 1;
                }
                if MOUSE_SWALLOW_UP.swap(0, Ordering::Relaxed) == vk {
                    return 1;
                }
            }
        }
    }
    CallNextHookEx(MOUSE_HOOK.load(Ordering::Relaxed) as _, code, wparam, lparam)
}

/// The thread that owns the mouse hook.
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
const WM_HOOK_ON: u32 = WM_APP + 20;
const WM_HOOK_OFF: u32 = WM_APP + 21;

/// Turns the mouse hook on or off. A low-level mouse hook is called by Windows for every mouse
/// move and the mouse waits for the answer, so it must live on a thread that does nothing else:
/// on the window's thread, any frame being drawn or icon being changed held the mouse back
/// (felt as lag in games).
fn set_mouse_hook(on: bool) {
    let mut thread = HOOK_THREAD.load(Ordering::Relaxed);
    if thread == 0 {
        if !on {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let mut msg: MSG = std::mem::zeroed();
            // Looking at the queue creates it, so that messages can be posted to this thread.
            PeekMessageW(&mut msg, null_mut(), 0, 0, 0);
            let _ = tx.send(GetCurrentThreadId());
            while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
                match msg.message {
                    WM_HOOK_ON => {
                        if MOUSE_HOOK.load(Ordering::Relaxed) == 0 {
                            let h = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), GetModuleHandleW(null()), 0);
                            MOUSE_HOOK.store(h as isize, Ordering::Relaxed);
                        }
                    }
                    WM_HOOK_OFF => {
                        let h = MOUSE_HOOK.swap(0, Ordering::Relaxed);
                        if h != 0 {
                            UnhookWindowsHookEx(h as _);
                        }
                    }
                    _ => {}
                }
            }
        });
        thread = rx.recv_timeout(Duration::from_secs(2)).unwrap_or(0);
        HOOK_THREAD.store(thread, Ordering::Relaxed);
        if thread == 0 {
            return;
        }
    }
    unsafe {
        PostThreadMessageW(thread, if on { WM_HOOK_ON } else { WM_HOOK_OFF }, 0, 0);
    }
}

/// Registers the shortcuts (and removes them all while the window is waiting for new keys).
fn sync_hotkey(sh: &mut Shell) {
    let capturing = sh.win.as_ref().map(|w| w.ui.capturing()).unwrap_or(false);
    let wanted: Vec<(String, u32, u32)> = if capturing {
        Vec::new()
    } else {
        sh.snap
            .prefs
            .shortcuts
            .iter()
            .filter(|s| s.enabled && s.key != 0)
            .map(|s| (s.action.clone(), s.mods, s.key))
            .collect()
    };
    if wanted == sh.hotkeys {
        return;
    }
    unsafe {
        for i in 0..sh.hotkeys.len() {
            UnregisterHotKey(sh.tray, i as i32 + 1);
        }
        let mut mouse = Vec::new();
        for (i, (_, mods, key)) in wanted.iter().enumerate() {
            if is_mouse_key(*key) {
                mouse.push((i + 1, *mods, *key));
            } else {
                RegisterHotKey(sh.tray, i as i32 + 1, mods | MOD_NOREPEAT, *key);
            }
        }
        let any_mouse = !mouse.is_empty();
        MOUSE_TARGET.store(sh.tray as isize, Ordering::Relaxed);
        if let Ok(mut keys) = MOUSE_KEYS.lock() {
            *keys = mouse;
        }
        set_mouse_hook(any_mouse);
    }
    sh.hotkeys = wanted;
}

unsafe extern "system" fn tray_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    static TASKBAR_CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    let taskbar = *TASKBAR_CREATED.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
    match msg {
        // The installer (or Windows shutting down) asks the receiver to close: it quits, so an
        // update does not stop to say it could not close the running copy.
        WM_CLOSE | WM_QUERYENDSESSION | WM_ENDSESSION => {
            if msg == WM_QUERYENDSESSION {
                return 1;
            }
            // Windows says the end of the session was cancelled: keep running.
            if msg == WM_ENDSESSION && wparam == 0 {
                return 0;
            }
            PostQuitMessage(0);
            0
        }
        WM_TRAY => {
            match lparam as u32 & 0xffff {
                x if x == WM_LBUTTONUP => show_window(),
                x if x == WM_RBUTTONUP => show_menu(),
                _ => {}
            }
            0
        }
        WM_SHOW_WINDOW => {
            show_window();
            0
        }
        WM_HOTKEY => {
            let action = with_shell(|sh| sh.hotkeys.get((wparam as usize).wrapping_sub(1)).map(|h| h.0.clone())).flatten();
            match action.as_deref() {
                Some("open") => show_window(),
                Some(other) => {
                    with_shell(|sh| sh.app.run_shortcut(other));
                }
                None => {}
            }
            0
        }
        WM_TIMER if wparam == TIMER_BEACON => {
            with_shell(|sh| {
                // While the menu is open the icon waits: telling Explorer about a new picture many
                // times a second would make the menu stutter (it shares this thread).
                if sh.menu.is_some() {
                    return;
                }
                if !sh.beacon_fast && sh.win.is_none() {
                    // Only the tray is running: look for a change of theme or accent color ourselves.
                    sh.dark = crate::accent::apps_use_dark();
                    sh.accent = crate::accent::system_accent_rgb();
                }
                let now = Instant::now();
                let dt = now.duration_since(sh.beacon_at).as_secs_f32();
                sh.beacon_at = now;
                let motion = refresh_icons(sh, dt);
                set_beacon_pace(sh, motion);
            });
            0
        }
        WM_MUTE_CHANGED => {
            with_shell(kick_beacon);
            if let Some(s) = with_shell(|sh| sh.app.server.store.settings()) {
                if s.mute_sound {
                    play_chime(wparam != 0, s.mute_vary, s.classic_sounds);
                }
            }
            0
        }
        WM_LAYERED_FAILED => {
            // The rounded window did not work: the plain one for the rest of this run (not saved).
            SESSION_CLASSIC.store(true, Ordering::Relaxed);
            reopen_window();
            0
        }
        WM_REOPEN_WINDOW => {
            reopen_window();
            0
        }
        WM_LINK_CHANGED => {
            with_shell(kick_beacon);
            if let Some(s) = with_shell(|sh| sh.app.server.store.settings()) {
                if s.link_sound {
                    play_sound(crate::chime::link_sound(wparam != 0, s.mute_vary, s.classic_sounds));
                }
            }
            0
        }
        WM_TIMER if wparam == TIMER_TRIM => {
            SetTimer(hwnd, TIMER_TRIM, 60_000, None);
            if with_shell(|sh| sh.win.is_none() && sh.menu.is_none()).unwrap_or(false) {
                trim_memory();
            }
            0
        }
        m if m == taskbar => {
            // The taskbar was rebuilt (Explorer restarted): put the icon back as it was.
            let icon = with_shell(|sh| sh.tray_icon).filter(|i| *i != 0).map(|i| i as *mut core::ffi::c_void);
            add_tray_icon(hwnd, icon.unwrap_or_else(|| make_icon(16)));
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ----- the tray menu ---------------------------------------------------------------------------

/// Starts closing the menu: it fades and slides out, then goes away by itself.
fn close_menu() {
    with_shell(|sh| {
        if let Some(menu) = sh.menu.as_mut() {
            if menu.closing.is_none() {
                menu.closing = Some(Instant::now());
                menu.input.mouse = (-100.0, -100.0);
                drive(menu, true, 0);
            }
        }
    });
}

/// Removes the menu at once.
fn destroy_menu() {
    let menu = with_shell(|sh| sh.menu.take()).flatten();
    if let Some(menu) = menu {
        unsafe {
            DestroyWindow(menu.hwnd);
        }
    }
}

/// The panel Windows opens for the tray's hidden icons, if it is showing now.
fn overflow_panel() -> Option<RECT> {
    unsafe {
        for class in ["TopLevelWindowForOverflowXamlIsland", "NotifyIconOverflowWindow"] {
            let hwnd = FindWindowW(wide(class).as_ptr(), null());
            if !hwnd.is_null() && IsWindowVisible(hwnd) != 0 {
                let mut r: RECT = std::mem::zeroed();
                if GetWindowRect(hwnd, &mut r) != 0 && r.right > r.left && r.bottom > r.top {
                    return Some(r);
                }
            }
        }
        None
    }
}

/// Opens our own Material menu next to the mouse (the tray icon was just clicked).
fn show_menu() {
    destroy_menu();
    let Some((strings, pal)) = with_shell(|sh| {
        sh.snap = sh.app.snapshot();
        sh.dark = crate::accent::apps_use_dark();
        sh.taskbar_dark = crate::accent::system_uses_dark();
        sh.accent = crate::accent::system_accent_rgb();
        (sh.strings, palette_now(sh))
    }) else {
        return;
    };
    unsafe {
        let mut at = POINT { x: 0, y: 0 };
        GetCursorPos(&mut at);
        let monitor = MonitorFromPoint(at, 2);
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(monitor, &mut info);
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        GetDpiForMonitor(monitor, 0, &mut dpi_x, &mut dpi_y);
        let scale = dpi_x.max(96) as f32 / 96.0;
        let px = |v: f32| (v * scale).round() as i32;
        let (card_w, card_h, edge) = (px(MENU_W), px(MENU_H), px(MENU_SHADOW));
        // Like the menus of other tray icons: its bottom right corner sits a few pixels from the
        // cursor, so it opens up and to the left. When there is no room it flips to the other side.
        let work = info.rcWork;
        let gap = px(4.0);
        let (near, away) = (px(4.0), px(6.0));
        let mut x = at.x - card_w + near;
        let mut y = at.y - card_h - away;
        if x < work.left {
            x = at.x - near;
        }
        if y < work.top {
            y = at.y + away;
        }
        // The icon can sit in the "hidden icons" panel. Open next to that panel instead of on top
        // of it, so the icon stays visible (and the panel stays open).
        if let Some(panel) = overflow_panel() {
            let inside = at.x >= panel.left && at.x <= panel.right && at.y >= panel.top && at.y <= panel.bottom;
            if inside {
                if panel.left - card_w - gap >= work.left {
                    x = panel.left - card_w - gap;
                    y = panel.bottom - card_h;
                } else {
                    x = panel.right - card_w;
                    y = panel.top - card_h - gap;
                }
            }
        }
        let x = x.clamp(work.left + gap, (work.right - card_w - gap).max(work.left + gap));
        let y = y.clamp(work.top + gap, (work.bottom - card_h - gap).max(work.top + gap));
        let (w, h) = (card_w + 2 * edge, card_h + 2 * edge);
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE,
            wide("MaterialMic.Menu").as_ptr(),
            wide(strings.app).as_ptr(),
            WS_POPUP,
            x - edge,
            y - edge,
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
        let Some(canvas) = Canvas::new(w as u32, h as u32, scale) else {
            DestroyWindow(hwnd);
            return;
        };
        let mut canvas = canvas;
        canvas.set_lcd(cleartype_on());
        let menu = Win {
            hwnd,
            canvas,
            ui: Ui::new(pal, strings),
            input: Input { mouse: (-100.0, -100.0), ..Input::default() },
            scale,
            hot: 0,
            hand: false,
            tracking: false,
            last_frame: Instant::now(),
            last_move: Instant::now(),
            move_pending: false,
            animating: false,
            born: Instant::now(),
            origin: (x - edge, y - edge),
            closing: None,
            clock: None,
            layered: false,
            painted: false,
            ticking: false,
            live: false,
        };
        with_shell(|sh| {
            let mut menu = menu;
            menu.input.reduce_motion = !sh.snap.prefs.animations || !system_animations();
            sh.menu = Some(menu);
            paint_menu(sh);
        });
        // Shown without taking focus, so the tray's own pop-up (if the click came from it) stays
        // open. A timer closes the menu when the mouse is pressed anywhere else, or on Escape.
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(hwnd, TIMER_MENU_WATCH, 40, None);
    }
}

/// True while any mouse button or Escape is held (not a click inside the menu).
fn menu_dismissed(hwnd: HWND, scale: f32) -> bool {
    let _ = scale;
    unsafe {
        let pressed = |vk: i32| GetAsyncKeyState(vk) < 0;
        if pressed(0x1B) {
            return true;
        }
        if pressed(0x01) || pressed(0x02) || pressed(0x04) || pressed(0x05) || pressed(0x06) {
            let mut at = POINT { x: 0, y: 0 };
            GetCursorPos(&mut at);
            let mut r: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut r);
            // Inside the window's rectangle: the shadow's edge counts as outside.
            let inset = (MENU_SHADOW * scale) as i32;
            return !(at.x >= r.left + inset && at.x < r.right - inset && at.y >= r.top + inset && at.y < r.bottom - inset);
        }
    }
    false
}

/// How long the menu takes to fade in.
const MENU_OPEN_SECS: f32 = 0.16;
/// And how long it takes to fade out.
const MENU_CLOSE_SECS: f32 = 0.12;

/// Seconds for the next frame's animations. After a pause the first frame counts as one 60 Hz
/// step, so changes start smoothly instead of jumping to the end.
fn frame_time(win: &mut Win) -> f32 {
    let now = Instant::now();
    let since = now.duration_since(win.last_frame).as_secs_f32();
    win.last_frame = now;
    if win.animating || win.live {
        since.clamp(0.001, 0.05)
    } else if win.ticking {
        since.clamp(0.001, 0.1)
    } else {
        1.0 / 60.0
    }
}

/// Draws the menu and hands the picture to Windows with per-pixel transparency.
fn paint_menu(sh: &mut Shell) {
    let Some(win) = sh.menu.as_mut() else { return };
    win.input.dt = frame_time(win);
    win.input.now_ms = sh.start.elapsed().as_millis() as u64;
    let out = win.ui.menu_frame(&mut win.canvas, &sh.snap, &win.input);
    // The menu fades and slides in when it opens.
    let age = win.born.elapsed().as_secs_f32();
    let open = (age / MENU_OPEN_SECS).clamp(0.0, 1.0);
    let mut eased = 1.0 - (1.0 - open).powi(3);
    let mut leaving = false;
    if let Some(since) = win.closing {
        let gone = (since.elapsed().as_secs_f32() / MENU_CLOSE_SECS).clamp(0.0, 1.0);
        if gone >= 1.0 {
            let hwnd = win.hwnd;
            sh.menu = None;
            // Giving memory back right now would make the next menu wait for it to come back:
            // it is done a while after, if nothing has opened.
            unsafe {
                DestroyWindow(hwnd);
                SetTimer(sh.tray, TIMER_TRIM, 8000, None);
            }
            return;
        }
        eased = (1.0 - gone).powi(2) * eased.min(1.0);
        leaving = true;
    }
    win.animating = out.animating || open < 1.0 || leaving;
    win.hand = out.hand;
    let moving = win.animating;
    drive(win, moving, 0);
    let (w, h) = (win.canvas.width(), win.canvas.height());
    let pixels = win.canvas.pixels_mut();
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    unsafe {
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
            let size = SIZE { cx: w as i32, cy: h as i32 };
            let source = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (eased * 255.0) as u8, AlphaFormat: 1 };
            let base = if win.input.maximized { work_origin(win.hwnd).unwrap_or(win.origin) } else { win.origin };
            let at = POINT { x: base.0, y: base.1 + ((1.0 - eased) * 10.0 * win.scale) as i32 };
            UpdateLayeredWindow(win.hwnd, screen, &at, &size, memory, &source, 0, &blend, 2);
            SelectObject(memory, old);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
    }
}

unsafe extern "system" fn menu_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_ACTIVATE => {
            // Clicking anywhere else closes the menu.
            if wparam & 0xffff == 0 {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_CLOSE => {
            close_menu();
            0
        }
        WM_MOUSEMOVE => {
            let (x, y) = (lo(lparam), hi(lparam));
            let mut track = false;
            with_shell(|sh| {
                let Some(win) = sh.menu.as_mut() else { return };
                track = !win.tracking;
                win.tracking = true;
                let s = win.scale;
                pump(sh, true, |i| i.mouse = (x as f32 / s, y as f32 / s));
            });
            if track {
                let mut e = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                TrackMouseEvent(&mut e);
            }
            0
        }
        WM_MOUSELEAVE => {
            with_shell(|sh| {
                if let Some(win) = sh.menu.as_mut() {
                    win.tracking = false;
                }
                pump(sh, true, |i| i.mouse = (-100.0, -100.0));
            });
            0
        }
        WM_LBUTTONDOWN | WM_LBUTTONUP => {
            let down = msg == WM_LBUTTONDOWN;
            with_shell(|sh| {
                let s = sh.menu.as_ref().map(|w| w.scale).unwrap_or(1.0);
                let (x, y) = (lo(lparam) as f32 / s, hi(lparam) as f32 / s);
                pump(sh, true, |i| {
                    i.mouse = (x, y);
                    i.down = down;
                    i.pressed = down;
                    i.released = !down;
                });
            });
            0
        }
        WM_KEYDOWN => {
            if wparam as u32 == VK_ESCAPE {
                with_shell(|sh| pump(sh, true, |i| i.escape = true));
            }
            0
        }
        WM_SETCURSOR => {
            let hand = with_shell(|sh| sh.menu.as_ref().map(|w| w.hand)).flatten().unwrap_or(false);
            SetCursor(LoadCursorW(null_mut(), (if hand { IDC_HAND } else { IDC_ARROW }) as *const u16));
            1
        }
        WM_FRAME => {
            with_shell(paint_menu);
            0
        }
        WM_TIMER => {
            match wparam {
                TIMER_ANIM => {
                    with_shell(paint_menu);
                }
                TIMER_MENU_WATCH => {
                    let scale = with_shell(|sh| sh.menu.as_ref().map(|w| w.scale)).flatten().unwrap_or(1.0);
                    let closing = with_shell(|sh| sh.menu.as_ref().map(|m| m.closing.is_some())).flatten().unwrap_or(true);
                    if closing {
                        // Already on its way out.
                    } else if menu_dismissed(hwnd, scale) {
                        close_menu();
                    } else {
                        // What the menu shows follows the phone (a mute from the shortcut or from
                        // the phone itself) without waiting for a click.
                        with_shell(|sh| {
                            // The menu has no level meter: a change in the levels alone is no
                            // reason to draw it again.
                            let mut snap = sh.app.snapshot();
                            snap.levels = sh.snap.levels;
                            if snap != sh.snap {
                                sh.snap = snap;
                                paint_menu(sh);
                            }
                        });
                    }
                }
                _ => {}
            }
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ----- the window ----------------------------------------------------------------------------

/// True if Windows shows text with ClearType: then ours uses its colored edges too.
fn cleartype_on() -> bool {
    unsafe {
        let mut on: i32 = 0;
        let mut kind: u32 = 0;
        SystemParametersInfoW(SPI_GETFONTSMOOTHING, 0, &mut on as *mut i32 as *mut _, 0);
        SystemParametersInfoW(SPI_GETFONTSMOOTHINGTYPE, 0, &mut kind as *mut u32 as *mut _, 0);
        on != 0 && kind == FE_FONTSMOOTHINGCLEARTYPE
    }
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
        open_wanted_preferences();
        return;
    }
    let Some(started) = with_shell(|sh| {
        sh.snap = sh.app.snapshot();
        sh.dark = crate::accent::apps_use_dark();
        sh.accent = crate::accent::system_accent_rgb();
        (sh.strings, palette_now(sh), !sh.snap.prefs.classic_window && !classic_forced())
    }) else {
        return;
    };
    let (strings, pal, layered) = started;
    unsafe {
        let dpi = GetDpiForSystem();
        let scale = dpi as f32 / 96.0;
        let hwnd = CreateWindowExW(
            if layered { WS_EX_LAYERED } else { 0 },
            wide("MaterialMic.Window").as_ptr(),
            wide(strings.app).as_ptr(),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            (DEFAULT_SIZE.0 * scale).round() as i32,
            (DEFAULT_SIZE.1 * scale).round() as i32,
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
        // No standard frame: the window draws its own title bar. Windows still gives it a shadow
        // and rounded corners (from the thin extended frame) and handles resizing and snapping.
        if !layered {
            let margins = Margins { left: 1, right: 1, top: 1, bottom: 1 };
            DwmExtendFrameIntoClientArea(hwnd, &margins as *const Margins as *const _);
            let round = DWMWCP_ROUND;
            DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const i32 as *const _, 4);
        }
        SetWindowPos(
            hwnd,
            null_mut(),
            0,
            0,
            (DEFAULT_SIZE.0 * scale).round() as i32,
            (DEFAULT_SIZE.1 * scale).round() as i32,
            SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
        let mut client: RECT = std::mem::zeroed();
        GetClientRect(hwnd, &mut client);
        let (cw, ch) = ((client.right - client.left).max(1) as u32, (client.bottom - client.top).max(1) as u32);
        let Some(mut canvas) = Canvas::new(cw, ch, scale) else {
            DestroyWindow(hwnd);
            return;
        };
        canvas.set_lcd(cleartype_on());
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
            last_move: Instant::now(),
            move_pending: false,
            animating: false,
            born: Instant::now(),
            origin: (0, 0),
            closing: None,
            clock: None,
            layered,
            painted: false,
            ticking: false,
            live: false,
        };
        LAYERED.store(layered, Ordering::Relaxed);
        PAINT_QUEUED.store(false, Ordering::Relaxed);
        with_shell(|sh| {
            sh.shown_dark = effective_dark(sh);
            sh.shown_accent = accent_now(sh);
            sh.shown_plain = (sh.snap.prefs.plain_surfaces, sh.snap.prefs.scheme);
            sh.window_pixels = [Vec::new(), Vec::new()];
            sh.thumbs.window_created();
            kick_beacon(sh);
            let mut win = win;
            win.input.reduce_motion = !sh.snap.prefs.animations || !system_animations();
            win.input.rounded = win.layered;
            sh.win = Some(win);
        });
        SetTimer(hwnd, TIMER_POLL, 100, None);
        SetTimer(hwnd, TIMER_METER, 16, None);
        if layered {
            let mut rect: RECT = std::mem::zeroed();
            GetWindowRect(hwnd, &mut rect);
            with_shell(|sh| {
                if let Some(win) = sh.win.as_mut() {
                    win.origin = (rect.left, rect.top);
                    win.born = Instant::now();
                }
            });
        }
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
        invalidate(hwnd);
    }
    open_wanted_preferences();
}

fn open_wanted_preferences() {
    with_shell(|sh| {
        if sh.want_prefs {
            sh.want_prefs = false;
            if let Some(win) = sh.win.as_mut() {
                win.ui.open_preferences();
                unsafe { invalidate(win.hwnd) };
            }
        }
    });
}

fn close_window(hwnd: HWND) {
    // Take the window out first: destroying it sends messages that come back to us.
    let win = with_shell(|sh| sh.win.take()).flatten();
    LAYERED.store(false, Ordering::Relaxed);
    unsafe {
        DestroyWindow(hwnd);
    }
    drop(win);
    with_shell(sync_hotkey);
    trim_memory();
}

/// Runs one dry frame with the given mouse or keyboard change, does what was asked and repaints
/// if anything on screen changed. `menu` picks the tray menu instead of the main window.
fn pump(sh: &mut Shell, menu: bool, edit: impl FnOnce(&mut Input)) {
    let win = if menu { sh.menu.as_mut() } else { sh.win.as_mut() };
    let Some(win) = win else { return };
    if menu && win.closing.is_some() {
        return; // On its way out: no more clicks.
    }
    // This frame only reads the input; the time for animations is spent when drawing.
    win.input.dt = 0.0;
    win.input.now_ms = sh.start.elapsed().as_millis() as u64;
    edit(&mut win.input);
    win.canvas.set_dry(true);
    let mut out = if menu {
        win.ui.menu_frame(&mut win.canvas, &sh.snap, &win.input)
    } else {
        win.ui.frame(&mut win.canvas, &sh.snap, &win.input)
    };
    win.canvas.set_dry(false);
    win.input.pressed = false;
    win.input.released = false;
    win.input.right_click = false;
    win.input.undo = false;
    win.input.redo = false;
    win.input.wheel = 0.0;
    win.input.escape = false;
    win.input.tab = 0;
    win.input.arrow = (0, 0);
    win.input.nav = 0;
    win.input.activate = false;
    win.input.key = None;
    win.input.typed.clear();
    let redraw = out.hot != win.hot || out.busy || out.animating || !out.actions.is_empty();
    win.hot = out.hot;
    win.hand = out.hand;
    let hwnd = win.hwnd;
    let maximized = win.input.maximized;
    let tray = sh.tray;
    if let Some(cmd) = out.window {
        unsafe {
            match cmd {
                WindowCmd::Minimize => PostMessageW(hwnd, WM_SYSCOMMAND, SC_MINIMIZE, 0),
                WindowCmd::ToggleMaximize => {
                    PostMessageW(hwnd, WM_SYSCOMMAND, if maximized { SC_RESTORE } else { SC_MAXIMIZE }, 0)
                }
                WindowCmd::Close => PostMessageW(hwnd, WM_CLOSE, 0, 0),
            };
        }
    }
    if let Some(cmd) = out.menu {
        unsafe {
            match cmd {
                MenuCmd::Open => {
                    PostMessageW(tray, WM_SHOW_WINDOW, 0, 0);
                }
                MenuCmd::Preferences => {
                    sh.want_prefs = true;
                    PostMessageW(tray, WM_SHOW_WINDOW, 0, 0);
                }
                MenuCmd::Quit => PostQuitMessage(0),
            }
        }
    }
    if out.close_menu {
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
    }
    if let Some(text) = out.copy.take() {
        set_clipboard_text(&text);
    }
    if !out.actions.is_empty() {
        for action in out.actions {
            sh.app.act(action);
        }
        sh.snap = sh.app.snapshot();
        // A color chosen in the preferences shows up now, not at the next look (100 ms later).
        refresh_theme(sh, false);
        sync_hotkey(sh);
    } else if !menu {
        sync_hotkey(sh);
    }
    let paced = std::mem::take(&mut sh.paced);
    if redraw {
        if menu {
            paint_menu(sh);
        } else if paced {
            // A mouse that moves a thousand times a second must not draw a thousand pictures:
            // the next screen refresh draws one.
            if let Some(win) = sh.win.as_mut() {
                drive(win, true, 0);
            }
        } else {
            unsafe { invalidate(hwnd) };
        }
    }
}

/// Reads the latest levels, spectrum and gate mark into the snapshot for what the window shows
/// that follows the sound. Returns whether something changed.
fn refresh_live(sh: &mut Shell) -> bool {
    let (live, spec) = match sh.win.as_ref() {
        Some(w) => (w.ui.wants_live(), w.ui.wants_spectrum()),
        None => (false, false),
    };
    let mut changed = false;
    if live {
        let (peak, gate) = (sh.app.input_peak(), sh.app.gate_db());
        if peak != sh.snap.input_peak || (gate - sh.snap.gate_db).abs() > 0.05 {
            sh.snap.input_peak = peak;
            sh.snap.gate_db = gate;
            changed = true;
        }
    }
    if spec {
        // Asking for the spectrum is also what makes the receiver compute it.
        let spectrum = sh.app.spectrum();
        if spectrum != sh.snap.spectrum {
            sh.snap.spectrum = spectrum;
            changed = true;
        }
    } else if !sh.snap.spectrum.is_empty() {
        sh.snap.spectrum.clear();
    }
    changed
}

/// A phone forgotten for real when its time to undo is over: that order can only come out of a frame that is
/// looked at (a frame that only draws loses its orders), so one is run here when it is due.
fn flush_due(sh: &mut Shell) {
    let now = sh.start.elapsed().as_millis() as u64;
    if sh.win.as_ref().is_some_and(|w| w.ui.forget_due(now)) {
        pump(sh, false, |_| {});
    }
}

fn paint(sh: &mut Shell, hdc: *mut core::ffi::c_void) {
    flush_due(sh);
    // The picture is made from the newest measurements, not those of the last timer tick.
    refresh_live(sh);
    let Some(win) = sh.win.as_mut() else { return };
    win.input.dt = frame_time(win);
    win.input.now_ms = sh.start.elapsed().as_millis() as u64;
    // A frame that only draws: what it would ask for (the dry frames of `pump` do that) is lost.
    win.input.painting = true;
    let out = win.ui.frame(&mut win.canvas, &sh.snap, &win.input);
    win.input.painting = false;
    win.animating = out.animating;
    win.live = out.live;
    win.hand = out.hand;
    let (run, gap) = pace(win, &out, false);
    drive(win, run, gap);
    ticking(win, out.slow_tick);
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

/// Moves only the turning logo. When nothing else changed, drawing the whole window thirty times
/// a second for a 32 pixel logo would be a waste: just its square is redrawn and handed to
/// Windows. Returns false if the whole window has to be drawn instead.
fn partial_logo(sh: &mut Shell) -> bool {
    let Some(win) = sh.win.as_mut() else { return false };
    if win.animating || win.closing.is_some() || (win.layered && !win.painted) {
        return false;
    }
    let now = Instant::now();
    let dt = now.duration_since(win.last_frame).as_secs_f32().clamp(0.001, 0.1);
    let Some((x, y, side, bgra)) = win.ui.logo_patch(dt) else { return false };
    win.last_frame = now;
    // Keep the picture the window holds in step with what is on screen.
    let (w, h) = (win.canvas.width() as usize, win.canvas.height() as usize);
    let (x0, y0, n) = (x as usize, y as usize, side as usize);
    if x < 0 || y < 0 || x0 + n > w || y0 + n > h || bgra.len() != n * n * 4 {
        return false;
    }
    let pixels = win.canvas.pixels_mut();
    for row in 0..n {
        let at = ((y0 + row) * w + x0) * 4;
        pixels[at..at + n * 4].copy_from_slice(&bgra[row * n * 4..(row + 1) * n * 4]);
    }
    let hwnd = win.hwnd;
    unsafe {
        if win.layered {
            return push_layered_square(win, x, y, side as i32);
        }
        let hdc = GetDC(hwnd);
        if hdc.is_null() {
            return false;
        }
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: n as i32,
            biHeight: -(n as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: 0,
            biSizeImage: 0,
            biXPelsPerMeter: 0,
            biYPelsPerMeter: 0,
            biClrUsed: 0,
            biClrImportant: 0,
        };
        SetDIBitsToDevice(hdc, x, y, side, side, 0, 0, 0, side, bgra.as_ptr() as *const _, &info, 0);
        ReleaseDC(hwnd, hdc);
    }
    true
}

/// The experimental window: hands Windows the picture again, telling it that only this square of
/// it is new.
unsafe fn push_layered_square(win: &mut Win, x: i32, y: i32, side: i32) -> bool {
    let (w, h) = (win.canvas.width(), win.canvas.height());
    let pixels = win.canvas.pixels_mut();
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
    let mut ok = false;
    if !bitmap.is_null() && !bits.is_null() {
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
        let old = SelectObject(memory, bitmap);
        let size = SIZE { cx: w as i32, cy: h as i32 };
        let source = POINT { x: 0, y: 0 };
        let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: 255, AlphaFormat: 1 };
        let dirty = RECT { left: x, top: y, right: x + side, bottom: y + side };
        let update = UPDATELAYEREDWINDOWINFO {
            cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            hdcDst: screen,
            pptDst: null(),
            psize: &size,
            hdcSrc: memory,
            pptSrc: &source,
            crKey: 0,
            pblend: &blend,
            dwFlags: 2,
            prcDirty: &dirty,
        };
        ok = UpdateLayeredWindowIndirect(win.hwnd, &update) != 0;
        SelectObject(memory, old);
    }
    if !bitmap.is_null() {
        DeleteObject(bitmap);
    }
    DeleteDC(memory);
    ReleaseDC(null_mut(), screen);
    ok
}

const WINDOW_RADIUS: f32 = 22.0;
const WINDOW_OPEN_SECS: f32 = 0.2;
const WINDOW_CLOSE_SECS: f32 = 0.14;

/// Whether Windows has animations on (Settings > Accessibility > Visual effects > Animation effects).
fn system_animations() -> bool {
    let mut on: i32 = 1;
    // SPI_GETCLIENTAREAANIMATION
    let ok = unsafe { SystemParametersInfoW(0x1042, 0, &mut on as *mut i32 as *mut _, 0) };
    ok == 0 || on != 0
}

/// Where the client area of a maximized window starts on the screen: the work area's corner.
fn work_origin(hwnd: HWND) -> Option<(i32, i32)> {
    unsafe {
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        (GetMonitorInfoW(MonitorFromWindow(hwnd, 2), &mut info) != 0).then(|| (info.rcWork.left, info.rcWork.top))
    }
}

/// Draws the experimental main window and hands the picture to Windows with per-pixel
/// transparency: rounded corners, and a fade and slide of its own when it opens and closes.
fn paint_layered(sh: &mut Shell) {
    flush_due(sh);
    let pal = palette_now(sh);
    let Some(win) = sh.win.as_mut() else { return };
    if !win.layered || unsafe { IsIconic(win.hwnd) } != 0 {
        return;
    }
    win.input.dt = frame_time(win);
    win.input.now_ms = sh.start.elapsed().as_millis() as u64;
    // A frame that only draws: what it would ask for (the dry frames of `pump` do that) is lost.
    win.input.painting = true;
    let out = win.ui.frame(&mut win.canvas, &sh.snap, &win.input);
    win.input.painting = false;
    let motion = !win.input.reduce_motion;
    let open = if motion { (win.born.elapsed().as_secs_f32() / WINDOW_OPEN_SECS).clamp(0.0, 1.0) } else { 1.0 };
    let mut eased = 1.0 - (1.0 - open).powi(3);
    let mut leaving = false;
    if let Some(since) = win.closing {
        let gone = if motion { (since.elapsed().as_secs_f32() / WINDOW_CLOSE_SECS).clamp(0.0, 1.0) } else { 1.0 };
        if gone >= 1.0 {
            // Done fading: the window goes away.
            let hwnd = win.hwnd;
            sh.win = None;
            LAYERED.store(false, Ordering::Relaxed);
            unsafe { DestroyWindow(hwnd) };
            sync_hotkey(sh);
            trim_memory();
            return;
        }
        eased *= (1.0 - gone).powi(2);
        leaving = true;
    }
    win.animating = out.animating || open < 1.0 || leaving;
    win.hand = out.hand;
    let (run, gap) = pace(win, &out, open < 1.0 || leaving);
    drive(win, run, gap);
    ticking(win, out.slow_tick);

    let (w, h) = (win.canvas.width(), win.canvas.height());
    let scale = win.scale;
    let maximized = win.input.maximized;
    if !maximized {
        win.canvas.stroke_rrect(
            crate::gfx::Rect::new(0.5, 0.5, w as f32 / scale - 1.0, h as f32 / scale - 1.0),
            WINDOW_RADIUS,
            1.0,
            crate::gfx::with_alpha(pal.outline, 90),
        );
    }
    let radius = if maximized { 0 } else { (WINDOW_RADIUS * scale).round() as usize };
    let pixels = win.canvas.pixels_mut();
    crate::gfx::round_corners(pixels, w as usize, h as usize, radius);
    for px in pixels.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let hwnd = win.hwnd;
    // Maximized, Windows puts the window's own rectangle past the screen by the width of its frame
    // (the client area is pulled back in): the picture goes where the client area is, the work
    // area of the screen, not where the window's corner is (which cut the top and left off and left
    // a strip at the right and bottom).
    let work_at = if maximized { work_origin(win.hwnd) } else { None };
    let at = match work_at {
        Some((x, y)) => Some(POINT { x, y: y + if eased < 0.999 { ((1.0 - eased) * 12.0 * scale) as i32 } else { 0 } }),
        None if eased < 0.999 => Some(POINT { x: win.origin.0, y: win.origin.1 + ((1.0 - eased) * 12.0 * scale) as i32 }),
        None => None,
    };
    let ok = unsafe {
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
        let mut ok = false;
        if !bitmap.is_null() && !bits.is_null() {
            std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, pixels.len());
            let old = SelectObject(memory, bitmap);
            let size = SIZE { cx: w as i32, cy: h as i32 };
            let source = POINT { x: 0, y: 0 };
            let blend = BLENDFUNCTION { BlendOp: 0, BlendFlags: 0, SourceConstantAlpha: (eased.clamp(0.0, 1.0) * 255.0) as u8, AlphaFormat: 1 };
            let dest = at.as_ref().map(|p| p as *const POINT).unwrap_or(null());
            ok = UpdateLayeredWindow(hwnd, screen, dest, &size, memory, &source, 0, &blend, 2) != 0;
            SelectObject(memory, old);
        }
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(memory);
        ReleaseDC(null_mut(), screen);
        ok
    };
    if ok {
        win.painted = true;
        LAYERED_FAILS.store(0, Ordering::Relaxed);
    } else if !win.painted && LAYERED_FAILS.fetch_add(1, Ordering::Relaxed) >= 5 {
        // Never worked, and not for want of trying: the plain window instead. (A window that has
        // shown a picture before just tries again on the next frame: a game or the graphics driver
        // can make a single frame fail.)
        unsafe { PostMessageW(sh.tray, WM_LAYERED_FAILED, 0, 0) };
    }
}

/// Closes the main window and opens it again (its style changed, or the experimental one failed).
fn reopen_window() {
    let hwnd = with_shell(|sh| {
        let open = sh.win.as_ref().map(|w| w.ui.preferences_open()).unwrap_or(false);
        sh.want_prefs = open;
        sh.win.as_ref().map(|w| w.hwnd)
    })
    .flatten();
    if let Some(hwnd) = hwnd {
        close_window(hwnd);
    }
    show_window();
}

/// True if another program's window covers the whole screen our window is on (a game, a video):
/// drawing ours then is wasted work, and in a game every bit of it is felt.
fn covered_by_fullscreen(own: HWND) -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_null() || fg == own {
            return false;
        }
        // The desktop itself fills the screen but lies behind everything.
        let mut class = [0u16; 32];
        let n = GetClassNameW(fg, class.as_mut_ptr(), 32).max(0) as usize;
        let class = String::from_utf16_lossy(&class[..n]);
        if class == "Progman" || class == "WorkerW" || class == "Shell_TrayWnd" {
            return false;
        }
        let mut r: RECT = std::mem::zeroed();
        if GetWindowRect(fg, &mut r) == 0 {
            return false;
        }
        let monitor = MonitorFromWindow(fg, 2);
        if monitor != MonitorFromWindow(own, 2) {
            return false;
        }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return false;
        }
        let m = info.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// Whether a small change (a level meter step, a number) is worth drawing now. While the person
/// uses another program the window is drawn at most ten times a second, and not at all under a
/// full-screen program.
fn paint_allowed(sh: &mut Shell) -> bool {
    let Some((hwnd, unfocused)) = sh.win.as_ref().map(|w| (w.hwnd, w.input.unfocused)) else { return false };
    // Small changes (the meter) are drawn about 30 times a second while the window is in use.
    let every = if unfocused { 100 } else { 30 };
    if sh.last_bg_paint.elapsed() < Duration::from_millis(every) {
        return false;
    }
    sh.last_bg_paint = Instant::now();
    !unfocused || !covered_by_fullscreen(hwnd)
}

/// The theme or the accent color changed (in the preferences or in Windows): the window glides
/// to the new colors. Returns whether they changed.
fn refresh_theme(sh: &mut Shell, prefs_changed: bool) -> bool {
    let accent = accent_now(sh);
    let plain = (sh.snap.prefs.plain_surfaces, sh.snap.prefs.scheme);
    let (dark, accent_changed) = (effective_dark(sh), accent != sh.shown_accent || plain != sh.shown_plain);
    // While a color is dragged the tray icon waits (it would be redone for every step).
    let dragging = sh.win.as_ref().map(|w| w.ui.picker_dragging()).unwrap_or(false);
    if prefs_changed || dark != sh.shown_dark || accent_changed {
        if dragging {
            sh.beacon_stale = true;
        } else {
            kick_beacon(sh);
        }
    } else if sh.beacon_stale && !dragging {
        sh.beacon_stale = false;
        kick_beacon(sh);
    }
    if dark == sh.shown_dark && !accent_changed {
        return false;
    }
    sh.shown_dark = dark;
    sh.shown_accent = accent;
    sh.shown_plain = plain;
    let pal = palette_now(sh);
    if let Some(win) = sh.win.as_mut() {
        win.ui.set_theme(pal);
    }
    true
}

/// Every 100 ms: look for changes in the receiver, the theme and the accent color.
/// What the buttons on the taskbar's picture of the window should show now.
fn thumb_want(sh: &Shell) -> crate::thumbs::Want {
    let phone = sh.snap.phone.as_ref();
    crate::thumbs::Want {
        connected: phone.is_some(),
        muted: phone.is_some_and(|p| p.muted),
        noise: phone.is_some_and(|p| p.noise),
        dark: sh.taskbar_dark,
        px: icon_size(true),
    }
}

/// Puts the buttons on the taskbar button (`first`) or brings them up to date.
fn sync_thumbs(sh: &mut Shell, first: bool) {
    let Some(hwnd) = sh.win.as_ref().map(|w| w.hwnd) else { return };
    let want = thumb_want(sh);
    let tips = [sh.strings.act_toggle_mute, sh.strings.act_toggle_noise, sh.strings.act_disconnect];
    sh.thumbs.sync(hwnd, want, tips, first);
}

/// One of the buttons was pressed.
fn thumb_click(sh: &mut Shell, id: u32) {
    use crate::thumbs::{ID_BYE, ID_MUTE, ID_NOISE};
    let action = match id {
        ID_MUTE => "toggle_mute",
        ID_NOISE => "toggle_noise",
        ID_BYE => "disconnect",
        _ => return,
    };
    sh.app.run_shortcut(action);
    sh.snap = sh.app.snapshot();
    sync_thumbs(sh, false);
    kick_beacon(sh);
}

fn poll(sh: &mut Shell) {
    let Some(hwnd) = sh.win.as_ref().map(|w| w.hwnd) else { return };
    let snap = sh.app.snapshot();
    let mut changed = snap != sh.snap;
    let prefs_changed = snap.prefs != sh.snap.prefs;
    sh.snap = snap;
    sync_hotkey(sh);
    if sh.last_theme_check.elapsed() > Duration::from_secs(1) {
        sh.last_theme_check = Instant::now();
        sh.dark = crate::accent::apps_use_dark();
        sh.accent = crate::accent::system_accent_rgb();
    }
    changed |= refresh_theme(sh, prefs_changed);
    // The rounded window never showed up: go back to the plain one.
    let want_layered = !sh.snap.prefs.classic_window && !classic_forced();
    // Not "stuck" while nothing could have been drawn: minimized, or hidden behind a full-screen game.
    let stuck = sh
        .win
        .as_ref()
        .map(|w| {
            w.layered
                && !w.painted
                && w.born.elapsed() > Duration::from_secs(5)
                && unsafe { IsIconic(w.hwnd) } == 0
                && !covered_by_fullscreen(w.hwnd)
        })
        .unwrap_or(false);
    if stuck {
        unsafe { PostMessageW(sh.tray, WM_LAYERED_FAILED, 0, 0) };
    } else if sh.win.as_ref().map(|w| w.layered != want_layered).unwrap_or(false) {
        unsafe { PostMessageW(sh.tray, WM_REOPEN_WINDOW, 0, 0) };
    }
    // Off in the app's own preferences, or in Windows ("Show animations" in the accessibility settings).
    let reduce = !sh.snap.prefs.animations || !system_animations();
    if let Some(win) = sh.win.as_mut() {
        win.input.reduce_motion = reduce;
    }
    sync_thumbs(sh, false);
    sh.stale |= changed;
    if sh.stale && unsafe { IsIconic(hwnd) } == 0 && paint_allowed(sh) {
        sh.stale = false;
        invalidate(hwnd);
    }
}

/// Which of the window's edges (if any) a point is on, for resizing.
fn edge_hit(x: f32, y: f32, w: f32, h: f32, scale: f32) -> Option<isize> {
    let b = RESIZE_BAND * scale;
    let (left, right, top, bottom) = (x < b, x >= w - b, y < b, y >= h - b);
    match (left, right, top, bottom) {
        (true, _, true, _) => Some(HTTOPLEFT),
        (_, true, true, _) => Some(HTTOPRIGHT),
        (true, _, _, true) => Some(HTBOTTOMLEFT),
        (_, true, _, true) => Some(HTBOTTOMRIGHT),
        (true, ..) => Some(HTLEFT),
        (_, true, ..) => Some(HTRIGHT),
        (_, _, true, _) => Some(HTTOP),
        (_, _, _, true) => Some(HTBOTTOM),
        _ => None,
    }
}

/// Modifier keys held now, as `RegisterHotKey` names them (Alt 1, Ctrl 2, Shift 4, Win 8).
unsafe fn modifiers_now() -> u32 {
    let down = |vk: i32| GetKeyState(vk) < 0;
    (down(0x12) as u32) | (down(0x11) as u32) << 1 | (down(0x10) as u32) << 2 | ((down(0x5B) || down(0x5C)) as u32) << 3
}

unsafe extern "system" fn win_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    // Windows tells us when the taskbar button exists (and again if the taskbar restarts): the
    // buttons under its picture of the window go on now.
    static BUTTON_CREATED: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    if msg == *BUTTON_CREATED.get_or_init(|| RegisterWindowMessageW(wide("TaskbarButtonCreated").as_ptr())) {
        with_shell(|sh| {
            sh.thumbs.window_created();
            sync_thumbs(sh, true);
        });
        return 0;
    }
    match msg {
        WM_COMMAND => {
            // THBN_CLICKED in the high word: one of those buttons.
            if (wparam >> 16) as u32 == 0x1800 {
                let id = (wparam & 0xffff) as u32;
                with_shell(|sh| thumb_click(sh, id));
            }
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if LAYERED.load(Ordering::Relaxed) {
                with_shell(paint_layered);
            } else {
                with_shell(|sh| paint(sh, hdc));
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_PAINT_NOW => {
            PAINT_QUEUED.store(false, Ordering::Relaxed);
            with_shell(paint_layered);
            0
        }
        WM_ERASEBKGND => 1,
        // The whole window is ours: no standard title bar or border. When maximized, Windows lets
        // the window stick out past the screen by the frame's width, so pull that back in.
        WM_NCCALCSIZE => {
            if wparam != 0 && IsZoomed(hwnd) != 0 {
                let params = &mut *(lparam as *mut NCCALCSIZE_PARAMS);
                let r = &mut params.rgrc[0];
                // The whole work area of the screen the window is on, whatever the frame's width is.
                let centre = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(MonitorFromPoint(centre, 2), &mut info) != 0 {
                    *r = info.rcWork;
                } else {
                    let dpi = GetDpiForWindow(hwnd).max(96);
                    let fx = GetSystemMetricsForDpi(SM_CXSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    let fy = GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi);
                    r.left += fx;
                    r.right -= fx;
                    r.top += fy;
                    r.bottom -= fy;
                }
            }
            0
        }
        // Edges resize, the empty part of the title bar drags (and double-click maximizes).
        WM_NCHITTEST => {
            let mut at = POINT { x: lo(lparam), y: hi(lparam) };
            ScreenToClient(hwnd, &mut at);
            let mut client: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut client);
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            if IsZoomed(hwnd) == 0 {
                if let Some(hit) = edge_hit(at.x as f32, at.y as f32, client.right as f32, client.bottom as f32, scale) {
                    return hit;
                }
            }
            let drag = with_shell(|sh| sh.win.as_ref().map(|w| w.ui.caption_at(at.x as f32 / scale, at.y as f32 / scale)))
                .flatten()
                .unwrap_or(false);
            if drag {
                HTCAPTION
            } else {
                HTCLIENT
            }
        }
        WM_SIZE => {
            if wparam != SIZE_MINIMIZED {
                let (w, h) = (lo(lparam).max(1) as u32, hi(lparam).max(1) as u32);
                with_shell(|sh| {
                    if let Some(win) = sh.win.as_mut() {
                        let scale = win.scale;
                        win.canvas.resize(w, h, scale);
                        win.input.maximized = wparam == SIZE_MAXIMIZED;
                    }
                });
                invalidate(hwnd);
            }
            0
        }
        WM_ACTIVATE => {
            let inactive = wparam & 0xffff == 0;
            with_shell(|sh| {
                if let Some(win) = sh.win.as_mut() {
                    win.input.unfocused = inactive;
                }
            });
            invalidate(hwnd);
            0
        }
        WM_GETMINMAXINFO => {
            let scale = GetDpiForWindow(hwnd).max(96) as f32 / 96.0;
            let info = lparam as *mut MINMAXINFO;
            if !info.is_null() {
                (*info).ptMinTrackSize = POINT { x: (MIN_SIZE.0 * scale).round() as i32, y: (MIN_SIZE.1 * scale).round() as i32 };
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
            // Moves that are already waiting are old news: only the last one counts.
            let (mut x, mut y) = (lo(lparam), hi(lparam));
            let mut waiting: MSG = std::mem::zeroed();
            while PeekMessageW(&mut waiting, hwnd, WM_MOUSEMOVE, WM_MOUSEMOVE, 1) != 0 {
                x = lo(waiting.lParam);
                y = hi(waiting.lParam);
            }
            let mut track = false;
            with_shell(|sh| {
                let Some(win) = sh.win.as_mut() else { return };
                track = !win.tracking;
                win.tracking = true;
                let s = win.scale;
                win.input.mouse = (x as f32 / s, y as f32 / s);
                // The window looks at the mouse (what is under it, what it drags) about 140 times
                // a second at most; a move in between is looked at a moment later.
                let since = win.last_move.elapsed().as_millis();
                if since >= MOVE_EVERY_MS {
                    win.last_move = Instant::now();
                    win.move_pending = false;
                    sh.paced = true;
                    pump(sh, false, |_| {});
                } else if !win.move_pending {
                    win.move_pending = true;
                    unsafe { SetTimer(hwnd, TIMER_MOVE, 10, None) };
                }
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
                pump(sh, false, |i| i.mouse = (-100.0, -100.0));
            });
            0
        }
        WM_LBUTTONDOWN => {
            SetCapture(hwnd);
            with_shell(|sh| {
                let s = sh.win.as_ref().map(|w| w.scale).unwrap_or(1.0);
                let (x, y) = (lo(lparam) as f32 / s, hi(lparam) as f32 / s);
                pump(sh, false, |i| {
                    i.mouse = (x, y);
                    i.down = true;
                    i.pressed = true;
                });
            });
            0
        }
        WM_RBUTTONUP => {
            with_shell(|sh| {
                let s = sh.win.as_ref().map(|w| w.scale).unwrap_or(1.0);
                let (x, y) = (lo(lparam) as f32 / s, hi(lparam) as f32 / s);
                pump(sh, false, |i| {
                    i.mouse = (x, y);
                    i.right_click = true;
                });
            });
            0
        }
        WM_LBUTTONUP => {
            ReleaseCapture();
            with_shell(|sh| {
                let s = sh.win.as_ref().map(|w| w.scale).unwrap_or(1.0);
                let (x, y) = (lo(lparam) as f32 / s, hi(lparam) as f32 / s);
                pump(sh, false, |i| {
                    i.mouse = (x, y);
                    i.down = false;
                    i.released = true;
                });
            });
            0
        }
        // While the window waits for a new shortcut, a middle or side mouse button can be it.
        WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
            let vk = if msg == WM_MBUTTONDOWN { 0x04 } else if (wparam >> 16) & 0xffff == 1 { 0x05 } else { 0x06 };
            let capturing = with_shell(|sh| sh.win.as_ref().map(|w| w.ui.capturing())).flatten().unwrap_or(false);
            if capturing {
                let mods = modifiers_now();
                with_shell(|sh| pump(sh, false, |i| i.key = Some((mods, vk))));
            } else if msg == WM_XBUTTONDOWN {
                // The side buttons walk through the screens: the lower one back, the upper one forward.
                let dir: i8 = if (wparam >> 16) & 0xffff == 1 { -1 } else { 1 };
                with_shell(|sh| pump(sh, false, |i| i.nav = dir));
            }
            // Windows treats an unhandled X button as "back"; here it is ours either way.
            if msg == WM_XBUTTONDOWN { 1 } else { 0 }
        }
        WM_MOUSEWHEEL => {
            let delta = hi(wparam as isize) as f32 / 120.0;
            let mut at = POINT { x: lo(lparam), y: hi(lparam) };
            ScreenToClient(hwnd, &mut at);
            with_shell(|sh| {
                let s = sh.win.as_ref().map(|w| w.scale).unwrap_or(1.0);
                pump(sh, false, |i| {
                    i.mouse = (at.x as f32 / s, at.y as f32 / s);
                    i.wheel = delta;
                });
            });
            0
        }
        WM_CHAR => {
            let editing = with_shell(|sh| sh.win.as_ref().map(|w| w.ui.editing())).flatten().unwrap_or(false);
            if editing {
                if let Some(ch) = char::from_u32(wparam as u32).filter(|c| !c.is_control()) {
                    with_shell(|sh| pump(sh, false, |i| i.typed.push(ch)));
                }
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let vk = wparam as u32;
            let editing = with_shell(|sh| sh.win.as_ref().map(|w| w.ui.editing())).flatten().unwrap_or(false);
            if editing {
                let mods = modifiers_now();
                // Ctrl+V types what is on the clipboard; Ctrl+A, C and X (selecting, copying, cutting) go to the field.
                if vk == 0x56 && mods & 0b10 != 0 {
                    if let Some(text) = clipboard_text() {
                        with_shell(|sh| pump(sh, false, |i| i.typed.push_str(&text)));
                    }
                    return 0;
                }
                // Up and Down have nothing to do in a one-line field, and must not take the focus away from it.
                if matches!(vk, 0x26 | 0x28) {
                    return 0;
                }
                if matches!(vk, 0x08 | 0x2E | 0x25 | 0x27 | 0x24 | 0x23 | 0x0D) || (matches!(vk, 0x41 | 0x43 | 0x58) && mods & 0b10 != 0) {
                    with_shell(|sh| pump(sh, false, |i| i.key = Some((mods & 0b110, vk))));
                    return 0;
                }
            }
            if vk == VK_ESCAPE {
                with_shell(|sh| pump(sh, false, |i| i.escape = true));
                return 0;
            }
            // Ctrl+Z takes back a change to the audio treatment, Ctrl+Shift+Z or Ctrl+Y puts it back.
            if (vk == 0x5A || vk == 0x59) && modifiers_now() & 0b1011 == 0b10 && !editing {
                let redo = vk == 0x59 || modifiers_now() & 0b100 != 0;
                with_shell(|sh| pump(sh, false, |i| if redo { i.redo = true } else { i.undo = true }));
                return 0;
            }
            // Shift, Ctrl, Alt and the Windows keys alone are not a shortcut.
            let is_modifier = matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5);
            let capturing = with_shell(|sh| sh.win.as_ref().map(|w| w.ui.capturing())).flatten().unwrap_or(false);
            if capturing {
                if !is_modifier {
                    let mods = modifiers_now();
                    with_shell(|sh| pump(sh, false, |i| i.key = Some((mods, vk))));
                }
                return 0;
            }
            // The arrow keys move the keyboard focus toward what is nearest in that direction.
            if matches!(vk, 0x25..=0x28) && modifiers_now() & 0b1011 == 0 {
                let dir = match vk {
                    0x25 => (-1, 0),
                    0x26 => (0, -1),
                    0x27 => (1, 0),
                    _ => (0, 1),
                };
                with_shell(|sh| pump(sh, false, |i| i.arrow = dir));
                return 0;
            }
            // Tab (Shift+Tab backwards) moves the keyboard focus, Enter or Space activates it.
            if matches!(vk, 0x09 | 0x0D | 0x20) && modifiers_now() & 0b1011 == 0 {
                let back = modifiers_now() & 0b100 != 0;
                with_shell(|sh| {
                    pump(sh, false, |i| {
                        if vk == 0x09 {
                            i.tab = if back { -1 } else { 1 };
                        } else {
                            i.activate = true;
                        }
                    })
                });
                return 0;
            }
            if msg == WM_SYSKEYDOWN {
                return DefWindowProcW(hwnd, msg, wparam, lparam);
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
        WM_FRAME => {
            // Minimized: nothing to draw, so the frame clock stops (it starts again with the
            // next picture).
            if IsIconic(hwnd) != 0 {
                with_shell(|sh| {
                    if let Some(win) = sh.win.as_mut() {
                        drive(win, false, 0);
                    }
                });
            } else {
                invalidate(hwnd);
            }
            0
        }
        WM_TIMER => {
            match wparam {
                TIMER_POLL => {
                    with_shell(poll);
                }
                TIMER_MOVE => {
                    KillTimer(hwnd, TIMER_MOVE);
                    with_shell(|sh| {
                        let Some(win) = sh.win.as_mut() else { return };
                        if win.move_pending {
                            win.move_pending = false;
                            win.last_move = Instant::now();
                            sh.paced = true;
                            pump(sh, false, |_| {});
                        }
                    });
                }
                // The level meter moves faster than the rest of the window is refreshed.
                TIMER_METER => {
                    with_shell(|sh| {
                        let levels = sh.app.levels();
                        if levels != sh.snap.levels {
                            sh.snap.levels = levels;
                            sh.stale = true;
                        }
                        // The equalizer's graph (and the gate's mark) follow the sound while shown.
                        if refresh_live(sh) {
                            sh.stale = true;
                        }
                        // While something follows the sound the frame clock draws (60 a second).
                        if sh.win.as_ref().is_some_and(|w| w.live && w.clock.is_some()) {
                            sh.stale = false;
                        }
                        if sh.stale && unsafe { IsIconic(hwnd) } == 0 && paint_allowed(sh) {
                            sh.stale = false;
                            invalidate(hwnd);
                        }
                    });
                }
                TIMER_ANIM => {
                    invalidate(hwnd);
                }
                TIMER_LOGO => {
                    with_shell(|sh| {
                        if unsafe { IsIconic(hwnd) } == 0 && paint_allowed(sh) && !partial_logo(sh) {
                            invalidate(hwnd);
                        }
                    });
                }
                _ => {}
            }
            0
        }
        WM_CLOSE => {
            // With "close to the tray" off, the X quits the receiver.
            if with_shell(|sh| !sh.snap.prefs.close_to_tray).unwrap_or(false) {
                PostQuitMessage(0);
                return 0;
            }
            // The rounded window fades out first; the classic one just goes.
            let fading = with_shell(|sh| {
                let Some(win) = sh.win.as_mut() else { return false };
                if !win.layered || win.input.reduce_motion || win.closing.is_some() {
                    return false;
                }
                let mut rect: RECT = unsafe { std::mem::zeroed() };
                unsafe { GetWindowRect(win.hwnd, &mut rect) };
                win.origin = (rect.left, rect.top);
                win.closing = Some(Instant::now());
                true
            })
            .unwrap_or(false);
            if fading {
                invalidate(hwnd);
            } else {
                close_window(hwnd);
            }
            0
        }
        WM_DESTROY => 0,
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// The text on the clipboard, if there is any (one line: line breaks and other control characters are dropped).
fn clipboard_text() -> Option<String> {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows_sys::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    const CF_UNICODETEXT: u32 = 13;
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return None;
        }
        let mut text = None;
        let handle = GetClipboardData(CF_UNICODETEXT);
        if !handle.is_null() {
            let ptr = GlobalLock(handle) as *const u16;
            if !ptr.is_null() {
                let mut len = 0;
                while *ptr.add(len) != 0 && len < 4096 {
                    len += 1;
                }
                let wide = std::slice::from_raw_parts(ptr, len);
                text = Some(String::from_utf16_lossy(wide).chars().filter(|c| !c.is_control()).collect::<String>());
                GlobalUnlock(handle);
            }
        }
        CloseClipboard();
        text
    }
}

/// Puts `text` on the clipboard.
fn set_clipboard_text(text: &str) {
    use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    const CF_UNICODETEXT: u32 = 13;
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return;
        }
        EmptyClipboard();
        let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        if !mem.is_null() {
            let dest = GlobalLock(mem) as *mut u16;
            if !dest.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), dest, wide.len());
                GlobalUnlock(mem);
                // The clipboard owns the memory from here on.
                SetClipboardData(CF_UNICODETEXT, mem);
            }
        }
        CloseClipboard();
    }
}

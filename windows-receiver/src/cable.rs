//! One-click install of VB-CABLE (the virtual cable that makes the phone show up as a microphone).
//!
//! Nothing is bundled: when asked, the receiver downloads the official package from vb-audio.com
//! (the same file the website offers), unpacks it and opens VB-Audio's own installer, which asks
//! Windows for permission. If anything fails, the official page is opened instead.

use std::sync::atomic::{AtomicU8, Ordering};

/// Official package. VB-Audio changes the number at the end with each version, so a failure here just
/// falls back to the download page.
pub const PACKAGE_URL: &str = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip";
pub const PAGE_URL: &str = "https://vb-audio.com/Cable/";

pub const IDLE: u8 = 0;
pub const DOWNLOADING: u8 = 1;
/// VB-Audio's installer is open: the person only has to click "Install Driver" and restart Windows.
pub const INSTALLER_OPEN: u8 = 2;

static STATE: AtomicU8 = AtomicU8::new(IDLE);

pub fn state() -> u8 {
    STATE.load(Ordering::Relaxed)
}

/// Starts the install in the background. Does nothing if it is already running.
pub fn start() {
    if STATE.compare_exchange(IDLE, DOWNLOADING, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    std::thread::spawn(|| {
        let ok = run();
        STATE.store(if ok { INSTALLER_OPEN } else { IDLE }, Ordering::Relaxed);
        if !ok {
            crate::open_link(PAGE_URL);
        }
    });
}

#[cfg(windows)]
fn run() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const NO_WINDOW: u32 = 0x0800_0000;

    let dir = std::env::temp_dir().join("MaterialMic-cable");
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let zip = dir.join("pack.zip");
    // curl.exe and tar.exe come with Windows 10 and 11, so nothing extra is needed.
    let got = Command::new("curl.exe")
        .args(["-L", "--fail", "--silent", "--show-error", "--max-time", "120", "-o"])
        .arg(&zip)
        .arg(PACKAGE_URL)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !got || std::fs::metadata(&zip).map(|m| m.len() < 100_000).unwrap_or(true) {
        return false;
    }
    let unpacked = Command::new("tar.exe")
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    let setup = dir.join(if cfg!(target_arch = "x86") { "VBCABLE_Setup.exe" } else { "VBCABLE_Setup_x64.exe" });
    if !unpacked || !setup.exists() {
        return false;
    }
    run_as_admin(&setup)
}

/// Opens a program with the Windows permission prompt ("Run as administrator").
#[cfg(windows)]
fn run_as_admin(path: &std::path::Path) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &std::ffi::OsStr| {
        use std::os::windows::ffi::OsStrExt;
        s.encode_wide().chain(std::iter::once(0)).collect::<Vec<u16>>()
    };
    let verb = wide(std::ffi::OsStr::new("runas"));
    let file = wide(path.as_os_str());
    let folder = path.parent().map(|p| wide(p.as_os_str()));
    let result = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            folder.as_ref().map_or(std::ptr::null(), |f| f.as_ptr()),
            SW_SHOWNORMAL,
        )
    };
    // ShellExecute returns a value above 32 when it worked.
    result as usize > 32
}

#[cfg(not(windows))]
fn run() -> bool {
    false
}

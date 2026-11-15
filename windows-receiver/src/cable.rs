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
    keep_default_devices();
    run_as_admin(&setup)
}

/// VB-Audio's installer makes the cable the default sound device. A small background script notes
/// the default playback and recording devices now and puts them back while that installer runs
/// (and a few seconds after), so the person's headphones and microphone stay the ones in use.
#[cfg(windows)]
fn keep_default_devices() {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const NO_WINDOW: u32 = 0x0800_0000;
    const CODE: &str = r#"
using System; using System.Runtime.InteropServices;
public static class Audio {
  [ComImport, Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDeviceEnumerator { int EnumAudioEndpoints(int f, int s, out IntPtr d); int GetDefaultAudioEndpoint(int f, int r, out IMMDevice d); }
  [ComImport, Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IMMDevice { int Activate(ref Guid i, int c, IntPtr p, out IntPtr o); int OpenPropertyStore(int a, out IntPtr p); int GetId([MarshalAs(UnmanagedType.LPWStr)] out string id); }
  [ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class MMDeviceEnumerator {}
  [ComImport, Guid("F8679F50-850A-41CF-9C72-430F290290C8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IPolicyConfig {
    int A([MarshalAs(UnmanagedType.LPWStr)] string d, out IntPtr f);
    int B([MarshalAs(UnmanagedType.LPWStr)] string d, int x, out IntPtr f);
    int C([MarshalAs(UnmanagedType.LPWStr)] string d);
    int D([MarshalAs(UnmanagedType.LPWStr)] string d, IntPtr a, IntPtr b);
    int E([MarshalAs(UnmanagedType.LPWStr)] string d, int x, IntPtr a, IntPtr b);
    int F([MarshalAs(UnmanagedType.LPWStr)] string d, IntPtr a);
    int G([MarshalAs(UnmanagedType.LPWStr)] string d, IntPtr a);
    int H([MarshalAs(UnmanagedType.LPWStr)] string d, IntPtr a);
    int I([MarshalAs(UnmanagedType.LPWStr)] string d, int b, IntPtr k, IntPtr v);
    int J([MarshalAs(UnmanagedType.LPWStr)] string d, int b, IntPtr k, IntPtr v);
    int SetDefaultEndpoint([MarshalAs(UnmanagedType.LPWStr)] string d, int role);
    int SetEndpointVisibility([MarshalAs(UnmanagedType.LPWStr)] string d, int v);
  }
  [ComImport, Guid("870AF99C-171D-4F9E-AF0D-E63DB40C2BC9")] class PolicyConfigClient {}
  public static string Get(int flow) {
    var e = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice d;
    if (e.GetDefaultAudioEndpoint(flow, 0, out d) != 0) return null;
    string id; d.GetId(out id); return id;
  }
  public static void Set(string id) {
    var p = (IPolicyConfig)new PolicyConfigClient();
    for (int r = 0; r < 3; r++) p.SetDefaultEndpoint(id, r);
  }
}
"#;
    const LOOP: &str = r#"
$prev = @([Audio]::Get(0), [Audio]::Get(1))
$until = (Get-Date).AddMinutes(10); $seen = $false; $gone = $null
while ((Get-Date) -lt $until) {
  Start-Sleep -Milliseconds 1500
  $running = Get-Process -Name 'VBCABLE_Setup*' -ErrorAction SilentlyContinue
  if ($running) { $seen = $true; $gone = $null }
  elseif ($seen) { if (-not $gone) { $gone = Get-Date } elseif (((Get-Date) - $gone).TotalSeconds -gt 25) { break } }
  if ($seen) {
    for ($f = 0; $f -lt 2; $f++) {
      $now = [Audio]::Get($f)
      if ($prev[$f] -and $now -and $now -ne $prev[$f]) { try { [Audio]::Set($prev[$f]) } catch {} }
    }
  }
}
"#;
    let script = format!("Add-Type -TypeDefinition @'\n{}\n'@\n{}", CODE.trim(), LOOP.trim()).replace("\n", "\r\n");
    // PowerShell takes the script as base64 of UTF-16, so no quoting can go wrong.
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let _ = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-EncodedCommand", &crate::util::b64(&utf16)])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn();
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

//! What the installer does to Windows: the files, the Start menu shortcut, the entry in "Installed
//! apps" and the removal of all of it. Everything is for the current person (no administrator).
//! The window is in `setup`; the program that shows it is `setup_main.rs`.
//!
//! The Start menu shortcut has an icon in the accent color (a file next to the receiver); the
//! receiver rewrites it when the color changes (see [`sync_icon`]).

use crate::setup::{split_payload, Step};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

pub const EXE_NAME: &str = "MaterialMic-Receiver.exe";
const UNINSTALL_NAME: &str = "Uninstall.exe";
const ICON_NAME: &str = "icon.ico";
const KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\MaterialMic";
/// The key of the Inno Setup installer that older versions used.
const OLD_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\{6B3F2D71-6C1E-4B0E-9A53-4D1E7B0A4F10}_is1";
const NO_WINDOW: u32 = 0x0800_0000;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

static CHOSEN: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Installs somewhere else (the person picked a folder). The program always lives in a folder of its
/// own, "Material Mic", inside what was picked, so removing it never touches anything else.
pub fn set_install_dir(picked: &Path) {
    let dir = if picked.file_name().map(|n| n.to_string_lossy().eq_ignore_ascii_case("Material Mic")).unwrap_or(false) {
        picked.to_path_buf()
    } else {
        picked.join("Material Mic")
    };
    *CHOSEN.lock().unwrap_or_else(|p| p.into_inner()) = Some(dir);
}

/// Where the program is (or will be): what was picked, else the folder this very uninstaller runs
/// from, else where the registry says it was installed, else the usual place.
pub fn install_dir() -> PathBuf {
    if let Some(dir) = CHOSEN.lock().unwrap_or_else(|p| p.into_inner()).clone() {
        return dir;
    }
    if let Ok(me) = std::env::current_exe() {
        if me.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with("uninstall")).unwrap_or(false) {
            if let Some(dir) = me.parent() {
                return dir.to_path_buf();
            }
        }
    }
    if let Some(saved) = reg::get_str(KEY, "InstallLocation").map(PathBuf::from).filter(|p| p.join(EXE_NAME).exists()) {
        return saved;
    }
    default_dir()
}

pub fn default_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\Users\\Public"));
    base.join("Programs").join("Material Mic")
}

fn programs_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default();
    base.join("Microsoft").join("Windows").join("Start Menu").join("Programs")
}

pub fn start_menu_link() -> PathBuf {
    programs_dir().join("Material Mic.lnk")
}

/// The "Desinstalar" entries that versions 0.0.80 to 0.0.87 added to the Start menu (both spellings): they
/// are not made any more, and an update removes them.
fn uninstall_links() -> [PathBuf; 2] {
    [programs_dir().join("Desinstalar Material Mic.lnk"), programs_dir().join("Uninstall Material Mic.lnk")]
}

// ----- registry ----------------------------------------------------------------------------

mod reg {
    use super::wide;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE,
        REG_DWORD, REG_SZ,
    };

    pub fn set_str(sub: &str, name: &str, value: &str) -> bool {
        let (sub, name, value) = (wide(sub), wide(name), wide(value));
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut key, std::ptr::null_mut()) != 0 {
                return false;
            }
            let ok = RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, value.as_ptr() as *const u8, (value.len() * 2) as u32) == 0;
            RegCloseKey(key);
            ok
        }
    }

    pub fn set_dword(sub: &str, name: &str, value: u32) -> bool {
        let (sub, name) = (wide(sub), wide(name));
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            if RegCreateKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, std::ptr::null(), 0, KEY_WRITE, std::ptr::null(), &mut key, std::ptr::null_mut()) != 0 {
                return false;
            }
            let bytes = value.to_le_bytes();
            let ok = RegSetValueExW(key, name.as_ptr(), 0, REG_DWORD, bytes.as_ptr(), 4) == 0;
            RegCloseKey(key);
            ok
        }
    }

    pub fn get_str(sub: &str, name: &str) -> Option<String> {
        let (sub, name) = (wide(sub), wide(name));
        unsafe {
            let mut key: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, sub.as_ptr(), 0, KEY_READ, &mut key) != 0 {
                return None;
            }
            let mut kind = 0u32;
            let mut len = 0u32;
            let mut out = None;
            if RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), &mut kind, std::ptr::null_mut(), &mut len) == 0 && kind == REG_SZ && len >= 2 {
                let mut buf = vec![0u16; (len as usize + 1) / 2];
                let mut len2 = (buf.len() * 2) as u32;
                if RegQueryValueExW(key, name.as_ptr(), std::ptr::null(), &mut kind, buf.as_mut_ptr() as *mut u8, &mut len2) == 0 {
                    let text: Vec<u16> = buf.into_iter().take_while(|&c| c != 0).collect();
                    out = Some(String::from_utf16_lossy(&text));
                }
            }
            RegCloseKey(key);
            out
        }
    }

    pub fn delete_tree(sub: &str) {
        let sub = wide(sub);
        unsafe {
            RegDeleteTreeW(HKEY_CURRENT_USER, sub.as_ptr());
        }
    }
}

/// The version that is installed now (from "Installed apps"), if any. The installer older versions
/// used is recognised too.
pub fn installed_version() -> Option<String> {
    reg::get_str(KEY, "DisplayVersion").or_else(|| reg::get_str(OLD_KEY, "DisplayVersion")).filter(|v| !v.trim().is_empty())
}

/// Whether VB-CABLE works on this PC: its output ("CABLE Input") is among the sound devices, which is
/// what the receiver looks for too. Driver files alone are not enough (they stay when the cable was
/// never finished or is disabled), so the setup would then not offer it while the app asks for it.
pub fn cable_installed() -> bool {
    // On a thread of its own: listing the devices starts COM, which should not touch the window's thread.
    std::thread::spawn(|| crate::output::list_outputs().iter().any(|d| d.to_lowercase().contains("cable input"))).join().unwrap_or(false)
}

// ----- helpers -----------------------------------------------------------------------------

fn run_hidden(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Asks the running receiver to close, then ends it if it is still there.
fn stop_receiver() {
    run_hidden("taskkill.exe", &["/IM", EXE_NAME]);
    std::thread::sleep(Duration::from_millis(700));
    run_hidden("taskkill.exe", &["/F", "/IM", EXE_NAME]);
    std::thread::sleep(Duration::from_millis(300));
}

/// Writes a file, trying again for a few seconds (the old copy may take a moment to let go).
fn write_retry(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut last = String::new();
    for _ in 0..20 {
        match std::fs::write(path, bytes) {
            Ok(()) => return Ok(()),
            Err(e) => last = e.to_string(),
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    Err(format!("{}: {last}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()))
}

/// The receiver and the setup program without it: from the end of this very file, or (when running
/// from a build folder) from the receiver next to it.
fn parts() -> Result<(Vec<u8>, Vec<u8>), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let file = std::fs::read(&me).map_err(|e| e.to_string())?;
    if let Some((stub, payload)) = split_payload(&file) {
        return Ok((stub.to_vec(), payload));
    }
    let dir = me.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    for name in [EXE_NAME, "materialmic-receiver.exe"] {
        if let Ok(bytes) = std::fs::read(dir.join(name)) {
            return Ok((file, bytes));
        }
    }
    Err("MaterialMic-Receiver.exe não encontrado".into())
}

// ----- icon and shortcut -------------------------------------------------------------------

fn quote(s: &str) -> String {
    s.replace('\'', "''")
}

/// Makes (or rewrites) a shortcut in the Start menu with `icon` as its picture.
fn write_link_to(link: &Path, target: &Path, args: &str, icon: &Path) -> bool {
    if let Some(dir) = link.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let dir = target.parent().map(|d| d.display().to_string()).unwrap_or_default();
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.Arguments='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Description='Material Mic';$s.Save()",
        quote(&link.display().to_string()),
        quote(&target.display().to_string()),
        quote(args),
        quote(&dir),
        quote(&icon.display().to_string()),
    );
    run_hidden("powershell.exe", &["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
}

/// The Start menu entry of the app (removing it is done from "Installed apps").
fn write_links(dir: &Path) -> bool {
    let icon = dir.join(ICON_NAME);
    let ok = write_link_to(&start_menu_link(), &dir.join(EXE_NAME), "", &icon);
    for old in uninstall_links() {
        let _ = std::fs::remove_file(old);
    }
    ok
}

/// Writes the icon in the accent color next to the receiver; true if it is a new picture.
fn write_icon(dir: &Path, accent: Option<[u8; 3]>) -> bool {
    let path = dir.join(ICON_NAME);
    let bytes = crate::icon::ico(accent);
    if std::fs::read(&path).map(|old| old == bytes).unwrap_or(false) {
        return false;
    }
    std::fs::write(&path, bytes).is_ok()
}

static LAST_ACCENT: Mutex<Option<Option<[u8; 3]>>> = Mutex::new(None);

/// Called by the receiver while it runs: when the accent color changed, the Start menu icon is
/// made again in the new color (in the background). Does nothing if the app was not installed by
/// the installer.
pub fn sync_icon(accent: Option<[u8; 3]>) {
    {
        let mut last = LAST_ACCENT.lock().unwrap_or_else(|p| p.into_inner());
        if *last == Some(accent) {
            return;
        }
        *last = Some(accent);
    }
    std::thread::spawn(move || {
        let Ok(exe) = std::env::current_exe() else { return };
        let Some(dir) = exe.parent().map(|d| d.to_path_buf()) else { return };
        if !start_menu_link().exists() || dir != install_dir() {
            return;
        }
        if write_icon(&dir, accent) {
            write_links(&dir);
            // Asks Windows to show the new picture.
            run_hidden("ie4uinit.exe", &["-show"]);
        }
    });
}

// ----- install -----------------------------------------------------------------------------

pub struct Options {
    pub cable: bool,
    /// A shortcut on the desktop: `Some` to have it or not, `None` to leave it as it is.
    pub desktop: Option<bool>,
    /// "Start with Windows": the same.
    pub autostart: Option<bool>,
    /// What to do about newer versions: `Some` on a first install (the receiver takes it when it starts).
    pub update_mode: Option<crate::update::Mode>,
    /// Download the receiver with strong isolation (about 25 MB more) instead of the light one.
    pub strong: bool,
}

/// Whether the installed receiver is the one with strong isolation (so an update keeps it).
pub fn installed_strong() -> bool {
    reg::get_str(KEY, "StrongIsolation").as_deref() == Some("1")
}

/// After the receiver file was swapped for another one (an update, or the stronger noise removal):
/// "Installed apps" shows the new version and the setup knows which kind is installed. Does nothing
/// when this program is not the installed copy.
pub fn note_swapped(version: Option<&str>, strong: bool) {
    let Ok(me) = std::env::current_exe() else { return };
    let installed = install_dir().join(EXE_NAME);
    if !me.to_string_lossy().eq_ignore_ascii_case(&installed.to_string_lossy()) {
        return;
    }
    reg::set_str(KEY, "StrongIsolation", if strong { "1" } else { "0" });
    if let Some(v) = version {
        reg::set_str(KEY, "DisplayVersion", v);
    }
    if let Ok(meta) = std::fs::metadata(&me) {
        reg::set_dword(KEY, "EstimatedSize", (meta.len() / 1024) as u32 + 1);
    }
}

const RUN_KEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

/// The desktop shortcut (the desktop folder is asked of Windows by the script: it may be in OneDrive).
fn sync_desktop(want: bool, dir: &Path) {
    let script = if want {
        format!(
            "$p=Join-Path ([Environment]::GetFolderPath('Desktop')) 'Material Mic.lnk';$s=(New-Object -ComObject WScript.Shell).CreateShortcut($p);$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Description='Material Mic';$s.Save()",
            quote(&dir.join(EXE_NAME).display().to_string()),
            quote(&dir.display().to_string()),
            quote(&dir.join(ICON_NAME).display().to_string()),
        )
    } else {
        "Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path ([Environment]::GetFolderPath('Desktop')) 'Material Mic.lnk')".to_string()
    };
    run_hidden("powershell.exe", &["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script]);
}

/// "Start with Windows", in the registry and in the receiver's own settings (so its switch agrees).
fn sync_autostart(on: bool, exe: &Path) {
    crate::autostart::set_for(exe, on);
    if let Ok(store) = crate::store::Store::open(crate::store::default_path()) {
        let _ = store.update_settings(|s| s.autostart = on);
    }
}

/// The modern folder dialog (the one Explorer uses: address bar, quick access, search), through a
/// small PowerShell script. Prints the folder; nothing if cancelled; ERR if the dialog could not open.
const PICKER: &str = r#"
param([string]$Start, [string]$Owner, [string]$Title, [string]$Ok)
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Picker {
  [ComImport, Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IShellItem {
    void BindToHandler(IntPtr p, ref Guid b, ref Guid r, out IntPtr o);
    void GetParent(out IShellItem s);
    void GetDisplayName(uint n, [MarshalAs(UnmanagedType.LPWStr)] out string name);
    void GetAttributes(uint m, out uint a);
    void Compare(IShellItem o, uint h, out int r);
  }
  [ComImport, Guid("42F85136-DB7E-439C-85F1-E4075D135FC8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IFileOpenDialog {
    [PreserveSig] int Show(IntPtr owner);
    void SetFileTypes(uint n, IntPtr t);
    void SetFileTypeIndex(uint i);
    void GetFileTypeIndex(out uint i);
    void Advise(IntPtr e, out uint c);
    void Unadvise(uint c);
    void SetOptions(uint o);
    void GetOptions(out uint o);
    void SetDefaultFolder(IShellItem s);
    void SetFolder(IShellItem s);
    void GetFolder(out IShellItem s);
    void GetCurrentSelection(out IShellItem s);
    void SetFileName([MarshalAs(UnmanagedType.LPWStr)] string n);
    void GetFileName([MarshalAs(UnmanagedType.LPWStr)] out string n);
    void SetTitle([MarshalAs(UnmanagedType.LPWStr)] string t);
    void SetOkButtonLabel([MarshalAs(UnmanagedType.LPWStr)] string t);
    void SetFileNameLabel([MarshalAs(UnmanagedType.LPWStr)] string t);
    void GetResult(out IShellItem s);
  }
  [ComImport, Guid("DC1C5A9C-E88A-4DDE-A5A1-60F82A20AEF7")] class FileOpenDialog {}
  [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = false)]
  static extern void SHCreateItemFromParsingName(string path, IntPtr bind, ref Guid riid, out IShellItem item);
  public static string Pick(string start, long owner, string title, string ok) {
    var d = (IFileOpenDialog)new FileOpenDialog();
    uint o; d.GetOptions(out o);
    d.SetOptions(o | 0x20 | 0x40 | 0x800);
    d.SetTitle(title); d.SetOkButtonLabel(ok);
    try {
      var g = new Guid("43826D1E-E718-42EE-BC55-A1E261C37BFE"); IShellItem f;
      SHCreateItemFromParsingName(start, IntPtr.Zero, ref g, out f);
      d.SetFolder(f);
    } catch {}
    int hr = d.Show(new IntPtr(owner));
    if (hr != 0) return null;
    IShellItem r; d.GetResult(out r);
    string p; r.GetDisplayName(0x80058000, out p);
    return p;
  }
}
'@
try {
  $p = [Picker]::Pick($Start, [long]$Owner, $Title, $Ok)
  if ($p) { Write-Output $p }
} catch { Write-Output 'ERR' }
"#;

/// Asks the person for a folder. None if they cancel. `owner` is the window that stays behind the
/// dialog (so it opens in front of it, not hidden).
pub fn pick_folder(start: &Path, owner: isize, title: &str, ok: &str) -> Option<PathBuf> {
    let dir = std::env::temp_dir().join("MaterialMic-picker");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join("pick.ps1");
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(PICKER.trim().as_bytes());
    if std::fs::write(&file, bytes).is_ok() {
        let out = Command::new("powershell.exe")
            .args(["-STA", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&file)
            .arg(start)
            .arg(owner.to_string())
            .arg(title)
            .arg(ok)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(NO_WINDOW)
            .output();
        let _ = std::fs::remove_dir_all(&dir);
        if let Ok(out) = out {
            let text = String::from_utf8_lossy(&out.stdout).trim().trim_start_matches('\u{feff}').to_string();
            if text != "ERR" {
                return (!text.is_empty()).then(|| PathBuf::from(text));
            }
        }
    }
    pick_folder_old(start)
}

/// The old tree dialog: only if the modern one cannot open.
fn pick_folder_old(start: &Path) -> Option<PathBuf> {
    let script = format!(
        "Add-Type -AssemblyName System.Windows.Forms;$d=New-Object System.Windows.Forms.FolderBrowserDialog;$d.ShowNewFolderButton=$true;$d.SelectedPath='{}';if($d.ShowDialog() -eq 'OK'){{[Console]::OutputEncoding=[System.Text.Encoding]::UTF8;Write-Output $d.SelectedPath}}",
        quote(&start.display().to_string())
    );
    let out = Command::new("powershell.exe")
        .args(["-STA", "-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-Command", &script])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!text.is_empty()).then(|| PathBuf::from(text))
}

/// What the installation reports while it runs: how far it is (0 to 1) and what it is doing.
pub type Report<'a> = &'a dyn Fn(f32, Step);

/// Installs or updates for the current person. Returns how the VB-CABLE install went (if it was asked).
pub fn install(options: &Options, report: Report) -> Result<crate::cable::Outcome, String> {
    let (stub, payload) = parts()?;
    let dir = install_dir();
    let exe = dir.join(EXE_NAME);

    // VB-CABLE takes the longest (download, Windows' questions, the driver), so it starts first and goes
    // on next to the other steps; its end is told as soon as it comes.
    let cable_end: std::sync::Arc<Mutex<Option<crate::cable::Outcome>>> = std::sync::Arc::new(Mutex::new(None));
    if options.cable {
        let (end, exe) = (cable_end.clone(), exe.clone());
        std::thread::spawn(move || {
            // Downloads, installs quietly, makes the cable the microphone and keeps the playback device.
            let outcome = crate::cable::install(&exe);
            *end.lock().unwrap_or_else(|p| p.into_inner()) = Some(outcome);
        });
    }
    let told = std::cell::Cell::new(false);
    let report = |p: f32, s: Step| {
        report(p, s);
        if options.cable && !told.get() && cable_end.lock().unwrap_or_else(|e| e.into_inner()).is_some() {
            told.set(true);
            report(p, Step::CableDone);
        }
    };

    report(0.05, Step::Closing);
    stop_receiver();

    report(0.2, Step::Copying);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    write_retry(&exe, &payload)?;
    // The light receiver is in place and works. Strong isolation replaces it only when it was
    // downloaded and matches its checksum; otherwise the light one stays (and the person is told).
    let mut size = payload.len();
    let mut strong_failed = false;
    let mut strong_now = false;
    if options.strong {
        report(0.28, Step::Copying);
        let tmp = dir.join("materialmic-receiver.strong.tmp");
        match crate::update::download_strong(&tmp) {
            Ok(()) => {
                let _ = std::fs::remove_file(&exe);
                match std::fs::rename(&tmp, &exe) {
                    Ok(()) => {
                        strong_now = true;
                        size = std::fs::metadata(&exe).map(|m| m.len() as usize).unwrap_or(size);
                    }
                    Err(_) => {
                        // Put the light one back.
                        let _ = std::fs::remove_file(&tmp);
                        write_retry(&exe, &payload)?;
                        strong_failed = true;
                    }
                }
            }
            Err(_) => {
                let _ = std::fs::remove_file(&tmp);
                strong_failed = true;
            }
        }
    }
    crate::update::STRONG_FAILED.store(strong_failed, std::sync::atomic::Ordering::Relaxed);
    report(0.45, Step::Copying);
    write_retry(&dir.join(UNINSTALL_NAME), &stub)?;
    // The old installer's files are not needed any more.
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            if crate::setup::is_old_installer_file(&e.file_name().to_string_lossy()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    report(0.6, Step::Shortcuts);
    let accent = crate::accent::system_accent_rgb();
    write_icon(&dir, accent);
    if !write_links(&dir) {
        return Err("Não foi possível criar o atalho do Menu Iniciar.".into());
    }

    report(0.8, Step::Registering);
    let version = env!("CARGO_PKG_VERSION");
    let uninstall = format!("\"{}\" /uninstall", dir.join(UNINSTALL_NAME).display());
    reg::set_str(KEY, "DisplayName", "Material Mic");
    reg::set_str(KEY, "DisplayVersion", version);
    reg::set_str(KEY, "Publisher", "AndrewMB");
    reg::set_str(KEY, "DisplayIcon", &exe.display().to_string());
    reg::set_str(KEY, "InstallLocation", &dir.display().to_string());
    reg::set_str(KEY, "UninstallString", &uninstall);
    reg::set_str(KEY, "QuietUninstallString", &format!("{uninstall} /S"));
    reg::set_str(KEY, "URLInfoAbout", "https://github.com/AndrewMBx/MaterialMic");
    reg::set_dword(KEY, "NoModify", 1);
    reg::set_dword(KEY, "NoRepair", 1);
    reg::set_dword(KEY, "EstimatedSize", ((size + stub.len()) / 1024) as u32);
    reg::set_str(KEY, "StrongIsolation", if strong_now { "1" } else { "0" });
    reg::delete_tree(OLD_KEY);

    // Optional extras: kept as they are unless the person chose (a path that moved is rewritten).
    match options.desktop {
        Some(want) => sync_desktop(want, &dir),
        None => {}
    }
    match options.autostart {
        Some(on) => sync_autostart(on, &exe),
        None => {
            if reg::get_str(RUN_KEY, "MaterialMic").is_some() {
                crate::autostart::set_for(&exe, true);
            }
        }
    }

    if let Some(mode) = options.update_mode {
        if let Some(settings) = crate::store::default_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            crate::update::write_installer_choice(&settings, mode);
        }
    }

    // Whatever is left of the cable: wait for it (the bar rests at the end).
    let mut cable = crate::cable::Outcome::None;
    if options.cable {
        report(0.92, Step::Registering);
        loop {
            if let Some(outcome) = *cable_end.lock().unwrap_or_else(|e| e.into_inner()) {
                cable = outcome;
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        report(0.98, Step::Registering);
    }
    report(1.0, Step::Registering);
    Ok(cable)
}

/// Starts the installed receiver.
pub fn launch_in_tray() {
    let _ = Command::new(install_dir().join(EXE_NAME)).arg("--minimized").creation_flags(NO_WINDOW).spawn();
}

pub fn launch() {
    let _ = Command::new(install_dir().join(EXE_NAME)).creation_flags(NO_WINDOW).spawn();
}

// ----- uninstall ---------------------------------------------------------------------------

/// Removes the receiver, the shortcut and the entry in "Installed apps"; with `wipe` also the
/// settings and the paired phones. The setup program itself goes a moment after it closes.
pub fn uninstall(wipe: bool, report: Report) -> Result<(), String> {
    let dir = install_dir();
    report(0.1, Step::Closing);
    stop_receiver();

    report(0.4, Step::Removing);
    crate::autostart::set(false);
    let exe = dir.join(EXE_NAME);
    for _ in 0..20 {
        if !exe.exists() || std::fs::remove_file(&exe).is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if exe.exists() {
        return Err(format!("{EXE_NAME} está em uso."));
    }
    let _ = std::fs::remove_file(dir.join(ICON_NAME));
    let _ = std::fs::remove_file(start_menu_link());
    for link in uninstall_links() {
        let _ = std::fs::remove_file(link);
    }
    sync_desktop(false, &dir);

    report(0.7, Step::Removing);
    reg::delete_tree(KEY);
    reg::delete_tree(OLD_KEY);
    if wipe {
        if let Some(data) = crate::store::default_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            let _ = std::fs::remove_dir_all(data);
        }
    }

    // The uninstaller cannot delete the file it runs from: a small command does it afterwards.
    let me = dir.join(UNINSTALL_NAME);
    let _ = Command::new("cmd.exe")
        .raw_arg(format!(
            "/C ping 127.0.0.1 -n 3 >nul & del /f /q \"{}\" & rmdir \"{}\"",
            me.display(),
            dir.display()
        ))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn();
    report(1.0, Step::Removing);
    Ok(())
}

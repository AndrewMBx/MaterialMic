//! One-click install of VB-CABLE (the virtual cable that makes the phone show up as a microphone).
//!
//! Nothing is bundled: when asked, the receiver downloads the official package from vb-audio.com
//! (the same file the website offers), unpacks it and runs VB-Audio's own installer quietly (Windows
//! still asks for permission). While it runs, a small script keeps the playback device the person
//! had before, and once the cable shows up it becomes the default microphone of the system. The
//! driver often needs a restart to appear: then the same script is scheduled to run at the next sign-in
//! (and the app is opened again), so nothing is left half done.
//! If anything fails, the official page is opened instead.

use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};

/// Official package. VB-Audio changes the number at the end with each version, so a failure here just
/// falls back to the download page.
pub const PACKAGE_URL: &str = "https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip";
pub const PAGE_URL: &str = "https://vb-audio.com/Cable/";

/// How an install went.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Outcome {
    /// Nothing was asked.
    #[default]
    None,
    /// The cable is installed and set up.
    Ready,
    /// Installed, but Windows has to restart before the cable shows up; the rest is scheduled.
    Restart,
    Failed,
}

pub const IDLE: u8 = 0;
pub const DOWNLOADING: u8 = 1;
/// Installed, waiting for the restart (the rest runs by itself afterwards).
pub const RESTART: u8 = 3;

static STATE: AtomicU8 = AtomicU8::new(IDLE);

pub fn state() -> u8 {
    STATE.load(Ordering::Relaxed)
}

/// Starts the install in the background (the receiver's own button). Does nothing if it is running.
pub fn start() {
    if STATE.compare_exchange(IDLE, DOWNLOADING, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    std::thread::spawn(|| {
        let exe = std::env::current_exe().unwrap_or_default();
        let outcome = install(&exe);
        STATE.store(if outcome == Outcome::Restart { RESTART } else { IDLE }, Ordering::Relaxed);
        if outcome == Outcome::Failed {
            crate::open_link(PAGE_URL);
        }
    });
}

/// A small log next to the program's other files, for finding out what happened if the devices end up wrong.
const LOG: &str = r#"
$logFile = Join-Path $env:LOCALAPPDATA 'MaterialMic\cable.log'
function Log($m) { try { Add-Content -Path $logFile -Value ((Get-Date -Format 's') + ' ' + $m) } catch {} }
"#;

/// C# glue for the default sound devices, shared by both scripts.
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
  public static string Get(int flow, int role) {
    var e = (IMMDeviceEnumerator)new MMDeviceEnumerator(); IMMDevice d;
    if (e.GetDefaultAudioEndpoint(flow, role, out d) != 0) return null;
    string id; d.GetId(out id); return id;
  }
  public static void Set(string id, int role) {
    var p = (IPolicyConfig)new PolicyConfigClient();
    p.SetDefaultEndpoint(id, role);
  }
}
"#;

/// PowerShell pieces used by both scripts: finding the cable and moving the defaults around.
const COMMON: &str = r#"
if (-not ('Audio' -as [type])) { Log 'the sound helper did not compile' }
function Find-Cable {
  $root = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Capture'
  foreach ($k in Get-ChildItem $root) {
    if ((Get-ItemProperty $k.PSPath).DeviceState -ne 1) { continue }
    $name = (Get-ItemProperty ($k.PSPath + '\Properties')).'{a45c254e-df1c-4efd-8020-67d146a850e0},2'
    if ($name -like 'CABLE Output*') { return '{0.0.1.00000000}.' + $k.PSChildName }
  }
  return $null
}
function Use-Cable($id) {
  foreach ($r in 0, 1, 2) {
    try { [Audio]::Set($id, $r) } catch { Log ('could not set the microphone: ' + $_.Exception.Message) }
  }
}
function Restore-Render($ids) {
  for ($r = 0; $r -lt 3; $r++) {
    if ($ids[$r]) {
      $now = [Audio]::Get(0, $r)
      if ($now -ne $ids[$r]) {
        Log ('playback role ' + $r + ' moved to ' + $now + ', putting ' + $ids[$r] + ' back')
        try { [Audio]::Set($ids[$r], $r) } catch { Log ('could not put the playback device back: ' + $_.Exception.Message) }
      }
    }
  }
}
"#;

/// Keeps the playback device where it was for a while: Windows may move it to the cable some time
/// after the driver shows up.
const GUARD: &str = r#"
function Guard-Render($ids, $seconds) {
  $until = (Get-Date).AddSeconds($seconds)
  while ((Get-Date) -lt $until) { Restore-Render $ids; Start-Sleep -Milliseconds 500 }
}
"#;

/// Runs the installer and sets the devices; writes `result.txt` (ok, restart or failed).
const MAIN: &str = r#"
$Setup = $args[0]
$Exe = $args[1]
$dir = $PSScriptRoot
$result = Join-Path $dir 'result.txt'
$prev = @(0, 1, 2 | ForEach-Object { [Audio]::Get(0, $_) })
Log ('playback before: ' + ($prev -join ' | '))
Set-Content -Path (Join-Path $dir 'render.txt') -Value ($prev -join '|')
try {
  Start-Process -FilePath $Setup -ArgumentList '-i', '-h' -Verb RunAs -WorkingDirectory $dir -ErrorAction Stop | Out-Null
} catch {
  Set-Content -Path $result -Value 'failed'
  exit
}
Start-Sleep -Seconds 2
$deadline = (Get-Date).AddMinutes(5)
while ((Get-Date) -lt $deadline -and (Get-Process -Name 'VBCABLE_Setup*')) {
  Restore-Render $prev
  Start-Sleep -Milliseconds 700
}
$found = $null
for ($i = 0; $i -lt 30; $i++) {
  Restore-Render $prev
  $found = Find-Cable
  if ($found) { break }
  Start-Sleep -Seconds 1
}
if ($found) {
  Start-Sleep -Seconds 1
  Log ('cable found: ' + $found)
  Use-Cable $found
  Set-Content -Path $result -Value 'ok'
  Guard-Render $prev 60
  Remove-Item -Path $dir -Recurse -Force
} else {
  Log 'cable not found: restart needed'
  $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\RunOnce'
  New-Item -Path $k -Force | Out-Null
  Set-ItemProperty -Path $k -Name 'MaterialMicCable' -Value ('powershell.exe -NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "' + (Join-Path $dir 'finish.ps1') + '"')
  if ($Exe) { Set-ItemProperty -Path $k -Name 'MaterialMicOpen' -Value ('"' + $Exe + '"') }
  Set-Content -Path $result -Value 'restart'
}
"#;

/// Runs at the next sign-in after a restart: waits for the cable, makes it the microphone, puts the
/// playback device back and removes its own files.
const FINISH: &str = r#"
$dir = $PSScriptRoot
$ids = @(((Get-Content -Path (Join-Path $dir 'render.txt') -Raw)).Trim() -split '\|')
$until = (Get-Date).AddMinutes(3)
$found = $null
while ((Get-Date) -lt $until) {
  $found = Find-Cable
  if ($found) { break }
  Start-Sleep -Seconds 3
}
if ($found) {
  Start-Sleep -Seconds 2
  Use-Cable $found
  Log ('cable found after the restart: ' + $found)
  Guard-Render $ids 40
}
Remove-Item -Path $dir -Recurse -Force
"#;

/// Where the files of an install live (they stay after a restart is needed, until the last script ends).
fn work_dir() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(|p| std::path::PathBuf::from(p).join("MaterialMic"))
        .unwrap_or_else(std::env::temp_dir)
        .join("cable")
}

/// The two scripts as text: the C# glue, the helper functions and the part that is different.
fn script(body: &str) -> String {
    format!(
        "$ErrorActionPreference = 'SilentlyContinue'\n{}\nAdd-Type -TypeDefinition @'\n{}\n'@\n{}\n{}\n{}",
        LOG.trim(),
        CODE.trim(),
        COMMON.trim(),
        GUARD.trim(),
        body.trim()
    )
}

/// Downloads, installs, and sets the devices. `exe` is the program to open after a restart.
/// Blocks until it is done (it may wait for the person to answer Windows' prompts).
#[cfg(windows)]
pub fn install(exe: &Path) -> Outcome {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const NO_WINDOW: u32 = 0x0800_0000;

    let dir = work_dir();
    let _ = std::fs::remove_dir_all(&dir);
    if std::fs::create_dir_all(&dir).is_err() {
        return Outcome::Failed;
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
        return Outcome::Failed;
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
        return Outcome::Failed;
    }

    // PowerShell 5 reads a script without a byte order mark as ANSI, which would break accented paths.
    let write = |name: &str, body: &str| {
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(script(body).as_bytes());
        std::fs::write(dir.join(name), bytes).is_ok()
    };
    if !write("cable.ps1", MAIN) || !write("finish.ps1", FINISH) {
        return Outcome::Failed;
    }
    let child = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(dir.join("cable.ps1"))
        .arg(&setup)
        .arg(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn();
    let Ok(mut child) = child else {
        let _ = std::fs::remove_dir_all(&dir);
        return Outcome::Failed;
    };
    // The script says how it went as soon as it knows; it may keep the playback device in place a
    // while longer after that (and then cleans up after itself).
    let result = dir.join("result.txt");
    let mut said = String::new();
    let mut exited = false;
    for _ in 0..(8 * 60 * 4) {
        said = std::fs::read_to_string(&result).unwrap_or_default();
        if !said.trim().is_empty() {
            break;
        }
        if matches!(child.try_wait(), Ok(Some(_))) {
            exited = true;
            said = std::fs::read_to_string(&result).unwrap_or_default();
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let outcome = match said.trim_start_matches('\u{feff}').trim() {
        "ok" => Outcome::Ready,
        "restart" => Outcome::Restart,
        _ => Outcome::Failed,
    };
    if outcome == Outcome::Failed || (outcome == Outcome::Ready && exited) {
        let _ = child.kill();
        let _ = std::fs::remove_dir_all(&dir);
    }
    outcome
}

#[cfg(not(windows))]
pub fn install(_exe: &Path) -> Outcome {
    Outcome::Failed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_are_whole() {
        for body in [MAIN, FINISH] {
            let s = script(body);
            // The here-string closes at the start of a line, and both scripts use the shared helpers.
            assert!(s.contains("\n'@\n"));
            assert!(s.contains("function Find-Cable") && s.contains("[Audio]::Set"));
            assert_eq!(s.matches('{').count(), s.matches('}').count(), "braces match");
            assert_eq!(s.matches('(').count(), s.matches(')').count(), "parentheses match");
        }
    }
}

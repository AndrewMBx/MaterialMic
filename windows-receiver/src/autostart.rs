//! "Start with Windows": a value in the current user's Run key. Does nothing on other systems.

#[cfg(windows)]
pub fn set(on: bool) {
    if let Ok(exe) = std::env::current_exe() {
        set_for(&exe, on);
    }
}

/// The same for the program at `exe` (the installer sets it for the receiver it installs).
#[cfg(windows)]
pub fn set_for(exe: &std::path::Path, on: bool) {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ,
    };
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let command = wide(&format!("\"{}\" --minimized", exe.display()));
    let path = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    let name = wide("MaterialMic");
    unsafe {
        let mut key: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_SET_VALUE, &mut key) != 0 {
            return;
        }
        if on {
            RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, command.as_ptr() as *const u8, (command.len() * 2) as u32);
        } else {
            RegDeleteValueW(key, name.as_ptr());
        }
        RegCloseKey(key);
    }
}

#[cfg(not(windows))]
pub fn set(_on: bool) {}

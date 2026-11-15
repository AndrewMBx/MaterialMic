//! Windows 11 puts the icon of a new program in the "hidden icons" overflow of the taskbar, so
//! closing the window looks like the app vanished. The first time the receiver's icon is known to
//! Windows, it is asked to stay visible. If the person hides it later, that choice is respected
//! (nothing is changed once Windows has a setting for it). Does nothing on other systems.

#[cfg(windows)]
pub fn pin_once() {
    std::thread::spawn(|| {
        // Windows writes the icon's settings a moment after the icon is added.
        for wait in [1500u64, 3500, 8000] {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            if pin() {
                return;
            }
        }
    });
}

#[cfg(windows)]
fn pin() -> bool {
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD,
        REG_SZ,
    };
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let Some(name) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase())) else { return true };
    let root = wide("Control Panel\\NotifyIconSettings");
    let mut found = false;
    unsafe {
        let mut parent: HKEY = std::ptr::null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, root.as_ptr(), 0, KEY_READ, &mut parent) != 0 {
            // Older Windows has no such list: nothing to do.
            return true;
        }
        let mut index = 0u32;
        loop {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(parent, index, buf.as_mut_ptr(), &mut len, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                break;
            }
            index += 1;
            let sub = String::from_utf16_lossy(&buf[..len as usize]);
            let path = wide(&format!("Control Panel\\NotifyIconSettings\\{sub}"));
            let mut key: HKEY = std::ptr::null_mut();
            if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ | KEY_SET_VALUE, &mut key) != 0 {
                continue;
            }
            // Which program is it? The path of its .exe is stored with it.
            let exe_name = wide("ExecutablePath");
            let mut kind = 0u32;
            let mut size = 0u32;
            let mut mine = false;
            if RegQueryValueExW(key, exe_name.as_ptr(), std::ptr::null(), &mut kind, std::ptr::null_mut(), &mut size) == 0 && kind == REG_SZ && size >= 2 {
                let mut text = vec![0u16; (size as usize + 1) / 2];
                let mut size2 = (text.len() * 2) as u32;
                if RegQueryValueExW(key, exe_name.as_ptr(), std::ptr::null(), &mut kind, text.as_mut_ptr() as *mut u8, &mut size2) == 0 {
                    let text: Vec<u16> = text.into_iter().take_while(|&c| c != 0).collect();
                    mine = String::from_utf16_lossy(&text).to_lowercase().ends_with(&name);
                }
            }
            if mine {
                found = true;
                let promoted = wide("IsPromoted");
                // Only when Windows has no choice stored yet.
                let mut k2 = 0u32;
                let mut s2 = 0u32;
                let has = RegQueryValueExW(key, promoted.as_ptr(), std::ptr::null(), &mut k2, std::ptr::null_mut(), &mut s2) == 0;
                if !has {
                    let one = 1u32.to_le_bytes();
                    RegSetValueExW(key, promoted.as_ptr(), 0, REG_DWORD, one.as_ptr(), 4);
                }
            }
            RegCloseKey(key);
        }
        RegCloseKey(parent);
    }
    found
}

#[cfg(not(windows))]
pub fn pin_once() {}

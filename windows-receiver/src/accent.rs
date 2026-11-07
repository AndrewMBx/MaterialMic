//! The Windows accent color, so the window matches the rest of the system.

/// The accent color as `#rrggbb`, or `None` if it can't be read (not Windows, or no value).
/// `MATERIALMIC_ACCENT` overrides it, for trying colors and for screenshots.
pub fn system_accent() -> Option<String> {
    if let Ok(v) = std::env::var("MATERIALMIC_ACCENT") {
        if parse_hex(&v).is_some() {
            return Some(v);
        }
    }
    platform()
}

/// Like `system_accent`, as red, green, blue.
pub fn system_accent_rgb() -> Option<[u8; 3]> {
    let (r, g, b) = parse_hex(&system_accent()?)?;
    Some([r, g, b])
}

/// True when Windows is set to dark mode for apps.
pub fn apps_use_dark() -> bool {
    #[cfg(windows)]
    {
        return dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme") == Some(0);
    }
    #[cfg(not(windows))]
    false
}

/// True when the taskbar (and what comes out of it) is dark.
pub fn system_uses_dark() -> bool {
    #[cfg(windows)]
    {
        return dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme") == Some(0);
    }
    #[cfg(not(windows))]
    false
}

fn parse_hex(text: &str) -> Option<(u8, u8, u8)> {
    let t = text.strip_prefix('#')?;
    if t.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(t, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

#[cfg(windows)]
fn platform() -> Option<String> {
    // AccentColor is stored as 0xAABBGGRR.
    if let Some(v) = dword(r"Software\Microsoft\Windows\DWM", "AccentColor") {
        return Some(format!("#{:02x}{:02x}{:02x}", v & 0xff, (v >> 8) & 0xff, (v >> 16) & 0xff));
    }
    // ColorizationColor is stored as 0xAARRGGBB.
    dword(r"Software\Microsoft\Windows\DWM", "ColorizationColor")
        .map(|v| format!("#{:02x}{:02x}{:02x}", (v >> 16) & 0xff, (v >> 8) & 0xff, v & 0xff))
}

#[cfg(not(windows))]
fn platform() -> Option<String> {
    None
}

#[cfg(windows)]
fn dword(key: &str, name: &str) -> Option<u32> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (key, name) = (wide(key), wide(name));
    let mut value: u32 = 0;
    let mut size = std::mem::size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ptr(),
            RRF_RT_REG_DWORD,
            std::ptr::null_mut(),
            &mut value as *mut u32 as *mut _,
            &mut size,
        )
    };
    (status == 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::parse_hex;

    #[test]
    fn reads_hex_colors() {
        assert_eq!(parse_hex("#0078d4"), Some((0, 0x78, 0xd4)));
        assert_eq!(parse_hex("0078d4"), None);
        assert_eq!(parse_hex("#12345"), None);
        assert_eq!(parse_hex("#zzzzzz"), None);
    }
}

//! One copy of a program at a time: a named mutex that lives as long as the program does.

use std::ptr::null;
use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows_sys::Win32::System::Threading::CreateMutexW;

/// True if another copy already holds `name` (this one should step aside). Otherwise this copy takes
/// it and keeps it until the program ends (the handle is left open on purpose).
pub fn another_is_running(name: &str) -> bool {
    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let handle = CreateMutexW(null(), 0, wide.as_ptr());
        if handle.is_null() {
            return false;
        }
        GetLastError() == ERROR_ALREADY_EXISTS
    }
}

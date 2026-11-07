//! The buttons under the taskbar's picture of the window (mute, noise suppression, disconnect),
//! like the ones of a music player. The pictures on them are drawn here; Windows shows them.

use crate::gfx::{Canvas, Color};

pub const ID_MUTE: u32 = 4001;
pub const ID_NOISE: u32 = 4002;
pub const ID_BYE: u32 = 4003;

/// What the buttons show; they are made again when any of it changes.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Want {
    pub connected: bool,
    pub muted: bool,
    pub noise: bool,
    /// The taskbar is dark (the icons are white) or light (they are dark).
    pub dark: bool,
    /// Size of the icons, in pixels.
    pub px: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Glyph {
    Mic,
    MicOff,
    Noise,
    NoiseOff,
    Power,
}

impl Want {
    pub fn glyphs(&self) -> [Glyph; 3] {
        [
            if self.muted { Glyph::MicOff } else { Glyph::Mic },
            if self.noise { Glyph::Noise } else { Glyph::NoiseOff },
            Glyph::Power,
        ]
    }

    pub fn color(&self) -> Color {
        if self.dark {
            [255, 255, 255, 255]
        } else {
            [32, 32, 32, 255]
        }
    }
}

/// A square icon of `px` pixels (red, green, blue, alpha, not premultiplied).
pub fn glyph_rgba(g: Glyph, px: u32, c: Color) -> Option<Vec<u8>> {
    let mut cv = Canvas::new(px, px, px as f32 / 16.0)?;
    cv.clear([0, 0, 0, 0]);
    let (cx, cy, s) = (8.0, 8.0, 14.0);
    match g {
        Glyph::Mic => cv.icon_mic(cx, cy, s, c, false),
        Glyph::MicOff => cv.icon_mic(cx, cy, s, c, true),
        Glyph::Noise | Glyph::NoiseOff => {
            cv.icon_wave(cx, cy, s, c);
            if g == Glyph::NoiseOff {
                cv.line(cx - 0.36 * s, cy - 0.40 * s, cx + 0.36 * s, cy + 0.40 * s, 0.1 * s, c);
            }
        }
        Glyph::Power => cv.icon_power(cx, cy, s, c),
    }
    let mut out = cv.pixmap().data().to_vec();
    for p in out.chunks_exact_mut(4) {
        let a = p[3] as u32;
        if a > 0 && a < 255 {
            for v in &mut p[..3] {
                *v = ((*v as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some(out)
}

#[cfg(windows)]
pub use com::Thumbs;

#[cfg(windows)]
mod com {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::System::Com::{CoCreateInstance, CoInitializeEx};
    use windows_sys::Win32::UI::WindowsAndMessaging::DestroyIcon;

    const CLSID_TASKBAR_LIST: GUID = GUID { data1: 0x56FD_F344, data2: 0xFD6D, data3: 0x11D0, data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90] };
    const IID_TASKBAR_LIST3: GUID = GUID { data1: 0xEA1A_FB91, data2: 0x9E28, data3: 0x4B86, data4: [0x90, 0xE9, 0x9E, 0x9F, 0x8A, 0x5E, 0xEF, 0xAF] };

    /// The start of ITaskbarList3's table of functions (only what is used is typed).
    #[repr(C)]
    struct Vtbl {
        query_interface: usize,
        add_ref: usize,
        release: unsafe extern "system" fn(*mut c_void) -> u32,
        hr_init: unsafe extern "system" fn(*mut c_void) -> i32,
        // AddTab, DeleteTab, ActivateTab, SetActiveAlt (ITaskbarList), MarkFullscreenWindow
        // (ITaskbarList2), SetProgressValue, SetProgressState, RegisterTab, UnregisterTab,
        // SetTabOrder, SetTabActive (ITaskbarList3).
        skipped: [usize; 11],
        add_buttons: unsafe extern "system" fn(*mut c_void, HWND, u32, *const Button) -> i32,
        update_buttons: unsafe extern "system" fn(*mut c_void, HWND, u32, *const Button) -> i32,
    }

    #[repr(C)]
    struct Obj {
        vtbl: *const Vtbl,
    }

    /// THUMBBUTTON.
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Button {
        mask: i32,
        id: u32,
        bitmap: u32,
        icon: *mut c_void,
        tip: [u16; 260],
        flags: i32,
    }

    const THB_ICON: i32 = 2;
    const THB_TOOLTIP: i32 = 4;
    const THB_FLAGS: i32 = 8;
    const THBF_DISABLED: i32 = 1;

    pub struct Thumbs {
        list: *mut Obj,
        added: bool,
        shown: Option<Want>,
        icons: [*mut c_void; 3],
    }

    impl Thumbs {
        pub fn new() -> Self {
            Self { list: null_mut(), added: false, shown: None, icons: [null_mut(); 3] }
        }

        /// The window is new: its taskbar button has none of the buttons yet.
        pub fn window_created(&mut self) {
            self.added = false;
            self.shown = None;
        }

        fn list(&mut self) -> Option<*mut Obj> {
            if self.list.is_null() {
                unsafe {
                    CoInitializeEx(null(), 2);
                    let mut found: *mut c_void = null_mut();
                    let hr = CoCreateInstance(&CLSID_TASKBAR_LIST, null_mut(), 1, &IID_TASKBAR_LIST3, &mut found);
                    if hr < 0 || found.is_null() {
                        return None;
                    }
                    let obj = found as *mut Obj;
                    if ((*(*obj).vtbl).hr_init)(found) < 0 {
                        ((*(*obj).vtbl).release)(found);
                        return None;
                    }
                    self.list = obj;
                }
            }
            Some(self.list)
        }

        /// Puts the buttons on the window's taskbar button (`first`: it has just been created),
        /// or brings them up to date if `want` changed.
        pub fn sync(&mut self, hwnd: HWND, want: Want, tips: [&str; 3], first: bool) {
            if !first && (!self.added || self.shown == Some(want)) {
                return;
            }
            let Some(list) = self.list() else { return };
            let mut icons = [null_mut(); 3];
            let mut buttons = [Button { mask: 0, id: 0, bitmap: 0, icon: null_mut(), tip: [0; 260], flags: 0 }; 3];
            for (i, glyph) in want.glyphs().into_iter().enumerate() {
                if let Some(rgba) = glyph_rgba(glyph, want.px, want.color()) {
                    icons[i] = crate::winshell::make_icon_rgba(want.px, &rgba);
                }
                let b = &mut buttons[i];
                b.mask = THB_ICON | THB_TOOLTIP | THB_FLAGS;
                b.id = [ID_MUTE, ID_NOISE, ID_BYE][i];
                b.icon = icons[i];
                for (k, c) in tips[i].encode_utf16().take(259).enumerate() {
                    b.tip[k] = c;
                }
                // Muting and noise suppression need a phone; disconnecting too.
                b.flags = if want.connected { 0 } else { THBF_DISABLED };
            }
            let ok = unsafe {
                let vtbl = &*(*list).vtbl;
                let call = if self.added { vtbl.update_buttons } else { vtbl.add_buttons };
                call(list as *mut c_void, hwnd, 3, buttons.as_ptr()) >= 0
            };
            if ok {
                self.added = true;
                self.shown = Some(want);
                // The old pictures are no longer on the buttons.
                for old in std::mem::replace(&mut self.icons, icons) {
                    if !old.is_null() {
                        unsafe { DestroyIcon(old) };
                    }
                }
            } else {
                for new in icons {
                    if !new.is_null() {
                        unsafe { DestroyIcon(new) };
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_drawn_and_the_slash_changes_it() {
        let c = [255, 255, 255, 255];
        let pics: Vec<Vec<u8>> = [Glyph::Mic, Glyph::MicOff, Glyph::Noise, Glyph::NoiseOff, Glyph::Power].iter().map(|g| glyph_rgba(*g, 16, c).unwrap()).collect();
        for p in &pics {
            assert_eq!(p.len(), 16 * 16 * 4);
            assert!(p.chunks_exact(4).any(|px| px[3] > 200), "something is drawn");
            // White stays white (not premultiplied).
            assert!(p.chunks_exact(4).filter(|px| px[3] > 0).all(|px| px[0] >= 250));
        }
        assert_ne!(pics[0], pics[1]);
        assert_ne!(pics[2], pics[3]);
    }

    #[test]
    fn the_buttons_follow_the_state() {
        let mut w = Want { connected: true, muted: false, noise: true, dark: true, px: 16 };
        assert_eq!(w.glyphs(), [Glyph::Mic, Glyph::Noise, Glyph::Power]);
        w.muted = true;
        w.noise = false;
        assert_eq!(w.glyphs(), [Glyph::MicOff, Glyph::NoiseOff, Glyph::Power]);
    }
}

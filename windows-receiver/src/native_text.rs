//! Text drawn by Windows itself (GDI with ClearType) instead of our own rasterizer.
//!
//! This is optional (a switch in the preferences) so the two can be compared: Windows' text is
//! hinted to the pixel grid, ours keeps Inter's own shapes.

use std::collections::HashMap;
use std::ptr::null_mut;
use std::sync::Arc;
use windows_sys::Win32::Foundation::SIZE;
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, DeleteDC, DeleteObject, GetTextExtentPoint32W, GetTextMetricsW,
    SelectObject, SetBkMode, SetTextColor, TextOutW, BITMAPINFO, BITMAPINFOHEADER, HDC, HFONT, TEXTMETRICW,
};

/// One line of text as coverage: three values (red, green, blue stripe) per pixel.
pub struct Bitmap {
    pub w: usize,
    pub h: usize,
    /// Distance from the top to the baseline.
    pub ascent: i32,
    pub cov: Vec<u8>,
}

pub struct NativeText {
    dc: HDC,
    fonts: HashMap<(u32, bool), HFONT>,
    cache: HashMap<(String, u32, bool), Arc<Bitmap>>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl NativeText {
    pub fn new() -> Option<Self> {
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return None;
        }
        Some(Self { dc, fonts: HashMap::new(), cache: HashMap::new() })
    }

    fn select(&mut self, px: u32, semi: bool) {
        let dc = self.dc;
        let font = *self.fonts.entry((px, semi)).or_insert_with(|| unsafe {
            // ClearType quality (5), Segoe UI: the font the rest of Windows uses.
            CreateFontW(
                -(px as i32),
                0,
                0,
                0,
                if semi { 600 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").as_ptr(),
            )
        });
        unsafe {
            SelectObject(dc, font);
        }
    }

    /// Width in pixels.
    pub fn width(&mut self, s: &str, px: u32, semi: bool) -> f32 {
        self.select(px, semi);
        let text: Vec<u16> = s.encode_utf16().collect();
        let mut size = SIZE { cx: 0, cy: 0 };
        unsafe {
            GetTextExtentPoint32W(self.dc, text.as_ptr(), text.len() as i32, &mut size);
        }
        size.cx as f32
    }

    pub fn render(&mut self, s: &str, px: u32, semi: bool) -> Arc<Bitmap> {
        let key = (s.to_string(), px, semi);
        if let Some(found) = self.cache.get(&key) {
            return found.clone();
        }
        if self.cache.len() > 600 {
            self.cache.clear();
        }
        let bitmap = Arc::new(self.draw(s, px, semi));
        self.cache.insert(key, bitmap.clone());
        bitmap
    }

    fn draw(&mut self, s: &str, px: u32, semi: bool) -> Bitmap {
        let empty = Bitmap { w: 0, h: 0, ascent: 0, cov: Vec::new() };
        let width = self.width(s, px, semi) as usize + 4;
        let text: Vec<u16> = s.encode_utf16().collect();
        unsafe {
            let mut metrics: TEXTMETRICW = std::mem::zeroed();
            GetTextMetricsW(self.dc, &mut metrics);
            let height = metrics.tmHeight.max(1) as usize;
            if text.is_empty() || width == 0 {
                return empty;
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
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
            let bitmap = CreateDIBSection(self.dc, &info, 0, &mut bits, null_mut(), 0);
            if bitmap.is_null() || bits.is_null() {
                return empty;
            }
            let old = SelectObject(self.dc, bitmap);
            let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, width * height * 4);
            pixels.fill(255); // White paper, black ink: the ink is the coverage.
            SetBkMode(self.dc, 1);
            SetTextColor(self.dc, 0);
            TextOutW(self.dc, 2, 0, text.as_ptr(), text.len() as i32);
            let mut cov = Vec::with_capacity(width * height * 3);
            for px in pixels.chunks_exact(4) {
                // Memory order is blue, green, red.
                cov.extend_from_slice(&[255 - px[2], 255 - px[1], 255 - px[0]]);
            }
            SelectObject(self.dc, old);
            DeleteObject(bitmap);
            Bitmap { w: width, h: height, ascent: metrics.tmAscent, cov }
        }
    }
}

impl Drop for NativeText {
    fn drop(&mut self) {
        unsafe {
            for font in self.fonts.values() {
                DeleteObject(*font);
            }
            DeleteDC(self.dc);
        }
    }
}

//! A tiny software canvas: rounded shapes, icons and text drawn into one memory buffer.
//!
//! Everything is drawn by the CPU into a plain pixel buffer (no GPU, no web view), which keeps the
//! window's memory use to the buffer itself plus a few kilobytes of glyphs. Coordinates are
//! "logical" pixels; the canvas multiplies them by the screen scale.

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use std::collections::HashMap;
use tiny_skia::{Color as SkColor, FillRule, LineCap, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

/// Red, green, blue, alpha.
pub type Color = [u8; 4];

pub fn with_alpha(c: Color, a: u8) -> Color {
    [c[0], c[1], c[2], ((c[3] as u32 * a as u32) / 255) as u8]
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }
    pub fn inset(&self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }
    /// The top `h` of this rectangle, and what is left below it.
    pub fn split_top(&self, h: f32) -> (Rect, Rect) {
        let h = h.min(self.h);
        (Rect::new(self.x, self.y, self.w, h), Rect::new(self.x, self.y + h, self.w, self.h - h))
    }
    /// The left `w` of this rectangle, and what is left on the right.
    pub fn split_left(&self, w: f32) -> (Rect, Rect) {
        let w = w.min(self.w);
        (Rect::new(self.x, self.y, w, self.h), Rect::new(self.x + w, self.y, self.w - w, self.h))
    }
    /// The right `w` of this rectangle, and what is left on the left.
    pub fn split_right(&self, w: f32) -> (Rect, Rect) {
        let w = w.min(self.w);
        (Rect::new(self.x, self.y, self.w - w, self.h), Rect::new(self.right() - w, self.y, w, self.h))
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Weight {
    Regular,
    Semi,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Align {
    Left,
    Center,
    Right,
}

static REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.otf");
static SEMI: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.otf");
/// Height of a capital letter, as a fraction of the font size (Inter).
/// Text is drawn this much larger than the size asked for: the screen's sizes were chosen for
/// a font that looks bigger than Inter at the same number.
const TEXT_SCALE: f32 = 1.1;
/// Height of Inter's lowercase letters, as a fraction of its size.
const X_HEIGHT: f32 = 0.546;
const CAP_HEIGHT: f32 = 0.727;

struct Glyph {
    w: usize,
    h: usize,
    left: i32,
    top: i32,
    coverage: Vec<u8>,
}

pub struct Canvas {
    pm: Pixmap,
    pub scale: f32,
    fonts: [FontRef<'static>; 2],
    glyphs: HashMap<(u8, u16, u16, u8), Glyph>,
    clip: Option<Rect>,
    dry: bool,
    lcd: bool,
    /// Text drawn by Windows itself instead of by us (see `native_text`).
    #[cfg(windows)]
    native: Option<std::cell::RefCell<crate::native_text::NativeText>>,
}

impl Canvas {
    /// A canvas of `width` x `height` real pixels.
    pub fn new(width: u32, height: u32, scale: f32) -> Option<Self> {
        Some(Self {
            pm: Pixmap::new(width.max(1), height.max(1))?,
            scale,
            fonts: [FontRef::try_from_slice(REGULAR).ok()?, FontRef::try_from_slice(SEMI).ok()?],
            glyphs: HashMap::new(),
            clip: None,
            dry: false,
            lcd: false,
            #[cfg(windows)]
            native: None,
        })
    }

    pub fn width(&self) -> u32 {
        self.pm.width()
    }
    pub fn height(&self) -> u32 {
        self.pm.height()
    }

    /// Makes the buffer a new size (and scale). The old picture is lost.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        if (width.max(1), height.max(1)) != (self.pm.width(), self.pm.height()) {
            if let Some(pm) = Pixmap::new(width.max(1), height.max(1)) {
                self.pm = pm;
            }
        }
        if (scale - self.scale).abs() > f32::EPSILON {
            self.scale = scale;
            self.glyphs.clear();
        }
    }

    /// The pixels, 4 bytes each: red, green, blue, alpha (always opaque after `clear`).
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        self.pm.data_mut()
    }

    pub fn pixmap(&self) -> &Pixmap {
        &self.pm
    }

    pub fn clear(&mut self, c: Color) {
        self.pm.fill(SkColor::from_rgba8(c[0], c[1], c[2], c[3]));
    }

    /// A dry canvas draws nothing but still measures text: used to find what is under the mouse.
    pub fn set_dry(&mut self, dry: bool) {
        self.dry = dry;
    }

    /// LCD text uses the three color stripes of each pixel for sharper small text (like ClearType).
    /// Use Windows' own text drawing (experimental; does nothing on other systems).
    pub fn set_native_text(&mut self, on: bool) {
        #[cfg(windows)]
        {
            if on != self.native.is_some() {
                self.native = if on { crate::native_text::NativeText::new().map(std::cell::RefCell::new) } else { None };
            }
        }
        #[cfg(not(windows))]
        let _ = on;
    }

    pub fn set_lcd(&mut self, on: bool) {
        if on != self.lcd {
            self.lcd = on;
            self.glyphs.clear();
        }
    }

    /// Text drawn while a clip is set only shows inside it (shapes are not clipped).
    pub fn set_clip(&mut self, clip: Option<Rect>) {
        self.clip = clip;
    }

    fn paint(c: Color) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        p.anti_alias = true;
        p
    }

    fn transform(&self) -> Transform {
        Transform::from_scale(self.scale, self.scale)
    }

    fn fill(&mut self, path: &Path, c: Color) {
        if c[3] == 0 || self.dry {
            return;
        }
        let t = self.transform();
        self.pm.fill_path(path, &Self::paint(c), FillRule::Winding, t, None);
    }

    fn stroke(&mut self, path: &Path, width: f32, c: Color) {
        if self.dry {
            return;
        }
        let t = self.transform();
        let stroke = Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
        self.pm.stroke_path(path, &Self::paint(c), &stroke, t, None);
    }

    fn rrect_path(r: Rect, radii: [f32; 4]) -> Option<Path> {
        let lim = (r.w / 2.0).min(r.h / 2.0).max(0.0);
        let [tl, tr, br, bl] = radii.map(|v| v.clamp(0.0, lim));
        let k = 0.552_284_75;
        let (x, y, w, h) = (r.x, r.y, r.w, r.h);
        let mut pb = PathBuilder::new();
        pb.move_to(x + tl, y);
        pb.line_to(x + w - tr, y);
        pb.cubic_to(x + w - tr + k * tr, y, x + w, y + tr - k * tr, x + w, y + tr);
        pb.line_to(x + w, y + h - br);
        pb.cubic_to(x + w, y + h - br + k * br, x + w - br + k * br, y + h, x + w - br, y + h);
        pb.line_to(x + bl, y + h);
        pb.cubic_to(x + bl - k * bl, y + h, x, y + h - bl + k * bl, x, y + h - bl);
        pb.line_to(x, y + tl);
        pb.cubic_to(x, y + tl - k * tl, x + tl - k * tl, y, x + tl, y);
        pb.close();
        pb.finish()
    }

    pub fn fill_rrect(&mut self, r: Rect, radius: f32, c: Color) {
        self.fill_rrect4(r, [radius; 4], c);
    }

    /// Radii for the top-left, top-right, bottom-right and bottom-left corners.
    pub fn fill_rrect4(&mut self, r: Rect, radii: [f32; 4], c: Color) {
        if let Some(p) = Self::rrect_path(r, radii) {
            self.fill(&p, c);
        }
    }

    pub fn stroke_rrect(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        let rad = (radius - width / 2.0).max(0.0);
        if let Some(p) = Self::rrect_path(r.inset(width / 2.0), [rad; 4]) {
            self.stroke(&p, width, c);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Color) {
        let mut pb = PathBuilder::new();
        pb.push_circle(cx, cy, radius);
        if let Some(p) = pb.finish() {
            self.fill(&p, c);
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Color) {
        let mut pb = PathBuilder::new();
        pb.move_to(x0, y0);
        pb.line_to(x1, y1);
        if let Some(p) = pb.finish() {
            self.stroke(&p, width, c);
        }
    }

    // ----- icons -------------------------------------------------------------------------

    fn arc(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let n = ((a1 - a0).abs() / (std::f32::consts::PI / 2.0)).ceil().max(1.0) as usize;
        let step = (a1 - a0) / n as f32;
        for i in 0..n {
            let (t0, t1) = (a0 + step * i as f32, a0 + step * (i + 1) as f32);
            let k = 4.0 / 3.0 * ((t1 - t0) / 4.0).tan();
            let (p0, p3) = ((cx + r * t0.cos(), cy + r * t0.sin()), (cx + r * t1.cos(), cy + r * t1.sin()));
            if i == 0 {
                pb.move_to(p0.0, p0.1);
            }
            pb.cubic_to(
                p0.0 - k * r * t0.sin(),
                p0.1 + k * r * t0.cos(),
                p3.0 + k * r * t1.sin(),
                p3.1 - k * r * t1.cos(),
                p3.0,
                p3.1,
            );
        }
    }

    /// A microphone centered at (cx, cy), about `s` tall. With `off` it is crossed out; `gap` is
    /// the color behind it, used to cut the slash cleanly.
    pub fn icon_mic(&mut self, cx: f32, cy: f32, s: f32, c: Color, off: Option<Color>) {
        self.fill_rrect(Rect::new(cx - 0.16 * s, cy - 0.42 * s, 0.32 * s, 0.52 * s), 0.16 * s, c);
        let mut pb = PathBuilder::new();
        Self::arc(&mut pb, cx, cy - 0.06 * s, 0.30 * s, 0.0, std::f32::consts::PI);
        pb.move_to(cx, cy + 0.24 * s);
        pb.line_to(cx, cy + 0.40 * s);
        pb.move_to(cx - 0.14 * s, cy + 0.40 * s);
        pb.line_to(cx + 0.14 * s, cy + 0.40 * s);
        if let Some(p) = pb.finish() {
            self.stroke(&p, 0.07 * s, c);
        }
        if let Some(gap) = off {
            self.line(cx - 0.36 * s, cy - 0.40 * s, cx + 0.36 * s, cy + 0.40 * s, 0.20 * s, gap);
            self.line(cx - 0.36 * s, cy - 0.40 * s, cx + 0.36 * s, cy + 0.40 * s, 0.08 * s, c);
        }
    }

    /// A heart, filled.
    pub fn icon_heart(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let mut pb = PathBuilder::new();
        pb.move_to(cx, cy + 0.42 * s);
        pb.cubic_to(cx - 0.70 * s, cy - 0.02 * s, cx - 0.46 * s, cy - 0.52 * s, cx, cy - 0.20 * s);
        pb.cubic_to(cx + 0.46 * s, cy - 0.52 * s, cx + 0.70 * s, cy - 0.02 * s, cx, cy + 0.42 * s);
        pb.close();
        if let Some(p) = pb.finish() {
            self.fill(&p, c);
        }
    }

    /// The power symbol: a ring with a gap at the top and a bar going into it.
    pub fn icon_power(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let mut pb = PathBuilder::new();
        let gap = 0.75;
        Self::arc(&mut pb, cx, cy + 0.04 * s, 0.32 * s, -std::f32::consts::FRAC_PI_2 + gap, 1.5 * std::f32::consts::PI - gap);
        pb.move_to(cx, cy - 0.40 * s);
        pb.line_to(cx, cy - 0.04 * s);
        if let Some(p) = pb.finish() {
            self.stroke(&p, 0.1 * s, c);
        }
    }

    pub fn icon_chevron_down(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let mut pb = PathBuilder::new();
        pb.move_to(cx - 0.3 * s, cy - 0.12 * s);
        pb.line_to(cx, cy + 0.18 * s);
        pb.line_to(cx + 0.3 * s, cy - 0.12 * s);
        if let Some(p) = pb.finish() {
            self.stroke(&p, 0.12 * s, c);
        }
    }

    /// The chevron turned `t` (0 to 1) of a half turn, pointing down at 0 and up at 1.
    pub fn icon_chevron_turn(&mut self, cx: f32, cy: f32, s: f32, c: Color, t: f32) {
        let (sin, cos) = (t.clamp(0.0, 1.0) * std::f32::consts::PI).sin_cos();
        let turn = |x: f32, y: f32| (cx + x * cos - y * sin, cy + x * sin + y * cos);
        let mut pb = PathBuilder::new();
        let a = turn(-0.3 * s, -0.12 * s + 0.03 * s);
        let b = turn(0.0, 0.18 * s + 0.03 * s - 0.06 * s);
        let d = turn(0.3 * s, -0.12 * s + 0.03 * s);
        pb.move_to(a.0, a.1);
        pb.line_to(b.0, b.1);
        pb.line_to(d.0, d.1);
        if let Some(p) = pb.finish() {
            self.stroke(&p, 0.12 * s, c);
        }
    }

    pub fn icon_check(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let mut pb = PathBuilder::new();
        pb.move_to(cx - 0.3 * s, cy + 0.02 * s);
        pb.line_to(cx - 0.08 * s, cy + 0.24 * s);
        pb.line_to(cx + 0.32 * s, cy - 0.2 * s);
        if let Some(p) = pb.finish() {
            self.stroke(&p, 0.12 * s, c);
        }
    }

    /// A phone seen from the front, with radio waves on both sides.
    pub fn icon_phone(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.stroke_rrect(Rect::new(cx - 0.22 * s, cy - 0.42 * s, 0.44 * s, 0.84 * s), 0.1 * s, 0.06 * s, c);
        self.line(cx - 0.07 * s, cy - 0.32 * s, cx + 0.07 * s, cy - 0.32 * s, 0.05 * s, c);
        self.fill_circle(cx, cy + 0.31 * s, 0.035 * s, c);
        for side in [-1.0f32, 1.0] {
            let mut pb = PathBuilder::new();
            let (a0, a1) = if side < 0.0 { (2.3, 3.98) } else { (-0.84, 0.84) };
            Self::arc(&mut pb, cx, cy, 0.40 * s, a0, a1);
            if let Some(p) = pb.finish() {
                self.stroke(&p, 0.05 * s, with_alpha(c, 150));
            }
        }
    }

    pub fn icon_window_min(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.line(cx - 0.32 * s, cy, cx + 0.32 * s, cy, 0.1 * s, c);
    }

    pub fn icon_window_max(&mut self, cx: f32, cy: f32, s: f32, c: Color, restore: bool) {
        if restore {
            self.stroke_rrect(Rect::new(cx - 0.34 * s, cy - 0.16 * s, 0.50 * s, 0.50 * s), 0.1 * s, 0.1 * s, c);
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 0.16 * s, cy - 0.16 * s);
            pb.line_to(cx - 0.16 * s, cy - 0.32 * s);
            pb.line_to(cx + 0.32 * s, cy - 0.32 * s);
            pb.line_to(cx + 0.32 * s, cy + 0.16 * s);
            pb.line_to(cx + 0.16 * s, cy + 0.16 * s);
            if let Some(p) = pb.finish() {
                self.stroke(&p, 0.1 * s, c);
            }
        } else {
            self.stroke_rrect(Rect::new(cx - 0.32 * s, cy - 0.32 * s, 0.64 * s, 0.64 * s), 0.12 * s, 0.1 * s, c);
        }
    }

    /// A cross, turned by `angle` radians (it spins a quarter turn when hovered).
    pub fn icon_window_close(&mut self, cx: f32, cy: f32, s: f32, c: Color, angle: f32) {
        let (sin, cos) = angle.sin_cos();
        let d = 0.28 * s;
        for (x, y) in [(d, d), (d, -d)] {
            let (rx, ry) = (x * cos - y * sin, x * sin + y * cos);
            self.line(cx - rx, cy - ry, cx + rx, cy + ry, 0.1 * s, c);
        }
    }

    /// Five bars of different heights: sound.
    pub fn icon_wave(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        for (i, h) in [0.25f32, 0.55, 0.8, 0.45, 0.25].iter().enumerate() {
            let x = cx + (i as f32 - 2.0) * 0.2 * s;
            self.line(x, cy - h * s / 2.0, x, cy + h * s / 2.0, 0.1 * s, c);
        }
    }

    /// Two sliders: the "settings" icon.
    pub fn icon_tune(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        for (y, knob) in [(cy - 0.2 * s, -0.12f32), (cy + 0.2 * s, 0.14)] {
            self.line(cx - 0.36 * s, y, cx + 0.36 * s, y, 0.08 * s, with_alpha(c, 160));
            self.fill_circle(cx + knob * s, y, 0.13 * s, c);
        }
    }

    /// A small phone (portrait) for lists.
    pub fn icon_phone_small(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.fill_rrect(Rect::new(cx - 0.2 * s, cy - 0.38 * s, 0.4 * s, 0.76 * s), 0.08 * s, c);
    }

    /// A small desktop computer: screen on a stand.
    pub fn icon_computer(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.fill_rrect(Rect::new(cx - 0.4 * s, cy - 0.34 * s, 0.8 * s, 0.52 * s), 0.07 * s, c);
        self.line(cx, cy + 0.2 * s, cx, cy + 0.34 * s, 0.09 * s, c);
        self.line(cx - 0.2 * s, cy + 0.36 * s, cx + 0.2 * s, cy + 0.36 * s, 0.09 * s, c);
    }

    /// A speaker with sound waves.
    pub fn icon_speaker(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let mut pb = PathBuilder::new();
        pb.move_to(cx - 0.36 * s, cy - 0.12 * s);
        pb.line_to(cx - 0.18 * s, cy - 0.12 * s);
        pb.line_to(cx + 0.04 * s, cy - 0.32 * s);
        pb.line_to(cx + 0.04 * s, cy + 0.32 * s);
        pb.line_to(cx - 0.18 * s, cy + 0.12 * s);
        pb.line_to(cx - 0.36 * s, cy + 0.12 * s);
        pb.close();
        if let Some(p) = pb.finish() {
            self.fill(&p, c);
        }
        for (r, a) in [(0.2f32, 255u8), (0.34, 150)] {
            let mut pb = PathBuilder::new();
            Self::arc(&mut pb, cx + 0.04 * s, cy, r * s, -0.9, 0.9);
            if let Some(p) = pb.finish() {
                self.stroke(&p, 0.07 * s, with_alpha(c, a));
            }
        }
    }

    // ----- text --------------------------------------------------------------------------

    fn font(&self, w: Weight) -> &FontRef<'static> {
        &self.fonts[(w == Weight::Semi) as usize]
    }

    /// Width of `s` in logical pixels.
    pub fn text_width(&self, s: &str, size: f32, w: Weight) -> f32 {
        #[cfg(windows)]
        if let Some(native) = &self.native {
            let px = Self::native_px(size * self.scale);
            return native.borrow_mut().width(s, px, w == Weight::Semi) / self.scale;
        }
        let size = size * TEXT_SCALE;
        let font = self.font(w);
        let scaled = font.as_scaled(PxScale::from(size * 4.0));
        let mut pen = 0.0;
        let mut prev: Option<GlyphId> = None;
        for ch in s.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = prev {
                pen += scaled.kern(p, id);
            }
            pen += scaled.h_advance(id);
            prev = Some(id);
        }
        pen / 4.0
    }

    /// `s` shortened with "…" until it fits in `max_w`.
    pub fn fit(&self, s: &str, max_w: f32, size: f32, w: Weight) -> String {
        if self.text_width(s, size, w) <= max_w {
            return s.to_string();
        }
        let mut out: String = s.to_string();
        while !out.is_empty() {
            out.pop();
            let candidate = format!("{}…", out.trim_end());
            if self.text_width(&candidate, size, w) <= max_w {
                return candidate;
            }
        }
        "…".to_string()
    }

    /// `s` broken into lines no wider than `max_w`.
    pub fn wrap(&self, s: &str, max_w: f32, size: f32, w: Weight) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in s.split_whitespace() {
            let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && self.text_width(&candidate, size, w) > max_w {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = candidate;
            }
        }
        if !line.is_empty() {
            lines.push(line);
        }
        lines
    }

    /// Draws `s` with its capital letters centered on `cy`. `x` is the left, center or right edge.
    ///
    /// Letters sit on a third-of-a-pixel grid sideways (so spacing stays even), and with LCD text
    /// on, each color channel gets its own coverage, like ClearType.
    pub fn text(&mut self, s: &str, x: f32, cy: f32, size: f32, w: Weight, c: Color, align: Align) {
        if self.dry {
            return;
        }
        let width = self.text_width(s, size, w);
        let left = match align {
            Align::Left => x,
            Align::Center => x - width / 2.0,
            Align::Right => x - width,
        };
        #[cfg(windows)]
        if self.native.is_some() {
            self.text_native(s, left, cy, size, w, c);
            return;
        }
        let size = size * TEXT_SCALE;
        let scale = self.scale;
        let px = size * scale;
        let baseline = ((cy + size * CAP_HEIGHT / 2.0) * scale).round() as i32;
        let which = (w == Weight::Semi) as u8;
        let light = (c[0] as u32 + c[1] as u32 + c[2] as u32) > 384;
        let lcd = self.lcd;
        let font = self.fonts[which as usize].clone();
        let scaled = font.as_scaled(PxScale::from(px));
        let clip = self.clip.map(|r| {
            (
                (r.x * scale).floor() as i32,
                (r.y * scale).floor() as i32,
                (r.right() * scale).ceil() as i32,
                (r.bottom() * scale).ceil() as i32,
            )
        });
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let mut pen = left * scale;
        let mut prev: Option<GlyphId> = None;
        for ch in s.chars() {
            let id = font.glyph_id(ch);
            if let Some(p) = prev {
                pen += scaled.kern(p, id);
            }
            prev = Some(id);
            let mut origin = pen.floor() as i32;
            let mut step = ((pen - pen.floor()) * 3.0).round() as u8;
            if step == 3 {
                step = 0;
                origin += 1;
            }
            pen += scaled.h_advance(id);
            if ch == ' ' {
                continue;
            }
            let key = (which, id.0, (px * 4.0) as u16, step | (light as u8) << 2 | (lcd as u8) << 3);
            if !self.glyphs.contains_key(&key) {
                let glyph = Self::rasterize(&font, id, px, step, light, lcd);
                self.glyphs.insert(key, glyph);
            }
            let g = &self.glyphs[&key];
            let data = self.pm.data_mut();
            for gy in 0..g.h {
                let y = baseline + g.top + gy as i32;
                if y < 0 || y >= ph {
                    continue;
                }
                if let Some((_, cy0, _, cy1)) = clip {
                    if y < cy0 || y >= cy1 {
                        continue;
                    }
                }
                for gx in 0..g.w {
                    let cov = &g.coverage[(gy * g.w + gx) * 3..(gy * g.w + gx) * 3 + 3];
                    if cov[0] | cov[1] | cov[2] == 0 {
                        continue;
                    }
                    let x = origin + g.left + gx as i32;
                    if x < 0 || x >= pw {
                        continue;
                    }
                    if let Some((cx0, _, cx1, _)) = clip {
                        if x < cx0 || x >= cx1 {
                            continue;
                        }
                    }
                    let i = ((y * pw + x) * 4) as usize;
                    for k in 0..3 {
                        let a = cov[k] as u32 * c[3] as u32 / 255;
                        let d = data[i + k] as u32;
                        data[i + k] = ((d * (255 - a) + c[k] as u32 * a + 127) / 255) as u8;
                    }
                }
            }
        }
    }

    /// The size, in whole pixels, Windows' text is drawn at.
    #[cfg(windows)]
    fn native_px(size: f32) -> u32 {
        (size * 1.02).round().max(6.0) as u32
    }

    /// `text` with Windows' own rasterizer.
    #[cfg(windows)]
    fn text_native(&mut self, s: &str, left: f32, cy: f32, size: f32, w: Weight, c: Color) {
        let Some(native) = &self.native else { return };
        let scale = self.scale;
        let px = Self::native_px(size * scale);
        let bmp = native.borrow_mut().render(s, px, w == Weight::Semi);
        if bmp.w == 0 {
            return;
        }
        // Capital letters centered on `cy`, like our own text.
        let baseline = (cy * scale + px as f32 * 0.36).round() as i32;
        let top = baseline - bmp.ascent;
        let origin = (left * scale).round() as i32 - 2;
        let clip = self.clip.map(|r| {
            (
                (r.x * scale).floor() as i32,
                (r.y * scale).floor() as i32,
                (r.right() * scale).ceil() as i32,
                (r.bottom() * scale).ceil() as i32,
            )
        });
        let (pw, ph) = (self.pm.width() as i32, self.pm.height() as i32);
        let lcd = self.lcd;
        let data = self.pm.data_mut();
        for gy in 0..bmp.h {
            let y = top + gy as i32;
            if y < 0 || y >= ph {
                continue;
            }
            if let Some((_, cy0, _, cy1)) = clip {
                if y < cy0 || y >= cy1 {
                    continue;
                }
            }
            for gx in 0..bmp.w {
                let at = (gy * bmp.w + gx) * 3;
                let mut cov = [bmp.cov[at], bmp.cov[at + 1], bmp.cov[at + 2]];
                if cov[0] | cov[1] | cov[2] == 0 {
                    continue;
                }
                if !lcd {
                    let gray = ((cov[0] as u32 + cov[1] as u32 + cov[2] as u32) / 3) as u8;
                    cov = [gray; 3];
                }
                let x = origin + gx as i32;
                if x < 0 || x >= pw {
                    continue;
                }
                if let Some((cx0, _, cx1, _)) = clip {
                    if x < cx0 || x >= cx1 {
                        continue;
                    }
                }
                let i = ((y * pw + x) * 4) as usize;
                for k in 0..3 {
                    let a = cov[k] as u32 * c[3] as u32 / 255;
                    let d = data[i + k] as u32;
                    data[i + k] = ((d * (255 - a) + c[k] as u32 * a + 127) / 255) as u8;
                }
            }
        }
    }

    /// One glyph as coverage (three values per pixel: red, green, blue).
    fn rasterize(font: &FontRef<'static>, id: GlyphId, px: f32, step: u8, light: bool, lcd: bool) -> Glyph {
        let empty = Glyph { w: 0, h: 0, left: 0, top: 0, coverage: Vec::new() };
        // With LCD text the glyph is drawn three times as wide, one column per color stripe.
        let (sx, offset) = if lcd { (3.0, step as f32) } else { (1.0, step as f32 / 3.0) };
        // Light hinting: stretch the letters up or down a little so the lowercase height lands on
        // whole pixels, which keeps the tops of letters crisp instead of half-gray.
        let xh = X_HEIGHT * px;
        let fit_y = if xh >= 3.0 { (xh.round() / xh).clamp(0.93, 1.07) } else { 1.0 };
        let glyph = id.with_scale_and_position(PxScale { x: px * sx, y: px * fit_y }, ab_glyph::point(offset, 0.0));
        let Some(outline) = font.outline_glyph(glyph) else { return empty };
        let b = outline.px_bounds();
        let (bx, by) = (b.min.x.floor() as i32, b.min.y.floor() as i32);
        let (bw, bh) = ((b.max.x.ceil() as i32 - bx).max(0) as usize, (b.max.y.ceil() as i32 - by).max(0) as usize);
        if bw == 0 || bh == 0 {
            return empty;
        }
        let mut raw = vec![0f32; bw * bh];
        outline.draw(|x, y, cov| {
            let (x, y) = (x as usize, y as usize);
            if x < bw && y < bh {
                raw[y * bw + x] = cov;
            }
        });
        // Light text on a dark ground looks thinner than dark on light; thicken it a bit.
        let tone = |v: f32| ((if light { v.clamp(0.0, 1.0).powf(0.8) } else { v.clamp(0.0, 1.0) }) * 255.0) as u8;
        if !lcd {
            let mut coverage = Vec::with_capacity(bw * bh * 3);
            for v in &raw {
                let t = tone(*v);
                coverage.extend_from_slice(&[t, t, t]);
            }
            return Glyph { w: bw, h: bh, left: bx, top: by, coverage };
        }
        // Pixel columns that the stripes (and the filter's reach) touch.
        let first = (bx - 2).div_euclid(3);
        let last = (bx + bw as i32 + 2 + 2).div_euclid(3);
        let pw = (last - first).max(1) as usize;
        const FIR: [f32; 5] = [8.0 / 256.0, 77.0 / 256.0, 86.0 / 256.0, 77.0 / 256.0, 8.0 / 256.0];
        let mut coverage = vec![0u8; pw * bh * 3];
        for y in 0..bh {
            for p in 0..pw {
                for ch in 0..3 {
                    let stripe = (first + p as i32) * 3 + ch as i32 - bx;
                    let mut sum = 0.0;
                    for (k, weight) in FIR.iter().enumerate() {
                        let sx = stripe + k as i32 - 2;
                        if sx >= 0 && (sx as usize) < bw {
                            sum += raw[y * bw + sx as usize] * weight;
                        }
                    }
                    coverage[(y * pw + p) * 3 + ch] = tone(sum);
                }
            }
        }
        Glyph { w: pw, h: bh, left: first, top: by, coverage }
    }
}

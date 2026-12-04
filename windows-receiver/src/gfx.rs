//! A tiny software canvas: rounded shapes, icons and text drawn into one memory buffer.
//!
//! Everything is drawn by the CPU into a plain pixel buffer (no GPU, no web view), which keeps the
//! window's memory use to the buffer itself plus a few kilobytes of glyphs. Coordinates are
//! "logical" pixels; the canvas multiplies them by the screen scale.

use ab_glyph::{Font, FontRef, GlyphId, PxScale, ScaleFont};
use std::collections::HashMap;
use tiny_skia::{Color as SkColor, FillRule, LineCap, Mask, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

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
    /// The same clip as a mask, for shapes (text is clipped by its own code).
    mask: Option<Mask>,
    dry: bool,
    /// How opaque everything drawn is (255: fully); for fading one part of the picture.
    alpha: u8,
    /// Everything is drawn this far (logical pixels) from where it is asked to be.
    offset: (f32, f32),
    lcd: bool,
}

/// The pictures of the preferences' list (see `Canvas::icon_filling`).
#[derive(Clone, Copy)]
pub enum PrefIcon {
    Computer,
    Palette,
    Keyboard,
    Speaker,
    Phone,
    Info,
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
            mask: None,
            dry: false,
            alpha: 255,
            offset: (0.0, 0.0),
            lcd: false,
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
                self.mask = None;
                self.clip = None;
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
    /// Everything drawn from now on is this opaque (0 to 1), until set back to 1.
    pub fn alpha(&self) -> f32 {
        self.alpha as f32 / 255.0
    }

    pub fn offset(&self) -> (f32, f32) {
        self.offset
    }

    pub fn set_alpha(&mut self, alpha: f32) {
        self.alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    }

    /// Moves everything drawn from now on (logical pixels); set back to (0, 0) when done.
    pub fn set_offset(&mut self, dx: f32, dy: f32) {
        self.offset = (dx, dy);
    }

    pub fn set_dry(&mut self, dry: bool) {
        self.dry = dry;
    }

    /// LCD text uses the three color stripes of each pixel for sharper small text (like ClearType).
    pub fn set_lcd(&mut self, on: bool) {
        if on != self.lcd {
            self.lcd = on;
            self.glyphs.clear();
        }
    }

    /// Text and shapes drawn while a clip is set only show inside it.
    pub fn set_clip(&mut self, clip: Option<Rect>) {
        self.clip = clip;
        let scale = self.scale;
        self.mask = clip.and_then(|r| {
            let mut mask = Mask::new(self.pm.width(), self.pm.height())?;
            let rect = tiny_skia::Rect::from_xywh(r.x * scale, r.y * scale, (r.w * scale).max(0.01), (r.h * scale).max(0.01))?;
            mask.fill_path(&PathBuilder::from_rect(rect), FillRule::Winding, false, Transform::identity());
            Some(mask)
        });
    }

    /// Like [`Canvas::set_clip`], with rounded corners, and in the same coordinates as the drawing (the offset is
    /// applied): shapes drawn while it is set stay inside a rounded panel.
    pub fn set_clip_round(&mut self, clip: Option<(Rect, f32)>) {
        self.clip = clip.map(|(r, _)| r);
        let scale = self.scale;
        self.mask = clip.and_then(|(r, radius)| {
            let mut mask = Mask::new(self.pm.width(), self.pm.height())?;
            let scaled = Rect::new((r.x + self.offset.0) * scale, (r.y + self.offset.1) * scale, (r.w * scale).max(0.01), (r.h * scale).max(0.01));
            let path = Self::rrect_path(scaled, [radius * scale; 4])?;
            mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
            Some(mask)
        });
    }

    /// True while a frame is only being measured (nothing is drawn).
    pub fn is_dry(&self) -> bool {
        self.dry
    }

    /// A copy of what is drawn so far in a square of real pixels (None if it is not inside).
    pub fn copy_region(&self, x: i32, y: i32, side: u32) -> Option<Pixmap> {
        if self.dry {
            return None;
        }
        self.pm.clone_rect(tiny_skia::IntRect::from_xywh(x, y, side, side)?)
    }

    /// Draws a ready-made round or square picture centered on (cx, cy), `size` (logical pixels)
    /// wide, scaled smoothly.
    pub fn composite_scaled(&mut self, layer: &Pixmap, cx: f32, cy: f32, size: f32) {
        if self.dry {
            return;
        }
        let target = size * self.scale;
        let k = target / layer.width() as f32;
        let x = (cx + self.offset.0) * self.scale - target / 2.0;
        let y = (cy + self.offset.1) * self.scale - target / 2.0;
        let paint = tiny_skia::PixmapPaint { opacity: self.alpha as f32 / 255.0, quality: tiny_skia::FilterQuality::Bilinear, ..tiny_skia::PixmapPaint::default() };
        self.pm.draw_pixmap(0, 0, layer.as_ref(), &paint, Transform::from_row(k, 0.0, 0.0, k, x, y), self.mask.as_ref());
    }

    /// A copy of what is drawn so far in a rectangle (logical pixels).
    pub fn copy_rect(&self, r: Rect) -> Option<Pixmap> {
        if self.dry {
            return None;
        }
        let k = self.scale;
        self.pm.clone_rect(tiny_skia::IntRect::from_xywh((r.x * k).round() as i32, (r.y * k).round() as i32, (r.w * k).round() as u32, (r.h * k).round() as u32)?)
    }

    /// A copy of the picture from row `y` (real pixels) down to the bottom, the whole width.
    pub fn snapshot_below(&self, y: u32) -> Option<Pixmap> {
        if self.dry || y >= self.pm.height() {
            return None;
        }
        self.pm.clone_rect(tiny_skia::IntRect::from_xywh(0, y as i32, self.pm.width(), self.pm.height() - y)?)
    }

    /// Puts back what `snapshot_below` took (a plain copy of the rows). False if it does not fit.
    pub fn paste_below(&mut self, img: &Pixmap, y: u32) -> bool {
        let w = self.pm.width() as usize;
        let start = y as usize * w * 4;
        if self.dry || img.width() as usize != w || start + img.data().len() != self.pm.data().len() {
            return false;
        }
        self.pm.data_mut()[start..].copy_from_slice(img.data());
        true
    }

    /// Puts a ready-made picture on the canvas, its top left corner at (x, y) real pixels.
    pub fn composite(&mut self, layer: &Pixmap, x: i32, y: i32) {
        if self.dry {
            return;
        }
        let paint = tiny_skia::PixmapPaint { opacity: self.alpha as f32 / 255.0, ..tiny_skia::PixmapPaint::default() };
        let (x, y) = (x + (self.offset.0 * self.scale).round() as i32, y + (self.offset.1 * self.scale).round() as i32);
        self.pm.draw_pixmap(x, y, layer.as_ref(), &paint, Transform::identity(), self.mask.as_ref());
    }

    fn paint(c: Color) -> Paint<'static> {
        let mut p = Paint::default();
        p.set_color_rgba8(c[0], c[1], c[2], c[3]);
        p.anti_alias = true;
        p
    }

    fn transform(&self) -> Transform {
        Transform::from_row(self.scale, 0.0, 0.0, self.scale, self.offset.0 * self.scale, self.offset.1 * self.scale)
    }

    fn fill(&mut self, path: &Path, c: Color) {
        let c = with_alpha(c, self.alpha);
        if c[3] == 0 || self.dry {
            return;
        }
        let t = self.transform();
        self.pm.fill_path(path, &Self::paint(c), FillRule::Winding, t, self.mask.as_ref());
    }

    fn stroke(&mut self, path: &Path, width: f32, c: Color) {
        if self.dry {
            return;
        }
        let t = self.transform();
        let stroke = Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
        self.pm.stroke_path(path, &Self::paint(with_alpha(c, self.alpha)), &stroke, t, self.mask.as_ref());
    }

    /// A line through the points, with round ends and joins.
    pub fn polyline(&mut self, pts: &[(f32, f32)], width: f32, c: Color) {
        let mut pb = PathBuilder::new();
        for (i, p) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(p.0, p.1);
            } else {
                pb.line_to(p.0, p.1);
            }
        }
        if let Some(path) = pb.finish() {
            self.stroke(&path, width, c);
        }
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

    /// The ring between a rounded rectangle and a smaller one inside it (a shadow that only
    /// paints where it shows, not under the thing that covers it).
    pub fn fill_ring(&mut self, outer: Rect, outer_radius: f32, inner: Rect, inner_radius: f32, c: Color) {
        let c = with_alpha(c, self.alpha);
        if c[3] == 0 || self.dry {
            return;
        }
        let (Some(a), Some(b)) = (Self::rrect_path(outer, [outer_radius; 4]), Self::rrect_path(inner, [inner_radius; 4])) else { return };
        let mut pb = PathBuilder::new();
        pb.push_path(&a);
        pb.push_path(&b);
        if let Some(path) = pb.finish() {
            let t = self.transform();
            self.pm.fill_path(&path, &Self::paint(c), FillRule::EvenOdd, t, self.mask.as_ref());
        }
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

    /// The right end of a bar, as the complement of a rounded left part: its right corners are
    /// rounded (`outer`), and on the left, where it meets the other part, its corners are
    /// reversed: they flare out by `inner` (to the left of `r`) along the top and bottom edges
    /// instead of rounding in.
    pub fn fill_flared_end(&mut self, r: Rect, outer: f32, inner: f32, c: Color) {
        let outer = outer.clamp(0.0, (r.h / 2.0).min(r.w - 1.0).max(0.0));
        let inner = inner.clamp(0.0, r.h / 2.0);
        let k = 0.552_284_75;
        let (x, y, right, bottom) = (r.x, r.y, r.right(), r.y + r.h);
        let mut pb = PathBuilder::new();
        pb.move_to(x - inner, y);
        pb.line_to(right - outer, y);
        pb.cubic_to(right - outer + k * outer, y, right, y + outer - k * outer, right, y + outer);
        pb.line_to(right, bottom - outer);
        pb.cubic_to(right, bottom - outer + k * outer, right - outer + k * outer, bottom, right - outer, bottom);
        pb.line_to(x - inner, bottom);
        pb.cubic_to(x - inner + k * inner, bottom, x, bottom - inner + k * inner, x, bottom - inner);
        pb.line_to(x, y + inner);
        pb.cubic_to(x, y + inner - k * inner, x - inner + k * inner, y, x - inner, y);
        pb.close();
        if let Some(p) = pb.finish() {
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

    /// Like `arc`, for a path that is already at the start of the arc.
    fn arc_to(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, a0: f32, a1: f32) {
        let n = ((a1 - a0).abs() / (std::f32::consts::PI / 2.0)).ceil().max(1.0) as usize;
        let step = (a1 - a0) / n as f32;
        for i in 0..n {
            let (t0, t1) = (a0 + step * i as f32, a0 + step * (i + 1) as f32);
            let k = 4.0 / 3.0 * ((t1 - t0) / 4.0).tan();
            let (p0, p3) = ((cx + r * t0.cos(), cy + r * t0.sin()), (cx + r * t1.cos(), cy + r * t1.sin()));
            pb.cubic_to(p0.0 - k * r * t0.sin(), p0.1 + k * r * t0.cos(), p3.0 + k * r * t1.sin(), p3.1 - k * r * t1.cos(), p3.0, p3.1);
        }
    }

    /// The Material "favorite" heart, `s` wide and centered on (cx, cy).
    pub fn icon_heart(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        // The icon is drawn on a 24 unit grid; its heart is 20 wide and 18.35 tall.
        let k = s / 20.0;
        let (x, y) = (|v: f32| cx + (v - 12.0) * k, |v: f32| cy + (v - 12.175) * k);
        let mut pb = PathBuilder::new();
        pb.move_to(x(12.0), y(21.35));
        pb.line_to(x(10.55), y(20.03));
        pb.cubic_to(x(5.4), y(15.36), x(2.0), y(12.28), x(2.0), y(8.5));
        pb.cubic_to(x(2.0), y(5.42), x(4.42), y(3.0), x(7.5), y(3.0));
        pb.cubic_to(x(9.24), y(3.0), x(10.91), y(3.81), x(12.0), y(5.09));
        pb.cubic_to(x(13.09), y(3.81), x(14.76), y(3.0), x(16.5), y(3.0));
        pb.cubic_to(x(19.58), y(3.0), x(22.0), y(5.42), x(22.0), y(8.5));
        pb.cubic_to(x(22.0), y(12.28), x(18.6), y(15.36), x(13.45), y(20.04));
        pb.line_to(x(12.0), y(21.35));
        pb.close();
        if let Some(p) = pb.finish() {
            self.fill(&p, c);
        }
    }

    /// The power symbol: a ring with a gap at the top and a bar going into it.
    /// A plus sign.
    pub fn icon_plus(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.line(cx - 0.3 * s, cy, cx + 0.3 * s, cy, 0.1 * s, c);
        self.line(cx, cy - 0.3 * s, cx, cy + 0.3 * s, 0.1 * s, c);
    }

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

    /// The chevron turned `t` (0 to 1) of a half turn, pointing down at 0 and up at 1 (a spring may
    /// carry it a little past either end).
    pub fn icon_chevron_turn(&mut self, cx: f32, cy: f32, s: f32, c: Color, t: f32) {
        let (sin, cos) = (t.clamp(-0.2, 1.2) * std::f32::consts::PI).sin_cos();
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

    /// A microphone, `s` tall; with `slashed` a line goes across it (muted).
    pub fn icon_mic(&mut self, cx: f32, cy: f32, s: f32, c: Color, slashed: bool) {
        let w = 0.3 * s;
        self.fill_rrect(Rect::new(cx - w / 2.0, cy - 0.46 * s, w, 0.56 * s), w / 2.0, c);
        let mut pb = PathBuilder::new();
        Self::arc(&mut pb, cx, cy - 0.04 * s, 0.27 * s, 0.0, std::f32::consts::PI);
        pb.move_to(cx, cy + 0.23 * s);
        pb.line_to(cx, cy + 0.42 * s);
        if let Some(p) = pb.finish() {
            self.stroke(&p, 0.09 * s, c);
        }
        if slashed {
            self.line(cx - 0.36 * s, cy - 0.40 * s, cx + 0.36 * s, cy + 0.40 * s, 0.1 * s, c);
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
    /// A painter's palette: a round board with a few dabs of color.
    pub fn icon_palette(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let r = 0.42 * s;
        self.stroke_rrect(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), r, 0.09 * s, c);
        for (dx, dy) in [(-0.2, -0.12), (0.0, -0.24), (0.2, -0.12), (-0.18, 0.12)] {
            self.fill_circle(cx + dx * s, cy + dy * s, 0.06 * s, c);
        }
    }

    /// A keyboard: a rounded board with rows of keys.
    pub fn icon_keyboard(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.stroke_rrect(Rect::new(cx - 0.45 * s, cy - 0.28 * s, 0.9 * s, 0.56 * s), 0.1 * s, 0.09 * s, c);
        for k in 0..3 {
            self.fill_circle(cx + (k as f32 - 1.0) * 0.22 * s, cy - 0.08 * s, 0.05 * s, c);
        }
        self.line(cx - 0.2 * s, cy + 0.12 * s, cx + 0.2 * s, cy + 0.12 * s, 0.09 * s, c);
    }

    /// A pencil (rename): a slanted bar with a point, and a line under it.
    pub fn icon_edit(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.line(cx + 0.24 * s, cy - 0.24 * s, cx - 0.14 * s, cy + 0.14 * s, 0.17 * s, c);
        self.line(cx - 0.14 * s, cy + 0.14 * s, cx - 0.26 * s, cy + 0.26 * s, 0.07 * s, c);
        self.line(cx - 0.06 * s, cy + 0.3 * s, cx + 0.3 * s, cy + 0.3 * s, 0.07 * s, c);
    }

    /// A plain "x" (close).
    pub fn icon_x(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let d = 0.27 * s;
        self.line(cx - d, cy - d, cx + d, cy + d, 0.1 * s, c);
        self.line(cx - d, cy + d, cx + d, cy - d, 0.1 * s, c);
    }

    /// The phone's noise icon: five bars of different heights. `fill` goes from 0 (thin lines) to 1
    /// (full bars), so it can grow as it is turned on.
    pub fn icon_noise(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let w = (1.4 + 1.3 * fill) * k;
        for (x, y0, y1) in [(8.0f32, 6.0f32, 18.0f32), (12.0, 2.0, 22.0), (4.0, 10.0, 14.0), (16.0, 6.0, 18.0), (20.0, 10.0, 14.0)] {
            self.line(cx + (x - 12.0) * k, cy + (y0 - 12.0) * k + w / 2.0, cx + (x - 12.0) * k, cy + (y1 - 12.0) * k - w / 2.0, w, c);
        }
    }

    /// The phone's echo icon: a dot with waves on both sides; the dot fills in when on.
    pub fn icon_echo(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        self.stroke_rrect(Rect::new(cx - 2.5 * k, cy - 2.5 * k, 5.0 * k, 5.0 * k), 2.5 * k, 1.5 * k, with_alpha(c, ((1.0 - fill) * c[3] as f32) as u8));
        self.fill_circle(cx, cy, 2.5 * k * (0.4 + 0.6 * fill), with_alpha(c, (fill * c[3] as f32) as u8));
        let q = std::f32::consts::FRAC_PI_4;
        for (r, a0, a1) in [(5.0f32, -q, q), (5.0, 3.0 * q, 5.0 * q), (9.0, -q, q), (9.0, 3.0 * q, 5.0 * q)] {
            let mut pb = PathBuilder::new();
            Self::arc(&mut pb, cx, cy, r * k, a0, a1);
            if let Some(p) = pb.finish() {
                self.stroke(&p, (1.4 + 0.9 * fill) * k, c);
            }
        }
    }

    /// The phone's volume icon (a speaker with waves), used for gain: outline when off, solid when on.
    pub fn icon_volume(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let (x, y) = (|v: f32| cx + (v - 12.0) * k, |v: f32| cy + (v - 12.0) * k);
        let mut pb = PathBuilder::new();
        pb.move_to(x(3.0), y(9.0));
        pb.line_to(x(7.0), y(9.0));
        pb.line_to(x(12.0), y(4.0));
        pb.line_to(x(12.0), y(20.0));
        pb.line_to(x(7.0), y(15.0));
        pb.line_to(x(3.0), y(15.0));
        pb.close();
        if let Some(p) = pb.finish() {
            self.fill(&p, with_alpha(c, (fill * c[3] as f32) as u8));
            self.stroke(&p, 1.5 * k, with_alpha(c, ((1.0 - fill * 0.0) * c[3] as f32) as u8));
        }
        let q = 0.85f32;
        for r in [5.5f32, 9.5] {
            let mut pb = PathBuilder::new();
            Self::arc(&mut pb, x(10.5), y(12.0), r * k, -q, q);
            if let Some(p) = pb.finish() {
                self.stroke(&p, (1.4 + 0.9 * fill) * k, c);
            }
        }
    }

    /// Headphones: a band and two ear cups; the cups fill in when on.
    pub fn icon_headphones(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let mut pb = PathBuilder::new();
        Self::arc(&mut pb, cx, cy + 1.0 * k, 9.0 * k, std::f32::consts::PI, std::f32::consts::TAU);
        if let Some(p) = pb.finish() {
            self.stroke(&p, (1.5 + 0.8 * fill) * k, c);
        }
        for x in [3.0f32, 17.0] {
            let r = Rect::new(cx + (x - 12.0) * k, cy + 1.0 * k, 4.0 * k, 8.0 * k);
            self.fill_rrect(r, 2.0 * k, with_alpha(c, (fill * c[3] as f32) as u8));
            self.stroke_rrect(r, 2.0 * k, 1.5 * k, c);
        }
    }

    /// Two rings that overlap: two microphones, left and right.
    pub fn icon_stereo(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let r = 0.27 * s;
        for dx in [-0.17f32, 0.17] {
            let rect = Rect::new(cx + dx * s - r, cy - r, 2.0 * r, 2.0 * r);
            self.fill_rrect(rect, r, with_alpha(c, (fill * 0.35 * c[3] as f32) as u8));
            self.stroke_rrect(rect, r, (1.4 + 1.0 * fill) * s / 24.0, c);
        }
    }

    /// The cookie (or, with `morph` toward 1, the sun) of the logo, as a shape of any size.
    pub fn fill_cookie(&mut self, cx: f32, cy: f32, half: f32, morph: f32, angle: f32, c: Color) {
        if let Some(p) = crate::logo::shape_path(cx, cy, half, morph, angle, None) {
            self.fill(&p, c);
        }
    }

    /// A small soft flower with `n` lobes.
    pub fn fill_flower(&mut self, cx: f32, cy: f32, radius: f32, n: u32, depth: f32, angle: f32, c: Color) {
        if let Some(p) = crate::logo::lobed_path(cx, cy, radius, n, depth, angle) {
            self.fill(&p, c);
        }
    }

    /// A rounded square that turns into the cookie (`morph` 0) or the sun (1) as `t` goes from 0 to 1.
    pub fn fill_squircookie(&mut self, r: Rect, radius: f32, t: f32, morph: f32, angle: f32, c: Color) {
        if let Some(p) = crate::logo::shape_path(r.cx(), r.cy(), r.w.max(r.h) / 2.0, morph, angle, Some((r.w / 2.0, r.h / 2.0, radius, t))) {
            self.fill(&p, c);
        }
    }

    /// A curve that lets the high sounds through and drops the low ones (the rumble filter).
    pub fn icon_highpass(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let (x, y) = (|v: f32| cx + (v - 12.0) * k, |v: f32| cy + (v - 12.0) * k);
        let mut pb = PathBuilder::new();
        pb.move_to(x(2.5), y(20.0));
        pb.cubic_to(x(8.0), y(20.0), x(9.0), y(7.5), x(13.0), y(7.5));
        pb.line_to(x(21.5), y(7.5));
        if let Some(p) = pb.finish() {
            self.stroke(&p, (1.5 + 1.2 * fill) * k, c);
        }
        let w = (1.2 + 1.0 * fill) * k;
        self.line(x(4.0), y(4.0), x(4.0), y(12.0), w, with_alpha(c, (c[3] as f32 * (0.35 + 0.65 * fill)) as u8));
    }

    /// Bars with a line across: what is under the line is held back (the gate).
    pub fn icon_gate(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let w = (1.6 + 1.4 * fill) * k;
        for (x, y0, y1) in [(5.0f32, 11.0f32, 15.0f32), (12.0, 3.0, 21.0), (19.0, 9.0, 15.0)] {
            self.line(cx + (x - 12.0) * k, cy + (y0 - 12.0) * k + w / 2.0, cx + (x - 12.0) * k, cy + (y1 - 12.0) * k - w / 2.0, w, c);
        }
        self.line(cx - 10.0 * k, cy + 5.0 * k, cx + 10.0 * k, cy + 5.0 * k, (1.1 + 0.8 * fill) * k, with_alpha(c, (c[3] as f32 * 0.7) as u8));
    }

    /// Two arrows toward the middle (the compressor).
    pub fn icon_compress(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let (x, y) = (|v: f32| cx + (v - 12.0) * k, |v: f32| cy + (v - 12.0) * k);
        let w = (1.5 + 1.2 * fill) * k;
        for sign in [-1.0f32, 1.0] {
            let tip = 12.0 + sign * 2.5;
            let from = 12.0 + sign * 10.0;
            self.line(x(12.0), y(from), x(12.0), y(tip), w, c);
            let mut pb = PathBuilder::new();
            pb.move_to(x(8.5), y(tip + sign * -3.5));
            pb.line_to(x(12.0), y(tip));
            pb.line_to(x(15.5), y(tip + sign * -3.5));
            if let Some(p) = pb.finish() {
                self.stroke(&p, w, c);
            }
        }
        self.line(x(4.0), y(12.0), x(20.0), y(12.0), w, with_alpha(c, (c[3] as f32 * (0.4 + 0.6 * fill)) as u8));
    }

    /// Three sliders with knobs (the equalizer).
    pub fn icon_eq(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        for (x, knob) in [(5.0f32, 15.0f32), (12.0, 8.0), (19.0, 13.0)] {
            self.line(cx + (x - 12.0) * k, cy - 9.0 * k, cx + (x - 12.0) * k, cy + 9.0 * k, 1.4 * k, with_alpha(c, (c[3] as f32 * 0.6) as u8));
            self.fill_circle(cx + (x - 12.0) * k, cy + (knob - 12.0) * k, (2.2 + 0.9 * fill) * k, c);
        }
    }

    /// A microphone: a capsule, a cup under it and a stand.
    pub fn icon_mic_tile(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let (x, y) = (|v: f32| cx + (v - 12.0) * k, |v: f32| cy + (v - 12.0) * k);
        let w = (1.5 + 0.7 * fill) * k;
        let body = Rect::new(x(8.5), y(2.5), 7.0 * k, 12.5 * k);
        self.fill_rrect(body, 3.5 * k, with_alpha(c, (fill * c[3] as f32) as u8));
        self.stroke_rrect(body, 3.5 * k, w, c);
        let mut pb = PathBuilder::new();
        Self::arc(&mut pb, x(12.0), y(11.0), 7.0 * k, 0.0, std::f32::consts::PI);
        if let Some(p) = pb.finish() {
            self.stroke(&p, w, c);
        }
        self.line(x(12.0), y(18.0), x(12.0), y(21.5), w, c);
        self.line(x(8.5), y(21.5), x(15.5), y(21.5), w, c);
    }

    /// A big four-pointed star and a small one: something that adjusts by itself.
    pub fn icon_magic(&mut self, cx: f32, cy: f32, s: f32, c: Color, fill: f32) {
        let k = s / 24.0;
        let star = |sx: f32, sy: f32, r: f32| -> Vec<(f32, f32)> {
            let mut pts = Vec::with_capacity(9);
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4 - std::f32::consts::FRAC_PI_2;
                let rr = if i % 2 == 0 { r } else { r * 0.32 };
                pts.push((cx + (sx - 12.0 + rr * a.cos()) * k, cy + (sy - 12.0 + rr * a.sin()) * k));
            }
            pts.push(pts[0]);
            pts
        };
        for (sx, sy, r) in [(10.0f32, 14.0f32, 9.5f32), (19.0, 5.0, 3.6)] {
            let pts = star(sx, sy, r);
            self.fill_poly(&pts, with_alpha(c, (fill * c[3] as f32) as u8));
            self.stroke_poly(&pts, 1.4 * k, c);
        }
    }

    /// An arrow to the left (back).
    pub fn icon_back(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let k = s / 24.0;
        let w = 2.0 * k;
        self.line(cx - 8.0 * k, cy, cx + 8.0 * k, cy, w, c);
        self.stroke_poly(&[(cx - 1.5 * k, cy - 6.5 * k), (cx - 8.0 * k, cy), (cx - 1.5 * k, cy + 6.5 * k)], w, c);
    }

    /// An arrow going down onto a line (get something, e.g. the new version).
    pub fn icon_download(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let k = s / 24.0;
        let w = 2.2 * k;
        self.line(cx, cy - 7.5 * k, cx, cy + 3.5 * k, w, c);
        self.stroke_poly(&[(cx - 5.5 * k, cy - 1.8 * k), (cx, cy + 4.0 * k), (cx + 5.5 * k, cy - 1.8 * k)], w, c);
        self.line(cx - 7.0 * k, cy + 8.5 * k, cx + 7.0 * k, cy + 8.5 * k, w, c);
    }

    /// An arrow going round (start over).
    pub fn icon_restore(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let k = s / 24.0;
        let mut pb = PathBuilder::new();
        Self::arc(&mut pb, cx, cy, 7.5 * k, -2.4, 3.1);
        if let Some(p) = pb.finish() {
            self.stroke(&p, 2.0 * k, c);
        }
        // The head, at the start of the arc (up and left).
        let (hx, hy) = (cx + 7.5 * k * (-2.4f32).cos(), cy + 7.5 * k * (-2.4f32).sin());
        self.stroke_poly(&[(hx + 5.0 * k, hy - 1.0 * k), (hx, hy), (hx - 0.5 * k, hy + 5.5 * k)], 2.0 * k, c);
    }

    /// A point to the right (an arrow that opens something).
    pub fn icon_chevron(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let k = s / 24.0;
        self.stroke_poly(&[(cx - 3.0 * k, cy - 6.0 * k), (cx + 3.5 * k, cy), (cx - 3.0 * k, cy + 6.0 * k)], 2.0 * k, c);
    }

    /// A line through the points.
    pub fn stroke_poly(&mut self, pts: &[(f32, f32)], width: f32, c: Color) {
        let mut pb = PathBuilder::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(*x, *y);
            } else {
                pb.line_to(*x, *y);
            }
        }
        if let Some(p) = pb.finish() {
            self.stroke(&p, width, c);
        }
    }

    /// The area inside the points (closed).
    pub fn fill_poly(&mut self, pts: &[(f32, f32)], c: Color) {
        let mut pb = PathBuilder::new();
        for (i, (x, y)) in pts.iter().enumerate() {
            if i == 0 {
                pb.move_to(*x, *y);
            } else {
                pb.line_to(*x, *y);
            }
        }
        pb.close();
        if let Some(p) = pb.finish() {
            self.fill(&p, c);
        }
    }

    /// A round "i".
    pub fn icon_info(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let r = 0.42 * s;
        self.stroke_rrect(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), r, 0.09 * s, c);
        self.fill_circle(cx, cy - 0.16 * s, 0.055 * s, c);
        self.line(cx, cy - 0.04 * s, cx, cy + 0.2 * s, 0.09 * s, c);
    }

    /// A disc of all the hues (a color wheel), in soft pastel tones that all look equally light.
    pub fn fill_wheel(&mut self, cx: f32, cy: f32, r: f32) {
        let n = 36;
        for k in 0..n {
            let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU + 0.02);
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy);
            pb.line_to(cx + r * a0.cos(), cy + r * a0.sin());
            Self::arc_to(&mut pb, cx, cy, r, a0, a1);
            pb.close();
            if let Some(p) = pb.finish() {
                // Pastel: light and not too colorful (the same lightness for every hue).
                self.fill(&p, crate::theme::oklch(0.85, 0.075, (k as f32 + 0.5) / n as f32 * 360.0 + 20.0));
            }
        }
        // A soft light center, so it looks like a gentle flower and not a loud wheel.
        self.fill_circle(cx, cy, r * 0.3, [255, 255, 255, 150]);
    }

    /// A small ring with a gap that goes around: "working on it". `turn` is in turns.
    pub fn icon_spinner(&mut self, cx: f32, cy: f32, r: f32, turn: f32, width: f32, c: Color) {
        let a0 = turn * std::f32::consts::TAU;
        let mut pb = PathBuilder::new();
        Self::arc(&mut pb, cx, cy, r, a0, a0 + 4.2);
        if let Some(p) = pb.finish() {
            self.stroke(&p, width, c);
        }
    }

    pub fn icon_phone_small(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        self.fill_rrect(Rect::new(cx - 0.2 * s, cy - 0.38 * s, 0.4 * s, 0.76 * s), 0.08 * s, c);
    }

    /// A small desktop computer: screen on a stand.
    /// An icon of the preferences' list: drawn as an outline when `fill` is 0 and filled when it is
    /// 1 (the two fade into each other in between). `bg` is the color behind it, for the parts
    /// of a filled icon that are cut out of it.
    pub fn icon_filling(&mut self, g: PrefIcon, cx: f32, cy: f32, s: f32, c: Color, bg: Color, fill: f32) {
        let fill = fill.clamp(0.0, 1.0);
        if fill < 1.0 {
            self.glyph_outline(g, cx, cy, s, with_alpha(c, (c[3] as f32 * (1.0 - fill)) as u8));
        }
        if fill > 0.0 {
            self.glyph_filled(g, cx, cy, s, with_alpha(c, (c[3] as f32 * fill) as u8), with_alpha(bg, (255.0 * fill) as u8));
        }
    }

    fn glyph_outline(&mut self, g: PrefIcon, cx: f32, cy: f32, s: f32, c: Color) {
        match g {
            PrefIcon::Computer => {
                self.stroke_rrect(Rect::new(cx - 0.4 * s, cy - 0.34 * s, 0.8 * s, 0.52 * s), 0.07 * s, 0.08 * s, c);
                self.line(cx, cy + 0.2 * s, cx, cy + 0.34 * s, 0.08 * s, c);
                self.line(cx - 0.2 * s, cy + 0.36 * s, cx + 0.2 * s, cy + 0.36 * s, 0.08 * s, c);
            }
            PrefIcon::Palette => self.icon_palette(cx, cy, s, c),
            PrefIcon::Keyboard => self.icon_keyboard(cx, cy, s, c),
            PrefIcon::Speaker => {
                if let Some(p) = Self::speaker_body(cx, cy, s) {
                    self.stroke(&p, 0.07 * s, c);
                }
                self.speaker_waves(cx, cy, s, c);
            }
            PrefIcon::Phone => self.icon_phone(cx, cy, s, c),
            PrefIcon::Info => self.icon_info(cx, cy, s, c),
        }
    }

    fn glyph_filled(&mut self, g: PrefIcon, cx: f32, cy: f32, s: f32, c: Color, cut: Color) {
        match g {
            PrefIcon::Computer => self.icon_computer(cx, cy, s, c),
            PrefIcon::Palette => {
                self.fill_circle(cx, cy, 0.42 * s, c);
                for (dx, dy) in [(-0.2, -0.12), (0.0, -0.24), (0.2, -0.12), (-0.18, 0.12)] {
                    self.fill_circle(cx + dx * s, cy + dy * s, 0.06 * s, cut);
                }
            }
            PrefIcon::Keyboard => {
                self.fill_rrect(Rect::new(cx - 0.45 * s, cy - 0.28 * s, 0.9 * s, 0.56 * s), 0.1 * s, c);
                for k in 0..3 {
                    self.fill_circle(cx + (k as f32 - 1.0) * 0.22 * s, cy - 0.08 * s, 0.05 * s, cut);
                }
                self.line(cx - 0.2 * s, cy + 0.12 * s, cx + 0.2 * s, cy + 0.12 * s, 0.09 * s, cut);
            }
            PrefIcon::Speaker => self.icon_speaker(cx, cy, s, c),
            PrefIcon::Phone => {
                self.fill_rrect(Rect::new(cx - 0.22 * s, cy - 0.42 * s, 0.44 * s, 0.84 * s), 0.1 * s, c);
                self.line(cx - 0.07 * s, cy - 0.32 * s, cx + 0.07 * s, cy - 0.32 * s, 0.05 * s, cut);
                self.fill_circle(cx, cy + 0.31 * s, 0.035 * s, cut);
                for side in [-1.0f32, 1.0] {
                    let mut pb = PathBuilder::new();
                    let (a0, a1) = if side < 0.0 { (2.3, 3.98) } else { (-0.84, 0.84) };
                    Self::arc(&mut pb, cx, cy, 0.40 * s, a0, a1);
                    if let Some(p) = pb.finish() {
                        self.stroke(&p, 0.05 * s, with_alpha(c, c[3] / 2 + c[3] / 8));
                    }
                }
            }
            PrefIcon::Info => {
                self.fill_circle(cx, cy, 0.42 * s, c);
                self.fill_circle(cx, cy - 0.16 * s, 0.055 * s, cut);
                self.line(cx, cy - 0.04 * s, cx, cy + 0.2 * s, 0.09 * s, cut);
            }
        }
    }

    fn speaker_body(cx: f32, cy: f32, s: f32) -> Option<tiny_skia::Path> {
        let mut pb = PathBuilder::new();
        pb.move_to(cx - 0.36 * s, cy - 0.12 * s);
        pb.line_to(cx - 0.18 * s, cy - 0.12 * s);
        pb.line_to(cx + 0.04 * s, cy - 0.32 * s);
        pb.line_to(cx + 0.04 * s, cy + 0.32 * s);
        pb.line_to(cx - 0.18 * s, cy + 0.12 * s);
        pb.line_to(cx - 0.36 * s, cy + 0.12 * s);
        pb.close();
        pb.finish()
    }

    fn speaker_waves(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        for (r, a) in [(0.2f32, 255u8), (0.34, 150)] {
            let mut pb = PathBuilder::new();
            Self::arc(&mut pb, cx + 0.04 * s, cy, r * s, -0.9, 0.9);
            if let Some(p) = pb.finish() {
                self.stroke(&p, 0.07 * s, with_alpha(c, (c[3] as u32 * a as u32 / 255) as u8));
            }
        }
    }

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
        let c = with_alpha(c, self.alpha);
        let (x, cy) = (x + self.offset.0, cy + self.offset.1);
        let width = self.text_width(s, size, w);
        let left = match align {
            Align::Left => x,
            Align::Center => x - width / 2.0,
            Align::Right => x - width,
        };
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


/// Rounds the corners of a premultiplied picture by fading the pixels outside the curve. Those
/// pixels keep a trace of opacity so that Windows still hands the mouse to the window there
/// (the corners are where it is resized from).
pub fn round_corners(pixels: &mut [u8], w: usize, h: usize, radius: usize) {
    if radius == 0 || w < 2 * radius || h < 2 * radius {
        return;
    }
    let r = radius as f32;
    for cy in 0..radius {
        for cx in 0..radius {
            let dx = r - (cx as f32 + 0.5);
            let dy = r - (cy as f32 + 0.5);
            let cover = (r - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            if cover >= 1.0 {
                continue;
            }
            for (x, y) in [(cx, cy), (w - 1 - cx, cy), (cx, h - 1 - cy), (w - 1 - cx, h - 1 - cy)] {
                let i = (y * w + x) * 4;
                for k in 0..4 {
                    pixels[i + k] = (pixels[i + k] as f32 * cover).round() as u8;
                }
                if pixels[i + 3] == 0 {
                    pixels[i + 3] = 1;
                }
                for k in 0..3 {
                    pixels[i + k] = pixels[i + k].min(pixels[i + 3]);
                }
            }
        }
    }
}

/// A color from hue (degrees), saturation and value (both 0 to 1).
pub fn hsv(h: f32, s: f32, v: f32) -> Color {
    let h = h.rem_euclid(360.0) / 60.0;
    let (i, f) = (h.floor(), h - h.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as u32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8, 255]
}

/// Hue (degrees) and saturation (0 to 1) of a color.
pub fn hue_sat(c: Color) -> (f32, f32) {
    let (r, g, b) = (c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        60.0 * (((g - b) / d).rem_euclid(6.0))
    } else if mx == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (h, if mx == 0.0 { 0.0 } else { d / mx })
}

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
    glyphs: HashMap<(u8, u16, u16), Glyph>,
    clip: Option<Rect>,
    dry: bool,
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

    fn rrect_path(r: Rect, radius: f32) -> Option<Path> {
        let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
        let k = 0.552_284_75 * rad;
        let (x, y, w, h) = (r.x, r.y, r.w, r.h);
        let mut pb = PathBuilder::new();
        pb.move_to(x + rad, y);
        pb.line_to(x + w - rad, y);
        pb.cubic_to(x + w - rad + k, y, x + w, y + rad - k, x + w, y + rad);
        pb.line_to(x + w, y + h - rad);
        pb.cubic_to(x + w, y + h - rad + k, x + w - rad + k, y + h, x + w - rad, y + h);
        pb.line_to(x + rad, y + h);
        pb.cubic_to(x + rad - k, y + h, x, y + h - rad + k, x, y + h - rad);
        pb.line_to(x, y + rad);
        pb.cubic_to(x, y + rad - k, x + rad - k, y, x + rad, y);
        pb.close();
        pb.finish()
    }

    pub fn fill_rrect(&mut self, r: Rect, radius: f32, c: Color) {
        if let Some(p) = Self::rrect_path(r, radius) {
            self.fill(&p, c);
        }
    }

    pub fn stroke_rrect(&mut self, r: Rect, radius: f32, width: f32, c: Color) {
        if let Some(p) = Self::rrect_path(r.inset(width / 2.0), radius - width / 2.0) {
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

    pub fn icon_chevron_down(&mut self, cx: f32, cy: f32, s: f32, c: Color) {
        let mut pb = PathBuilder::new();
        pb.move_to(cx - 0.3 * s, cy - 0.12 * s);
        pb.line_to(cx, cy + 0.18 * s);
        pb.line_to(cx + 0.3 * s, cy - 0.12 * s);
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

    // ----- text --------------------------------------------------------------------------

    fn font(&self, w: Weight) -> &FontRef<'static> {
        &self.fonts[(w == Weight::Semi) as usize]
    }

    /// Width of `s` in logical pixels.
    pub fn text_width(&self, s: &str, size: f32, w: Weight) -> f32 {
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
        let scale = self.scale;
        let px = size * scale;
        let baseline = ((cy + size * CAP_HEIGHT / 2.0) * scale).round();
        let which = (w == Weight::Semi) as u8;
        let light = (c[0] as u32 + c[1] as u32 + c[2] as u32) > 384;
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
            let origin = pen.round() as i32;
            pen += scaled.h_advance(id);
            if ch == ' ' {
                continue;
            }
            let key = (which, id.0, (px * 4.0) as u16 | ((light as u16) << 15));
            if !self.glyphs.contains_key(&key) {
                let glyph = Self::rasterize(&font, id, px, light);
                self.glyphs.insert(key, glyph);
            }
            let g = &self.glyphs[&key];
            let data = self.pm.data_mut();
            for gy in 0..g.h {
                let y = baseline as i32 + g.top + gy as i32;
                if y < 0 || y >= ph {
                    continue;
                }
                if let Some((_, cy0, _, cy1)) = clip {
                    if y < cy0 || y >= cy1 {
                        continue;
                    }
                }
                for gx in 0..g.w {
                    let cov = g.coverage[gy * g.w + gx] as u32;
                    if cov == 0 {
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
                    let a = cov * c[3] as u32 / 255;
                    let i = ((y * pw + x) * 4) as usize;
                    for k in 0..3 {
                        let d = data[i + k] as u32;
                        data[i + k] = ((d * (255 - a) + c[k] as u32 * a + 127) / 255) as u8;
                    }
                }
            }
        }
    }

    fn rasterize(font: &FontRef<'static>, id: GlyphId, px: f32, light: bool) -> Glyph {
        let glyph = id.with_scale_and_position(PxScale::from(px), ab_glyph::point(0.0, 0.0));
        let Some(outline) = font.outline_glyph(glyph) else {
            return Glyph { w: 0, h: 0, left: 0, top: 0, coverage: Vec::new() };
        };
        let b = outline.px_bounds();
        let (left, top) = (b.min.x.floor() as i32, b.min.y.floor() as i32);
        let (w, h) = ((b.max.x.ceil() as i32 - left).max(0) as usize, (b.max.y.ceil() as i32 - top).max(0) as usize);
        let mut coverage = vec![0u8; w * h];
        let (ox, oy) = ((b.min.x - left as f32), (b.min.y - top as f32));
        outline.draw(|x, y, cov| {
            let (gx, gy) = (x as f32 + ox, y as f32 + oy);
            let (gx, gy) = (gx as usize, gy as usize);
            if gx < w && gy < h {
                // Light text on a dark ground looks thinner than dark on light; thicken it a bit.
                let cov = if light { cov.powf(0.8) } else { cov };
                coverage[gy * w + gx] = (cov.clamp(0.0, 1.0) * 255.0) as u8;
            }
        });
        Glyph { w, h, left, top, coverage }
    }
}

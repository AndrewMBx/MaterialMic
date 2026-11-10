//! The Material Mic logo, drawn in code: a phone that is also a microphone, in front of a shape.
//! The shape is a nine-sided cookie that turns while the microphone is live and a sun that rests
//! when it is not; when muted, a bar crosses the phone. Sizes are those of the design (512 x 512).

use crate::gfx::{Canvas, Color, Rect};
use crate::theme::Palette;
use std::sync::OnceLock;
use tiny_skia::{BlendMode, FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

// ----- the design's shapes (SVG paths from the design file) ------------------------------------

/// The nine-sided cookie, in the design's coordinates (its frame starts at x = 26).
const COOKIE_D: &str = "M101.704 165.844C104.301 163.724 105.6 162.664 106.785 161.769C134.715 140.685 173.285 140.685 201.214 161.769C202.4 162.664 203.698 163.724 206.295 165.844C207.455 166.79 208.034 167.264 208.608 167.714C221.752 178.041 237.867 183.893 254.588 184.412C255.318 184.434 256.067 184.444 257.565 184.462C260.92 184.504 262.597 184.525 264.082 184.599C299.061 186.36 328.607 211.096 336.419 245.159C336.75 246.605 337.062 248.25 337.686 251.539C337.964 253.008 338.104 253.742 338.253 254.455C341.668 270.795 350.243 285.613 362.718 296.735C363.263 297.22 363.83 297.707 364.966 298.682C367.509 300.866 368.781 301.958 369.87 302.967C395.531 326.749 402.228 364.646 386.267 395.751C385.59 397.071 384.769 398.531 383.128 401.451C382.395 402.754 382.029 403.406 381.684 404.047C373.773 418.755 370.795 435.606 373.187 452.126C373.291 452.847 373.412 453.584 373.654 455.059C374.195 458.363 374.466 460.015 374.65 461.487C378.986 496.162 359.701 529.488 327.435 543.079C326.066 543.656 324.497 544.248 321.358 545.432C319.957 545.961 319.256 546.225 318.579 546.495C303.043 552.689 289.906 563.687 281.095 577.877C280.711 578.496 280.328 579.138 279.563 580.423C277.849 583.301 276.992 584.741 276.185 585.986C257.167 615.329 220.924 628.491 187.451 618.209C186.03 617.773 184.447 617.22 181.28 616.114C179.866 615.62 179.159 615.374 178.466 615.146C162.574 609.927 145.425 609.927 129.534 615.146C128.841 615.374 128.134 615.62 126.72 616.114C123.553 617.22 121.969 617.773 120.549 618.209C87.0759 628.491 50.8322 615.329 31.8144 585.986C31.0072 584.741 30.1504 583.301 28.4366 580.423C27.6716 579.138 27.2891 578.496 26.9048 577.877C18.0936 563.687 4.95649 552.689 -10.5791 546.495C-11.2568 546.225 -11.9573 545.961 -13.3584 545.432C-16.497 544.248 -18.0663 543.656 -19.4358 543.079C-51.7012 529.488 -70.9861 496.162 -66.6503 461.487C-66.4663 460.015 -66.1955 458.363 -65.6539 455.059C-65.4122 453.584 -65.2913 452.847 -65.187 452.126C-62.7952 435.606 -65.7731 418.755 -73.6839 404.047C-74.0289 403.406 -74.3953 402.754 -75.1281 401.451C-76.7696 398.531 -77.5903 397.071 -78.2678 395.751C-94.2285 364.646 -87.5309 326.749 -61.8704 302.967C-60.7812 301.958 -59.5095 300.866 -56.966 298.682C-55.8306 297.707 -55.2629 297.22 -54.7188 296.735C-42.2432 285.613 -33.6686 270.795 -30.2529 254.455C-30.1039 253.742 -29.9647 253.008 -29.6863 251.539C-29.0626 248.25 -28.7507 246.605 -28.4191 245.159C-20.607 211.096 8.93911 186.36 43.9176 184.599C45.4022 184.525 47.0799 184.504 50.4352 184.462C51.9329 184.444 52.6818 184.434 53.4112 184.412C70.133 183.893 86.2481 178.041 99.392 167.714C99.9653 167.264 100.545 166.79 101.704 165.844Z";
/// The sun, in the design's coordinates (its frame starts at x = 26, y = 606).
const SUNNY_D: &str = "M282.542 809.812C297.339 810.818 304.738 811.321 310.718 813.936C319.372 817.72 326.28 824.628 330.064 833.282C332.679 839.262 333.182 846.661 334.188 861.458L336.482 895.227C336.889 901.211 337.093 904.204 337.743 907.062C338.683 911.193 340.316 915.134 342.572 918.72C344.133 921.201 346.105 923.461 350.049 927.98L372.305 953.481C382.057 964.655 386.933 970.243 389.313 976.321C392.755 985.115 392.755 994.885 389.313 1003.68C386.933 1009.76 382.057 1015.34 372.305 1026.52L350.049 1052.02C346.105 1056.54 344.133 1058.8 342.572 1061.28C340.316 1064.87 338.683 1068.81 337.743 1072.94C337.093 1075.8 336.889 1078.79 336.482 1084.77L334.188 1118.54C333.182 1133.34 332.679 1140.74 330.064 1146.72C326.28 1155.37 319.372 1162.28 310.718 1166.06C304.738 1168.68 297.339 1169.18 282.542 1170.19L248.773 1172.48C242.789 1172.89 239.796 1173.09 236.938 1173.74C232.807 1174.68 228.866 1176.32 225.28 1178.57C222.799 1180.13 220.539 1182.11 216.02 1186.05L190.519 1208.3C179.345 1218.06 173.757 1222.93 167.679 1225.31C158.885 1228.76 149.115 1228.76 140.321 1225.31C134.243 1222.93 128.655 1218.06 117.481 1208.3L91.9803 1186.05C87.4608 1182.11 85.2011 1180.13 82.7198 1178.57C79.1344 1176.32 75.1929 1174.68 71.0624 1173.74C68.2039 1173.09 65.2115 1172.89 59.2267 1172.48L25.4582 1170.19C10.6606 1169.18 3.26186 1168.68 -2.71837 1166.06C-11.3716 1162.28 -18.2796 1155.37 -22.064 1146.72C-24.6793 1140.74 -25.1821 1133.34 -26.1877 1118.54L-28.4824 1084.77C-28.8891 1078.79 -29.0925 1075.8 -29.7431 1072.94C-30.6831 1068.81 -32.3157 1064.87 -34.5717 1061.28C-36.133 1058.8 -38.1051 1056.54 -42.0494 1052.02L-64.3047 1026.52C-74.0571 1015.34 -78.9333 1009.76 -81.3126 1003.68C-84.7554 994.885 -84.7554 985.115 -81.3126 976.321C-78.9333 970.243 -74.0571 964.655 -64.3047 953.481L-42.0494 927.98C-38.1051 923.461 -36.133 921.201 -34.5717 918.72C-32.3157 915.134 -30.6831 911.193 -29.7431 907.062C-29.0925 904.204 -28.8891 901.212 -28.4824 895.227L-26.1877 861.458C-25.1821 846.661 -24.6793 839.262 -22.0639 833.282C-18.2796 824.628 -11.3715 817.72 -2.71836 813.936C3.26188 811.321 10.6607 810.818 25.4582 809.812L59.2267 807.518C65.2115 807.111 68.2039 806.908 71.0624 806.257C75.1929 805.317 79.1344 803.684 82.7198 801.428C85.2011 799.867 87.4608 797.895 91.9803 793.951L117.481 771.695C128.655 761.943 134.243 757.067 140.321 754.687C149.115 751.245 158.885 751.245 167.679 754.687C173.757 757.067 179.345 761.943 190.519 771.695L216.02 793.951C220.539 797.895 222.799 799.867 225.28 801.428C228.866 803.684 232.807 805.317 236.938 806.257C239.796 806.908 242.789 807.111 248.773 807.518L282.542 809.812Z";
/// The stem of the microphone (frame starts at x = 26).
const STEM_D: &str = "M137.345 370.957C145.546 362.756 158.842 362.756 167.043 370.957V370.957C175.244 379.158 175.244 392.454 167.043 400.655L132.984 434.714C124.783 442.915 111.487 442.915 103.286 434.714V434.714C95.0848 426.513 95.0848 413.217 103.286 405.016L137.345 370.957Z";
/// The cradle of the microphone (frame starts at x = 26).
const CRADLE_D: &str = "M306.698 412.709L300.772 418.635C273.672 445.735 229.735 445.735 202.635 418.635L120.28 336.28C93.1803 309.18 93.1803 265.243 120.28 238.143L126.206 232.217";

/// The same stem and cradle as in the design's microphone icon (its own copy of the drawing).
const STEM_D_UP: &str = "M263.275 1644.18C263.275 1632.58 272.677 1623.18 284.275 1623.18V1623.18C295.873 1623.18 305.275 1632.58 305.275 1644.18V1692.34C305.275 1703.94 295.873 1713.34 284.275 1713.34V1713.34C272.677 1713.34 263.275 1703.94 263.275 1692.34V1644.18Z";
const CRADLE_D_UP: &str = "M412.549 1553.95L412.549 1562.33C412.549 1600.65 381.481 1631.72 343.156 1631.72H226.688C188.364 1631.72 157.295 1600.65 157.295 1562.33L157.295 1553.95";

/// Where the cookie and the sun sit in the 512 x 512 square.
const CENTER: (f32, f32) = (128.0, 384.0);
/// How far the tile's corners are rounded, as a share of its size.
pub const CORNER: f32 = 0.34;

// ----- a small reader for SVG paths -------------------------------------------------------------

#[derive(Clone, Copy)]
enum Seg {
    Move(f32, f32),
    Line(f32, f32),
    Cubic(f32, f32, f32, f32, f32, f32),
    Close,
}

/// Reads the absolute commands M, L, H, V, C and Z, moved by (dx, dy).
fn parse(d: &str, dx: f32, dy: f32) -> Vec<Seg> {
    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    for ch in d.chars() {
        if ch.is_ascii_alphabetic() {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
            tokens.push(ch.to_string());
        } else if ch == ' ' || ch == ',' {
            if !cur.is_empty() {
                tokens.push(std::mem::take(&mut cur));
            }
        } else if ch == '-' && !cur.is_empty() && !cur.ends_with('e') {
            tokens.push(std::mem::take(&mut cur));
            cur.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if !cur.is_empty() {
        tokens.push(cur);
    }
    let mut out = Vec::new();
    let (mut i, mut cmd) = (0, 'M');
    let (mut x, mut y) = (0.0f32, 0.0f32);
    let mut num = |i: &mut usize| -> f32 {
        let v = tokens[*i].parse::<f32>().unwrap_or(0.0);
        *i += 1;
        v
    };
    while i < tokens.len() {
        if tokens[i].chars().next().is_some_and(|c| c.is_ascii_alphabetic()) {
            cmd = tokens[i].chars().next().unwrap_or('M');
            i += 1;
            if cmd == 'Z' {
                out.push(Seg::Close);
                continue;
            }
        }
        match cmd {
            'M' => {
                (x, y) = (num(&mut i), num(&mut i));
                out.push(Seg::Move(x + dx, y + dy));
                cmd = 'L';
            }
            'L' => {
                (x, y) = (num(&mut i), num(&mut i));
                out.push(Seg::Line(x + dx, y + dy));
            }
            'H' => {
                x = num(&mut i);
                out.push(Seg::Line(x + dx, y + dy));
            }
            'V' => {
                y = num(&mut i);
                out.push(Seg::Line(x + dx, y + dy));
            }
            'C' => {
                let (a, b, c, d2, e, f) = (num(&mut i), num(&mut i), num(&mut i), num(&mut i), num(&mut i), num(&mut i));
                out.push(Seg::Cubic(a + dx, b + dy, c + dx, d2 + dy, e + dx, f + dy));
                (x, y) = (e, f);
            }
            _ => break,
        }
    }
    out
}

fn to_path(segs: &[Seg]) -> Option<Path> {
    let mut pb = PathBuilder::new();
    for s in segs {
        match *s {
            Seg::Move(x, y) => pb.move_to(x, y),
            Seg::Line(x, y) => pb.line_to(x, y),
            Seg::Cubic(a, b, c, d, e, f) => pb.cubic_to(a, b, c, d, e, f),
            Seg::Close => pb.close(),
        }
    }
    pb.finish()
}

fn flatten(segs: &[Seg]) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    let mut cur = (0.0f32, 0.0f32);
    for s in segs {
        match *s {
            Seg::Move(x, y) | Seg::Line(x, y) => {
                cur = (x, y);
                pts.push(cur);
            }
            Seg::Cubic(a, b, c, d, e, f) => {
                for k in 1..=24 {
                    let t = k as f32 / 24.0;
                    let u = 1.0 - t;
                    pts.push((
                        u * u * u * cur.0 + 3.0 * u * u * t * a + 3.0 * u * t * t * c + t * t * t * e,
                        u * u * u * cur.1 + 3.0 * u * u * t * b + 3.0 * u * t * t * d + t * t * t * f,
                    ));
                }
                cur = (e, f);
            }
            Seg::Close => {}
        }
    }
    pts
}

// ----- the two shapes as "how far from the middle at each angle" --------------------------------

const SAMPLES: usize = 720;

struct Profiles {
    cookie: Vec<f32>,
    sun: Vec<f32>,
}

fn profile(d: &str, dx: f32, dy: f32) -> Vec<f32> {
    let poly = flatten(&parse(d, dx, dy));
    let (cx, cy) = CENTER;
    (0..SAMPLES)
        .map(|k| {
            let a = k as f32 / SAMPLES as f32 * std::f32::consts::TAU;
            let (dxr, dyr) = (a.cos(), a.sin());
            let mut best = 0.0f32;
            for w in 0..poly.len() {
                let (p, q) = (poly[w], poly[(w + 1) % poly.len()]);
                let (ex, ey) = (q.0 - p.0, q.1 - p.1);
                let det = dxr * ey - dyr * ex;
                if det.abs() < 1e-6 {
                    continue;
                }
                let (px, py) = (p.0 - cx, p.1 - cy);
                let t = (px * ey - py * ex) / det;
                let u = (px * dyr - py * dxr) / det;
                if t > 0.0 && (0.0..=1.0).contains(&u) {
                    best = best.max(t);
                }
            }
            best
        })
        .collect()
}

fn profiles() -> &'static Profiles {
    static P: OnceLock<Profiles> = OnceLock::new();
    P.get_or_init(|| Profiles { cookie: profile(COOKIE_D, -26.0, 0.0), sun: profile(SUNNY_D, -26.0, -606.0) })
}

fn at(profile: &[f32], angle: f32) -> f32 {
    let x = angle.rem_euclid(std::f32::consts::TAU) / std::f32::consts::TAU * SAMPLES as f32;
    let (i, f) = (x.floor() as usize % SAMPLES, x.fract());
    profile[i] * (1.0 - f) + profile[(i + 1) % SAMPLES] * f
}

/// The shape between the cookie (`morph` 0) and the sun (1), turned by `angle` (radians).
fn blob(morph: f32, angle: f32) -> Option<Path> {
    let p = profiles();
    let n = 288;
    let mut pb = PathBuilder::new();
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let r = at(&p.cookie, a - angle) * (1.0 - morph) + at(&p.sun, a - angle) * morph;
        let (x, y) = (CENTER.0 + r * a.cos(), CENTER.1 + r * a.sin());
        if k == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

/// The cookie/sun outline at (cx, cy) reaching about `half` from the center, turned by `angle`. With
/// `blend = (half_w, half_h, radius, t)` it is drawn between a rounded rectangle (t = 0) and the
/// cookie (t = 1), so a button can turn into the cookie.
pub fn shape_path(cx: f32, cy: f32, half: f32, morph: f32, angle: f32, blend: Option<(f32, f32, f32, f32)>) -> Option<Path> {
    let p = profiles();
    let reach = p.cookie.iter().chain(p.sun.iter()).cloned().fold(1.0f32, f32::max);
    let scale = half / reach * 1.04;
    let n = 180;
    let mut pb = PathBuilder::new();
    for k in 0..n {
        let a = k as f32 / n as f32 * std::f32::consts::TAU;
        let mut r = (at(&p.cookie, a - angle) * (1.0 - morph) + at(&p.sun, a - angle) * morph) * scale;
        if let Some((hw, hh, rc, t)) = blend {
            r = rounded_reach(hw, hh, rc, a) * (1.0 - t) + r * t;
        }
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if k == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

/// A soft flower with `n` rounded lobes (a small cookie), reaching `radius` at the tips and
/// `depth` (a fraction of it) less between them, turned by `angle`.
pub fn lobed_path(cx: f32, cy: f32, radius: f32, n: u32, depth: f32, angle: f32) -> Option<Path> {
    let steps = 96;
    let mut pb = PathBuilder::new();
    for k in 0..steps {
        let a = k as f32 / steps as f32 * std::f32::consts::TAU;
        let r = radius * (1.0 - depth * 0.5 * (1.0 - (n as f32 * (a - angle)).cos()));
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if k == 0 {
            pb.move_to(x, y);
        } else {
            pb.line_to(x, y);
        }
    }
    pb.close();
    pb.finish()
}

/// How far a ray from the center of a rounded rectangle goes before it leaves it.
fn rounded_reach(hw: f32, hh: f32, rc: f32, angle: f32) -> f32 {
    let rc = rc.min(hw).min(hh);
    let (dx, dy) = (angle.cos(), angle.sin());
    let inside = |t: f32| {
        let (qx, qy) = ((t * dx).abs() - (hw - rc), (t * dy).abs() - (hh - rc));
        (qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - rc) <= 0.0
    };
    let (mut lo, mut hi) = (0.0f32, hw.hypot(hh) + 1.0);
    for _ in 0..18 {
        let mid = (lo + hi) / 2.0;
        if inside(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

// ----- the phone and microphone ----------------------------------------------------------------

fn rrect(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let k = 0.552_284_75 * r;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

/// A rounded bar turned 45 degrees around its top left corner, as in the design.
fn tilted(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    rrect(x, y, w, h, r)?.transform(Transform::from_rotate_at(45.0, x, y))
}

fn paint(c: Color, mode: BlendMode) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p.blend_mode = mode;
    p
}

/// The colors of the logo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// The tile behind everything.
    pub bg: Color,
    /// The cookie or the sun.
    pub blob: Color,
    /// The phone and the microphone.
    pub glyph: Color,
    /// The speaker and the camera of the phone (they cut through it).
    pub detail: Color,
    /// The bar that crosses the phone when muted.
    pub slash: Color,
}

/// The part of the muting bar that is drawn, as (from, to) along its length, for a phase that
/// counts every change: 0 is none of it, 1 all of it, 2 none again, and so on. Muting grows it
/// from one end and unmuting takes it away through the other end, so every change goes on in the
/// direction of the one before.
pub fn span(phase: f32) -> (f32, f32) {
    let q = phase.rem_euclid(2.0);
    if q <= 1.0 { (0.0, q) } else { (q - 1.0, 1.0) }
}

/// What the logo looks like right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    /// 0 is the cookie, 1 is the sun.
    pub morph: f32,
    /// How far the shape has turned (radians).
    pub angle: f32,
    /// Which part of the muting bar is drawn (see `span`).
    pub slash: f32,
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    [l(a[0], b[0]), l(a[1], b[1]), l(a[2], b[2]), l(a[3], b[3])]
}

impl Look {
    pub fn mix(self, other: Look, t: f32) -> Look {
        Look {
            bg: mix(self.bg, other.bg, t),
            blob: mix(self.blob, other.blob, t),
            glyph: mix(self.glyph, other.glyph, t),
            detail: mix(self.detail, other.detail, t),
            slash: mix(self.slash, other.slash, t),
        }
    }
}

/// How far the shape has turned: it spins up while the microphone is live, and when that stops it
/// glides to the next resting place, slowing down like a wheel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spin {
    pub angle: f32,
    /// Radians per second.
    vel: f32,
    /// Where it is gliding to once it stops.
    rest: Option<f32>,
}

impl Spin {
    /// Radians per second at full speed: a turn in about ten seconds.
    pub const SPEED: f32 = 0.6;
    /// The sun looks the same every 45 degrees, so it can rest at any of these.
    const STEP: f32 = std::f32::consts::FRAC_PI_4;

    /// Moves by `dt` seconds. Returns (it needs more frames at a slow pace, it needs full frames).
    pub fn step(&mut self, dt: f32, live: bool, reduce_motion: bool) -> (bool, bool) {
        let dt = dt.clamp(0.0, 0.1);
        if reduce_motion {
            *self = Spin::default();
            return (false, false);
        }
        if live {
            self.rest = None;
            self.vel += (Self::SPEED - self.vel) * (1.0 - (-3.0 * dt).exp());
            self.angle = (self.angle + self.vel * dt).rem_euclid(std::f32::consts::TAU);
            return (true, false);
        }
        let target = *self.rest.get_or_insert_with(|| ((self.angle + 0.25) / Self::STEP).ceil() * Self::STEP);
        let (k, c) = (40.0f32, 2.0 * 40.0f32.sqrt());
        if (target - self.angle).abs() < 0.002 && self.vel.abs() < 0.01 {
            self.angle = target.rem_euclid(std::f32::consts::TAU);
            self.vel = 0.0;
            self.rest = Some(self.angle);
            return (false, false);
        }
        let steps = (dt * 240.0).ceil().clamp(1.0, 24.0) as u32;
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.vel += (k * (target - self.angle) - c * self.vel) * h;
            self.angle += self.vel * h;
        }
        (false, true)
    }
}

/// The logo in the colors of the theme (`muted`: 0 normal, 1 muted, in between while it changes).
pub fn look(p: &Palette, muted: f32) -> Look {
    tiles(p.logo, p.dark).mix(tiles(p.logo, !p.dark), muted.clamp(0.0, 1.0))
}

/// The same for icons that are always on screen. Muted is the logo as it looks in the other
/// theme (the default) or, if `red_when_muted`, a red tile.
pub fn look_for_icon(p: &Palette, muted: f32, red_when_muted: bool) -> Look {
    let muted = muted.clamp(0.0, 1.0);
    if red_when_muted {
        tiles(p.logo, p.dark).mix(red(p.dark), muted)
    } else {
        look(p, muted)
    }
}

/// The logo in the colors of a theme: tones 30, 40, 80 and 90 of the accent color.
fn tiles(logo: [Color; 4], dark: bool) -> Look {
    let [t30, t40, t80, t90] = logo;
    if dark {
        Look { bg: t30, blob: t40, glyph: t90, detail: t30, slash: t90 }
    } else {
        Look { bg: t90, blob: t80, glyph: t30, detail: t90, slash: t30 }
    }
}

/// A red tile: light on a dark theme, strong on a light one.
fn red(dark: bool) -> Look {
    let hex = |h: u32| [(h >> 16) as u8, (h >> 8) as u8, h as u8, 255];
    if dark {
        Look { bg: hex(0xF9DEDC), blob: hex(0xF2B8B5), glyph: hex(0x8C1D18), detail: hex(0xF9DEDC), slash: hex(0x8C1D18) }
    } else {
        Look { bg: hex(0xB3261E), blob: hex(0x852221), glyph: hex(0xFFD8E4), detail: hex(0xB3261E), slash: hex(0xFFD8E4) }
    }
}

/// The logo as a square of `px` x `px` pixels (the corners are transparent). `big` is the version
/// for large places, with a smaller speaker and camera; the other is for small places.
pub fn render(px: u32, big: bool, look: &Look, pose: Pose) -> Option<Pixmap> {
    let mut pm = Pixmap::new(px, px)?;
    let s = px as f32 / 512.0;
    let t = Transform::from_scale(s, s);
    let tile = rrect(0.0, 0.0, 512.0, 512.0, CORNER * 512.0)?;
    let mut mask = Mask::new(px, px)?;
    mask.fill_path(&tile, FillRule::Winding, true, t);
    pm.fill_path(&tile, &paint(look.bg, BlendMode::SourceOver), FillRule::Winding, t, None);
    if let Some(b) = blob(pose.morph.clamp(0.0, 1.0), pose.angle) {
        pm.fill_path(&b, &paint(look.blob, BlendMode::SourceOver), FillRule::Winding, t, Some(&mask));
    }

    // The microphone and phone are drawn apart, so the gap around the bar can cut through them.
    let mut glyph = Pixmap::new(px, px)?;
    let solid = |c: Color| paint(c, BlendMode::SourceOver);
    if let Some(stem) = to_path(&parse(STEM_D, -26.0, 0.0)) {
        glyph.fill_path(&stem, &solid(look.glyph), FillRule::Winding, t, None);
    }
    if let Some(cradle) = to_path(&parse(CRADLE_D, -26.0, 0.0)) {
        let stroke = Stroke { width: 32.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        glyph.stroke_path(&cradle, &solid(look.glyph), &stroke, t, None);
    }
    if let Some(phone) = tilted(321.494, 58.1543, 188.468, 323.936, 36.0) {
        glyph.fill_path(&phone, &solid(look.glyph), FillRule::Winding, t, None);
    }
    let (bar, cam) = if big {
        (tilted(152.01, 318.249, 60.0151, 12.4692, 6.23458), tilted(368.351, 120.293, 34.2512, 13.0019, 6.50096))
    } else {
        (tilted(155.72, 301.483, 78.795, 16.371, 8.18551), tilted(356.49, 114.622, 59.1187, 22.4417, 11.2209))
    };
    for p in [bar, cam].into_iter().flatten() {
        glyph.fill_path(&p, &solid(look.detail), FillRule::Winding, t, None);
    }
    let (from, to) = span(pose.slash);
    let slash = to - from;
    let line = || {
        let mut pb = PathBuilder::new();
        pb.move_to(61.44 + (455.68 - 61.44) * from, 245.76);
        pb.line_to(61.44 + (455.68 - 61.44) * to, 245.76);
        pb.finish()
    };
    if slash > 0.01 {
        if let Some(l) = line() {
            let gap = Stroke { width: 48.64, line_cap: LineCap::Round, ..Stroke::default() };
            glyph.stroke_path(&l, &paint([0, 0, 0, 255], BlendMode::Clear), &gap, t, None);
        }
    }
    pm.draw_pixmap(0, 0, glyph.as_ref(), &PixmapPaint::default(), Transform::identity(), Some(&mask));
    if slash > 0.01 {
        if let Some(l) = line() {
            let bar = Stroke { width: 25.6, line_cap: LineCap::Round, ..Stroke::default() };
            pm.stroke_path(&l, &solid(look.slash), &bar, t, Some(&mask));
        }
    }
    Some(pm)
}

// ----- the microphone icon (the phone on its cradle, without the tile) -------------------------

/// Where the icon's drawing starts in the design file.
const MIC_ORIGIN: (f32, f32) = (26.0, 1203.39);

struct MicPaths {
    stem: Path,
    cradle: Path,
}

fn mic_paths() -> Option<&'static MicPaths> {
    static PATHS: OnceLock<Option<MicPaths>> = OnceLock::new();
    PATHS
        .get_or_init(|| {
            let (dx, dy) = (-MIC_ORIGIN.0, -MIC_ORIGIN.1);
            Some(MicPaths { stem: to_path(&parse(STEM_D_UP, dx, dy))?, cradle: to_path(&parse(CRADLE_D_UP, dx, dy))? })
        })
        .as_ref()
}

/// Which part of the microphone icon to draw.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum MicPart {
    Whole,
    /// The phone (with its speaker, camera and the muting bar).
    Phone,
    /// The stand it sits in: the stem and the cradle.
    Handler,
}

/// The whole microphone icon: see `draw_mic_part`.
pub fn draw_mic(cv: &mut Canvas, cx: f32, cy: f32, size: f32, color: Color, slash: f32) {
    draw_mic_part(cv, cx, cy, size, color, slash, MicPart::Whole);
}

/// How far above the icon's center the phone's center is, for an icon `size` tall.
pub fn phone_rise(size: f32) -> f32 {
    57.5 * size * 0.92 / 439.0
}

/// The phone alone, with its center at (px, py): it can travel apart from its stand.
pub fn draw_phone_at(cv: &mut Canvas, px: f32, py: f32, size: f32, color: Color, flat: f32) {
    mic_core(cv, px, py + phone_rise(size), size, color, 0.0, MicPart::Phone, MicPose { flat, ..MicPose::default() });
}

/// The microphone icon (the phone on its stand, without the tile) centered at (cx, cy), `size`
/// logical pixels tall, in `color`. `slash` says which part of the muting bar is drawn (see
/// `span`). The speaker and camera are cut out, so the icon works on any background.
pub fn draw_mic_part(cv: &mut Canvas, cx: f32, cy: f32, size: f32, color: Color, slash: f32, part: MicPart) {
    mic_core(cv, cx, cy, size, color, slash, part, MicPose::default());
}

/// The whole icon, turned by `tilt` radians (clockwise) around its center.
pub fn draw_mic_tilted(cv: &mut Canvas, cx: f32, cy: f32, size: f32, color: Color, slash: f32, tilt: f32) {
    mic_core(cv, cx, cy, size, color, slash, MicPart::Whole, MicPose { tilt, ..MicPose::default() });
}

/// How the whole icon is held: turned, squeezed or with the phone lifted out of its stand.
#[derive(Clone, Copy)]
pub struct MicPose {
    /// Radians, clockwise, around the icon's center.
    pub tilt: f32,
    /// 1 is the normal size; a press squeezes it a little.
    pub scale: f32,
    /// 0 is the phone sitting in the stand; 1 is it lifted and leaning out a bit.
    pub loosen: f32,
    /// 0 is the phone of the icon; 1 is the plain little rectangle of the list of phones (a
    /// bit narrower, without speaker or camera), with every step between.
    pub flat: f32,
}

impl Default for MicPose {
    fn default() -> Self {
        MicPose { tilt: 0.0, scale: 1.0, loosen: 0.0, flat: 0.0 }
    }
}

/// The whole icon in a given pose.
pub fn draw_mic_posed(cv: &mut Canvas, cx: f32, cy: f32, size: f32, color: Color, slash: f32, pose: MicPose) {
    mic_core(cv, cx, cy, size, color, slash, MicPart::Whole, pose);
}

#[allow(clippy::too_many_arguments)]
fn mic_core(cv: &mut Canvas, cx: f32, cy: f32, size: f32, color: Color, slash: f32, part: MicPart, pose: MicPose) {
    let Some(paths) = mic_paths() else { return };
    let side = (size * 1.4 * cv.scale).ceil().max(2.0) as u32;
    let Some(mut layer) = Pixmap::new(side, side) else { return };
    // The drawing is 439 units tall (the phone's top to the bottom of the stem), centered here.
    const MID: (f32, f32) = (258.9, 290.5);
    let k = size * 0.92 * cv.scale * pose.scale / 439.0;
    let tilt = pose.tilt;
    let mut t = Transform::from_translate(side as f32 / 2.0 - k * MID.0, side as f32 / 2.0 - k * MID.1).pre_scale(k, k);
    if tilt.abs() > 0.001 {
        // Turned about the middle of the picture (the layer is a little bigger than the icon, so
        // the corners have room to swing).
        t = Transform::from_rotate_at(tilt.to_degrees(), side as f32 / 2.0, side as f32 / 2.0).pre_concat(t);
    }
    let solid = paint(color, BlendMode::SourceOver);
    let cut = paint([0, 0, 0, 255], BlendMode::Clear);
    if part != MicPart::Phone {
        layer.fill_path(&paths.stem, &solid, FillRule::Winding, t, None);
        let stroke = Stroke { width: 32.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
        layer.stroke_path(&paths.cradle, &solid, &stroke, t, None);
    }
    if part != MicPart::Handler {
        // Loosened, the phone comes up out of the stand and leans on its bottom edge.
        let tp = if pose.loosen.abs() > 0.001 {
            let local = Transform::from_translate(0.0, -34.0 * pose.loosen)
                .pre_concat(Transform::from_rotate_at(7.0 * pose.loosen, 258.9, 395.0));
            t.pre_concat(local)
        } else {
            t
        };
        // The plain phone of the list is a little narrower; its corners are about the same.
        let (pw, pr) = (188.468 + (170.5 - 188.468) * pose.flat, 36.0 + (34.0 - 36.0) * pose.flat);
        if let Some(phone) = rrect(258.9 - pw / 2.0, 71.0, pw, 323.936, pr) {
            layer.fill_path(&phone, &solid, FillRule::Winding, tp, None);
        }
        // Small sizes use the design's version with the bigger speaker and camera.
        let (bar, cam) = if size < 64.0 {
            (rrect(219.525, 360.29, 78.795, 16.371, 8.18551), rrect(229.363, 86.19, 59.1187, 22.4417, 11.2209))
        } else {
            (rrect(228.76, 374.76, 60.0151, 12.4692, 6.23458), rrect(241.76, 81.81, 34.2512, 13.0019, 6.50096))
        };
        // The speaker and camera fade out as the phone turns into the plain one.
        let cut_flat = paint([0, 0, 0, (255.0 * (1.0 - pose.flat)).round() as u8], BlendMode::DestinationOut);
        for p in [bar, cam].into_iter().flatten() {
            layer.fill_path(&p, if pose.flat > 0.0 { &cut_flat } else { &cut }, FillRule::Winding, tp, None);
        }
    }
    let (from, to) = span(slash);
    if part == MicPart::Whole && to - from > 0.01 {
        let mut pb = PathBuilder::new();
        pb.move_to(93.93 + (423.93 - 93.93) * from, 455.47 + (125.47 - 455.47) * from);
        pb.line_to(93.93 + (423.93 - 93.93) * to, 455.47 + (125.47 - 455.47) * to);
        if let Some(l) = pb.finish() {
            let gap = Stroke { width: 48.64, line_cap: LineCap::Round, ..Stroke::default() };
            layer.stroke_path(&l, &cut, &gap, t, None);
            let bar = Stroke { width: 25.6, line_cap: LineCap::Round, ..Stroke::default() };
            layer.stroke_path(&l, &solid, &bar, t, None);
        }
    }
    cv.composite(&layer, (cx * cv.scale - side as f32 / 2.0).round() as i32, (cy * cv.scale - side as f32 / 2.0).round() as i32);
}

/// Draws the logo inside `r` (logical pixels) of the canvas.
pub fn draw(cv: &mut Canvas, r: Rect, big: bool, look: &Look, pose: Pose) {
    let px = (r.w * cv.scale).round().max(1.0) as u32;
    if let Some(layer) = render(px, big, look, pose) {
        cv.composite(&layer, (r.x * cv.scale).round() as i32, (r.y * cv.scale).round() as i32);
    }
}

/// The small logo drawn over a copy of what was behind it: the pixels (blue, green, red, alpha)
/// that replace that square of the window when only the logo changed.
pub fn patch(under: &Pixmap, look: &Look, pose: Pose) -> Option<Vec<u8>> {
    let layer = render(under.width(), false, look, pose)?;
    let mut bg = under.clone();
    bg.draw_pixmap(0, 0, layer.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    let mut out = bg.data().to_vec();
    for px in out.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    Some(out)
}

/// The logo as straight (not premultiplied) RGBA pixels, for icons.
pub fn rgba(px: u32, big: bool, look: &Look, pose: Pose) -> Vec<u8> {
    let Some(pm) = render(px, big, look, pose) else { return vec![0; (px * px * 4) as usize] };
    let mut out = Vec::with_capacity((px * px * 4) as usize);
    for c in pm.pixels() {
        let c = c.demultiply();
        out.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_shapes_have_a_sensible_size() {
        let p = profiles();
        for (name, v) in [("cookie", &p.cookie), ("sun", &p.sun)] {
            let (lo, hi) = v.iter().fold((f32::MAX, 0.0f32), |(l, h), &r| (l.min(r), h.max(r)));
            assert!((190.0..250.0).contains(&lo) && hi < 260.0 && hi > 225.0, "{name}: {lo} .. {hi}");
        }
    }

    #[test]
    fn morphing_goes_from_one_shape_to_the_other() {
        let p = profiles();
        let a = at(&p.cookie, 0.3);
        let b = at(&p.sun, 0.3);
        assert!((a - b).abs() > 0.1 || (at(&p.cookie, 0.9) - at(&p.sun, 0.9)).abs() > 0.1);
    }

    #[test]
    fn the_logo_is_drawn_with_transparent_corners_and_a_solid_middle() {
        let pal = crate::theme::palette(None, true);
        let l = look(&pal, 0.0);
        let px = rgba(64, false, &l, Pose { morph: 0.0, angle: 0.0, slash: 0.0 });
        assert_eq!(px[3], 0, "corner");
        assert_eq!(px[((32 * 64 + 32) * 4 + 3) as usize], 255, "middle");
    }

    #[test]
    fn the_muting_bar_changes_the_picture() {
        let pal = crate::theme::palette(None, false);
        let l = look(&pal, 1.0);
        let a = rgba(96, true, &l, Pose { morph: 1.0, angle: 0.0, slash: 0.0 });
        let b = rgba(96, true, &l, Pose { morph: 1.0, angle: 0.0, slash: 1.0 });
        assert_ne!(a, b);
    }
}

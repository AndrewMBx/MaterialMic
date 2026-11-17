//! Adding a device: the QR code for pairing a phone, drawn in the brand's own style, next to the
//! other way of doing it. The code is purple whatever the accent (it is the brand's, not the
//! theme's). Squares join where they touch; the ones that stand alone are shapes of the brand's
//! family, no two next to each other alike; the three corner marks have each their own shape. Every
//! now and then one of the shapes turns a quarter turn clockwise, with a spring, at no fixed rhythm.
//! The code always stays dark on light so that cameras read it.

use super::*;
use std::f32::consts::FRAC_PI_2;

/// The brand's two purples the squares go between, corner to corner, and the paper.
const INK_A: Color = [0x35, 0x22, 0x78, 255];
const INK_B: Color = [0x6A, 0x3F, 0xC4, 255];
const PAPER: Color = [0xFE, 0xF9, 0xFF, 255];

/// The sheet behind the code and the cookie that peeks out from under it, light and dark.
fn sheet_colors(dark: bool) -> (Color, Color) {
    if dark { ([0x2C, 0x22, 0x4F, 255], [0x4A, 0x39, 0x86, 255]) } else { ([0xEA, 0xDD, 0xFF, 255], [0xD3, 0xC0, 0xFA, 255]) }
}

/// The small QR glyph of the "scan" way.
fn qr_glyph(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Color) {
    let (u, o) = (s / 9.0, s / 2.0);
    for (dx, dy) in [(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)] {
        cv.fill_rrect(Rect::new(cx - o + dx * u, cy - o + dy * u, 4.0 * u, 4.0 * u), 1.1 * u, c);
    }
    cv.fill_rrect(Rect::new(cx - o + 5.0 * u, cy - o + 5.0 * u, 1.8 * u, 1.8 * u), 0.5 * u, c);
    cv.fill_rrect(Rect::new(cx - o + 7.2 * u, cy - o + 7.2 * u, 1.8 * u, 1.8 * u), 0.5 * u, c);
}

/// The shapes a lone square can be: (lobes, depth); 0 lobes is a circle and 1 a soft square. The
/// ones with lobes look different after a quarter turn, so those are the ones that turn.
const SHAPES: [(u32, f32); 7] = [(0, 0.0), (1, 0.0), (3, 0.2), (5, 0.17), (6, 0.15), (7, 0.14), (9, 0.12)];

/// Which shape a lone square at (x, y) has: scattered, and not the same as the lone squares at
/// its upper neighbors.
fn shape_at(x: usize, y: usize, lone: &dyn Fn(usize, usize) -> bool) -> usize {
    let hash = |x: usize, y: usize| ((x * 73_856_093) ^ (y * 19_349_663) ^ 0x5bd1) % SHAPES.len();
    let mut k = hash(x, y);
    for (dx, dy) in [(-1isize, -1isize), (1, -1), (-2, 0), (0, -2)] {
        let (nx, ny) = (x as isize + dx, y as isize + dy);
        if nx >= 0 && ny >= 0 && lone(nx as usize, ny as usize) && hash(nx as usize, ny as usize) == k {
            k = (k + 1) % SHAPES.len();
        }
    }
    k
}

impl Frame<'_> {
    /// "Add device": the code on the left and the two ways to use it (or to do it without it) on the
    /// right. A phone that starts the other way brings up its own dialog with the digits.
    pub(super) fn qr_dialog(&mut self) {
        let open = self.ui.qr_open && self.snap.pairing.is_none();
        self.dialog_anim("qr-open", open, |f| f.qr_body());
    }

    fn qr_body(&mut self) {
        let p = self.pal;
        let (sw, _) = self.size;
        let r = self.dialog_frame((sw - 24.0).min(696.0), 440.0);
        // The list of phones found is kept up to date (about once a second).
        self.out.slow_tick = true;

        // The code's side: a sheet, the brand's cookie peeking out from behind the paper.
        let (sheet_color, cookie_color) = sheet_colors(p.dark);
        let sheet = Rect::new(r.x + 12.0, r.y + 12.0, 340.0, r.h - 24.0);
        self.cv.fill_rrect(sheet, 18.0, sheet_color);
        self.cv.fill_cookie(sheet.cx(), sheet.cy(), sheet.w * 0.47, 0.0, 0.0, cookie_color);
        let card = Rect::new(sheet.cx() - 150.0, sheet.cy() - 150.0, 300.0, 300.0);
        match self.snap.qr.clone() {
            Some(qr) => self.qr_code(card, &qr),
            None => self.cv.fill_rrect(card, 28.0, PAPER),
        }

        // The two ways, each with a name and one short line.
        let x = sheet.right() + 28.0;
        let w = r.right() - 28.0 - x;
        self.text(self.s.add_device, x, r.y + 44.0, 20.0, Weight::Semi, p.on_surface, Align::Left);
        let first = r.y + 92.0;
        let end = self.way(x, first, 0, self.s.qr_way_camera, Some(self.s.qr_hint));
        self.cv.fill_rrect(Rect::new(x, end + 18.0, w, 1.0), 0.5, with_alpha(p.outline, 90));
        let second = end + 36.0;
        let end = self.way(x, second, 1, self.s.qr_way_network, None);
        self.phones_found(x + 54.0, end + 4.0, w - 54.0, r.bottom() - 24.0 - 44.0 - 8.0);

        let close = Rect::new(r.right() - 24.0 - 116.0, r.bottom() - 24.0 - 44.0, 116.0, 44.0);
        let outside = self.pressed_outside(r);
        if self.button("close-qr", close, self.s.close, false) || outside {
            self.out.actions.push(Action::QrClose);
            self.ui.qr_open = false;
        }
    }

    /// One way of adding a device: a round glyph, its name and, if given, a short line under it.
    /// Returns where it ends.
    fn way(&mut self, x: f32, y: f32, glyph: u8, title: &str, line: Option<&str>) -> f32 {
        let p = self.pal;
        let (cx, cy) = (x + 20.0, y + 20.0);
        self.cv.fill_circle(cx, cy, 20.0, p.primary_container);
        match glyph {
            0 => qr_glyph(&mut self.cv, cx, cy, 20.0, p.on_primary_container),
            _ => self.cv.icon_phone_small(cx, cy, 22.0, p.on_primary_container),
        }
        let tx = x + 54.0;
        match line {
            Some(line) => {
                self.text(title, tx, y + 11.0, 16.0, Weight::Semi, p.on_surface, Align::Left);
                self.text(line, tx, y + 32.0, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
                y + 44.0
            }
            None => {
                self.text(title, tx, y + 20.0, 16.0, Weight::Semi, p.on_surface, Align::Left);
                y + 40.0
            }
        }
    }

    /// The phones on their "add a PC" screen, each with a button to pair, as many as fit above `limit`.
    fn phones_found(&mut self, x: f32, y: f32, w: f32, limit: f32) {
        let p = self.pal;
        let phones = self.snap.pairable.clone();
        if phones.is_empty() {
            self.text(self.s.qr_other_way, x, y + 14.0, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
            return;
        }
        let mut y = y;
        for (id, name) in phones {
            if y + 36.0 > limit {
                break;
            }
            let asking = self.snap.inviting.as_deref() == Some(id.as_str());
            let btn = Rect::new(x + w - 84.0, y, 84.0, 34.0);
            self.cv.fill_circle(x + 17.0, y + 17.0, 17.0, p.secondary_container);
            self.cv.icon_phone_small(x + 17.0, y + 17.0, 20.0, p.on_secondary_container);
            let label = self.cv.fit(&name, w - 84.0 - 44.0 - 8.0, 14.0, Weight::Semi);
            self.text(&label, x + 44.0, y + 17.0, 14.0, Weight::Semi, p.on_surface, Align::Left);
            if asking {
                self.text(self.s.waiting_phone, btn.right(), y + 17.0, 12.0, Weight::Regular, p.on_surface_variant, Align::Right);
            } else if self.button(&format!("invite-{id}"), btn, self.s.pair_phone, true) {
                self.out.actions.push(Action::Invite(id.clone()));
            }
            y += 38.0;
            if let Some((who, declined)) = &self.snap.invite_result {
                if *who == id && y + 16.0 <= limit {
                    let note = if *declined { self.s.invite_declined } else { self.s.invite_failed };
                    self.text(note, x + 44.0, y - 4.0, 12.0, Weight::Regular, p.error, Align::Left);
                    y += 16.0;
                }
            }
        }
    }

    /// The angle a shape of the code is turned to: a quarter turn each time it was told to turn, with
    /// a spring (it overshoots a little and settles). Shapes that never turned stay at 0.
    fn qr_angle(&mut self, key: u32) -> f32 {
        match self.ui.qr_turns.get(&key).copied() {
            Some(turns) => self.spring_with(0x7100_0000 + key, turns as f32 * FRAC_PI_2, 170.0, 0.42),
            None => 0.0,
        }
    }

    /// Now and then, at no fixed rhythm, lets one of the shapes that look different when turned
    /// (the three corner marks, the middle one and the lone squares with lobes) take its next quarter turn.
    fn qr_turn_one(&mut self, spinners: &[u32]) {
        if self.input.reduce_motion || spinners.is_empty() {
            return;
        }
        self.ui.qr_clock += self.input.dt.min(0.5);
        if self.ui.qr_clock < self.ui.qr_next {
            return;
        }
        let mut next = || {
            let mut x = self.ui.qr_rng;
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            self.ui.qr_rng = x;
            (x >> 11) as f32 / (1u64 << 53) as f32
        };
        // The first four (the three corner marks and the middle one) are over half of the turns, so
        // they are seen more than their number says.
        let special = spinners.len().min(4);
        let pick = if spinners.len() <= 4 || next() < 0.55 {
            (next() * special as f32) as usize
        } else {
            special + (next() * (spinners.len() - special) as f32) as usize
        };
        let key = spinners[pick.min(spinners.len() - 1)];
        let wait = 0.35 + next() * 1.0;
        *self.ui.qr_turns.entry(key).or_insert(0) += 1;
        self.ui.qr_next = self.ui.qr_clock + wait;
    }

    /// Draws the code in `card` (a rounded sheet of paper with the shapes inside).
    fn qr_code(&mut self, card: Rect, qr: &crate::app::QrView) {
        self.shadow(card, 14.0);
        self.cv.fill_rrect(card, 28.0, PAPER);
        let n = qr.width;
        if n == 0 || qr.modules.len() != n * n {
            return;
        }
        let inset = 23.0;
        let cell = (card.w - 2.0 * inset) / n as f32;
        let (x0, y0) = (card.x + inset, card.y + inset);
        // Ink goes from one purple to the other along the diagonal.
        let ink_at = |x: f32, y: f32| lerp(INK_A, INK_B, ((x + y) / (2.0 * n as f32)).clamp(0.0, 1.0));
        let dark = |x: isize, y: isize| -> bool {
            x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n && qr.modules[y as usize * n + x as usize]
        };
        let in_finder = |x: usize, y: usize| (x < 7 && y < 7) || (x >= n - 7 && y < 7) || (x < 7 && y >= n - 7);
        // A small round patch in the middle is left for the brand's own piece (a few percent of the
        // code, well inside what the error correction can lose).
        let mid = n as f32 / 2.0;
        let in_centre = |x: usize, y: usize| {
            let (dx, dy) = (x as f32 + 0.5 - mid, y as f32 + 0.5 - mid);
            dx * dx + dy * dy <= 2.6 * 2.6
        };
        let lone = |x: usize, y: usize| {
            let (xi, yi) = (x as isize, y as isize);
            dark(xi, yi) && !in_finder(x, y) && !in_centre(x, y) && !(dark(xi - 1, yi) || dark(xi + 1, yi) || dark(xi, yi - 1) || dark(xi, yi + 1))
        };

        // The shapes that can turn: the three corner marks, then the lone squares with lobes.
        let centre_key = 3 + (n * n) as u32;
        let mut spinners: Vec<u32> = vec![0, 1, 2, centre_key];
        for y in 0..n {
            for x in 0..n {
                if lone(x, y) && SHAPES[shape_at(x, y, &lone)].0 >= 3 {
                    spinners.push(3 + (y * n + x) as u32);
                }
            }
        }
        self.qr_turn_one(&spinners);

        // The squares: soft where nothing touches, joined where a neighbor is dark.
        let round = cell * 0.5;
        for y in 0..n {
            for x in 0..n {
                if !qr.modules[y * n + x] || in_finder(x, y) || in_centre(x, y) {
                    continue;
                }
                let color = ink_at(x as f32 + 0.5, y as f32 + 0.5);
                if lone(x, y) {
                    let (lobes, depth) = SHAPES[shape_at(x, y, &lone)];
                    let (mx, my) = (x0 + (x as f32 + 0.5) * cell, y0 + (y as f32 + 0.5) * cell);
                    match lobes {
                        0 => self.cv.fill_circle(mx, my, cell * 0.5, color),
                        1 => self.cv.fill_rrect(Rect::new(mx - cell * 0.5, my - cell * 0.5, cell, cell), cell * 0.32, color),
                        l => {
                            let angle = self.qr_angle(3 + (y * n + x) as u32);
                            self.cv.fill_flower(mx, my, cell * 0.56, l, depth, angle, color);
                        }
                    }
                    continue;
                }
                let (xi, yi) = (x as isize, y as isize);
                let (l, rt, u, d) = (dark(xi - 1, yi), dark(xi + 1, yi), dark(xi, yi - 1), dark(xi, yi + 1));
                let corner = |a: bool, b: bool| if a || b { 0.0 } else { round };
                // Where two squares meet they overlap a little, so no thin line shows between them.
                let grow = 0.4;
                let rect = Rect::new(
                    x0 + x as f32 * cell - if l { grow } else { 0.0 },
                    y0 + y as f32 * cell - if u { grow } else { 0.0 },
                    cell + if l { grow } else { 0.0 } + if rt { grow } else { 0.0 },
                    cell + if u { grow } else { 0.0 } + if d { grow } else { 0.0 },
                );
                self.cv.fill_rrect4(rect, [corner(l, u), corner(rt, u), corner(rt, d), corner(l, d)], color);
            }
        }

        // The three corner marks: a square ring and a core that is a shape of its own (the proportions stay
        // 1:1:3:1:1). The ring keeps sharp corners: readers look for its straight
        // edges, and even a little rounding made the test reader fail on about one code in ten.
        for (k, (fx, fy)) in [(0usize, 0usize), (n - 7, 0), (0, n - 7)].into_iter().enumerate() {
            let at = |c: f32| (x0 + (fx as f32 + c) * cell, y0 + (fy as f32 + c) * cell);
            let color = ink_at(fx as f32 + 3.5, fy as f32 + 3.5);
            let (ax, ay) = at(0.0);
            self.cv.fill_rrect(Rect::new(ax, ay, 7.0 * cell, 7.0 * cell), 0.0, color);
            let (bx, by) = at(1.0);
            self.cv.fill_rrect(Rect::new(bx, by, 5.0 * cell, 5.0 * cell), 0.0, PAPER);
            let (mx, my) = at(3.5);
            let angle = self.qr_angle(k as u32);
            // A soft triangle, a five-lobed flower and a seven-lobed one.
            match k {
                0 => self.cv.fill_flower(mx, my, 2.2 * cell, 3, 0.2, angle - FRAC_PI_2, color),
                1 => self.cv.fill_flower(mx, my, 2.15 * cell, 5, 0.2, angle, color),
                _ => self.cv.fill_flower(mx, my, 2.1 * cell, 7, 0.14, angle, color),
            }
        }

        // The middle: a round paper patch, an eight-lobed flower in the brand ink and a small paper
        // flower inside it. The flower turns like the others do.
        let (cx, cy) = (x0 + mid * cell, y0 + mid * cell);
        let color = ink_at(mid, mid);
        let angle = self.qr_angle(centre_key);
        self.cv.fill_circle(cx, cy, 2.8 * cell, PAPER);
        self.cv.fill_flower(cx, cy, 2.35 * cell, 8, 0.16, angle, color);
        self.cv.fill_flower(cx, cy, 1.0 * cell, 4, 0.3, -angle + FRAC_PI_2 / 2.0, PAPER);
    }
}

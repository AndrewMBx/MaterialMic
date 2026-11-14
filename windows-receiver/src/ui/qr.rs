//! Adding a device: the QR code for pairing a phone, drawn in the app's own style, next to the other
//! way of doing it. The squares are soft and join where they touch and take the logo's purples from
//! one corner to the other, the three corner marks are rounded, and the brand's mark sits in the
//! middle (the code keeps enough redundancy for that). It sits on the brand's cookie over a tonal
//! sheet. Whatever the accent, the squares stay dark on light so cameras read the code.

use super::*;

/// The middle, as a fraction of the code's width, that is cleared for the brand's mark.
const LOGO: f32 = 0.14;

/// The two dark colors the squares go between (corner to corner) and the paper they are on.
fn colors(p: &Palette) -> (Color, Color, Color) {
    let black = [0, 0, 0, 255];
    (lerp(p.logo[0], black, 0.4), lerp(p.logo[1], black, 0.15), lerp([255, 255, 255, 255], p.primary, 0.05))
}

/// The small QR glyph of the "with the camera" way.
fn qr_glyph(cv: &mut Canvas, cx: f32, cy: f32, s: f32, c: Color) {
    let (u, o) = (s / 9.0, s / 2.0);
    for (dx, dy) in [(0.0, 0.0), (5.0, 0.0), (0.0, 5.0)] {
        cv.fill_rrect(Rect::new(cx - o + dx * u, cy - o + dy * u, 4.0 * u, 4.0 * u), 1.1 * u, c);
    }
    cv.fill_rrect(Rect::new(cx - o + 5.0 * u, cy - o + 5.0 * u, 1.8 * u, 1.8 * u), 0.5 * u, c);
    cv.fill_rrect(Rect::new(cx - o + 7.2 * u, cy - o + 7.2 * u, 1.8 * u, 1.8 * u), 0.5 * u, c);
}

impl Frame<'_> {
    /// "Add device": the code on the left and the two ways to use it (or to do it without it) on the
    /// right. A phone that starts the other way brings up its own dialog with the digits.
    pub(super) fn qr_dialog(&mut self) {
        if !self.ui.qr_open || self.snap.pairing.is_some() {
            return;
        }
        let p = self.pal;
        let (sw, _) = self.size;
        let r = self.dialog_frame((sw - 24.0).min(696.0), 440.0);
        // The list of phones found is kept up to date (about once a second).
        self.out.slow_tick = true;

        // The code's side: a tonal sheet, the brand's cookie peeking out from behind the paper.
        let sheet = Rect::new(r.x + 12.0, r.y + 12.0, 340.0, r.h - 24.0);
        self.cv.fill_rrect(sheet, 18.0, p.primary_container);
        self.cv.fill_cookie(sheet.cx(), sheet.cy(), sheet.w * 0.47, 0.0, 0.0, lerp(p.primary_container, p.logo[1], 0.4));
        let card = Rect::new(sheet.cx() - 150.0, sheet.cy() - 150.0, 300.0, 300.0);
        match self.snap.qr.clone() {
            Some(qr) => self.qr_code(card, &qr),
            None => {
                let (_, _, paper) = colors(&p);
                self.cv.fill_rrect(card, 28.0, paper);
            }
        }

        // The ways.
        let x = sheet.right() + 24.0;
        let w = r.right() - 24.0 - x;
        self.text(self.s.add_device, x, r.y + 38.0, 18.0, Weight::Semi, p.on_surface, Align::Left);
        let mut y = r.y + 78.0;
        y = self.way(x, y, w, 0, self.s.qr_way_camera, self.s.qr_hint) + 22.0;
        let end = self.way(x, y, w, 1, self.s.qr_way_network, self.s.qr_other_way);
        self.phones_found(x + 54.0, end + 6.0, w - 54.0, r.bottom() - 24.0 - 44.0 - 8.0);

        let close = Rect::new(r.right() - 24.0 - 116.0, r.bottom() - 24.0 - 44.0, 116.0, 44.0);
        self.text(self.s.qr_renews, x, close.cy(), 12.0, Weight::Regular, p.on_surface_variant, Align::Left);
        if self.button("close-qr", close, self.s.close, false) {
            self.out.actions.push(Action::QrClose);
            self.ui.qr_open = false;
        }
    }

    /// One way of adding a device: a round glyph, what it is called and how it goes. Returns where
    /// it ends.
    fn way(&mut self, x: f32, y: f32, w: f32, glyph: u8, title: &str, text: &str) -> f32 {
        let p = self.pal;
        let (cx, cy) = (x + 20.0, y + 20.0);
        self.cv.fill_circle(cx, cy, 20.0, p.primary_container);
        match glyph {
            0 => qr_glyph(&mut self.cv, cx, cy, 20.0, p.on_primary_container),
            _ => self.cv.icon_computer(cx, cy, 22.0, p.on_primary_container),
        }
        let tx = x + 54.0;
        self.text(title, tx, y + 8.0, 14.5, Weight::Semi, p.on_surface, Align::Left);
        let mut ty = y + 31.0;
        for line in self.cv.wrap(text, w - 54.0, 13.0, Weight::Regular) {
            self.text(&line, tx, ty, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
            ty += 18.0;
        }
        ty
    }

    /// The phones on their "add a PC" screen, each with a button to pair, as many as fit above `limit`.
    fn phones_found(&mut self, x: f32, y: f32, w: f32, limit: f32) {
        let p = self.pal;
        let phones = self.snap.pairable.clone();
        if phones.is_empty() {
            self.text(self.s.looking_phones, x, y + 12.0, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
            return;
        }
        let mut y = y;
        for (id, name) in phones {
            if y + 36.0 > limit {
                break;
            }
            let asking = self.snap.inviting.as_deref() == Some(id.as_str());
            let btn = Rect::new(x + w - 84.0, y, 84.0, 34.0);
            self.cv.icon_phone(x + 12.0, y + 17.0, 24.0, p.primary);
            let label = self.cv.fit(&name, w - 84.0 - 36.0 - 8.0, 14.0, Weight::Semi);
            self.text(&label, x + 30.0, y + 17.0, 14.0, Weight::Semi, p.on_surface, Align::Left);
            if asking {
                self.text(self.s.waiting_phone, btn.right(), y + 17.0, 12.0, Weight::Regular, p.on_surface_variant, Align::Right);
            } else if self.button(&format!("invite-{id}"), btn, self.s.pair_phone, true) {
                self.out.actions.push(Action::Invite(id.clone()));
            }
            y += 38.0;
            if let Some((who, declined)) = &self.snap.invite_result {
                if *who == id && y + 16.0 <= limit {
                    let note = if *declined { self.s.invite_declined } else { self.s.invite_failed };
                    self.text(note, x + 30.0, y - 4.0, 12.0, Weight::Regular, p.error, Align::Left);
                    y += 16.0;
                }
            }
        }
    }

    /// Draws the code in `card` (a rounded sheet of paper with the squares inside).
    fn qr_code(&mut self, card: Rect, qr: &crate::app::QrView) {
        let p = self.pal;
        let (ink_a, ink_b, paper) = colors(&p);
        self.shadow(card, 14.0);
        self.cv.fill_rrect(card, 28.0, paper);
        let n = qr.width;
        if n == 0 || qr.modules.len() != n * n {
            return;
        }
        let inset = 23.0;
        let cell = (card.w - 2.0 * inset) / n as f32;
        let (x0, y0) = (card.x + inset, card.y + inset);
        // Ink goes from one dark color to the other along the diagonal.
        let ink_at = |x: f32, y: f32| lerp(ink_a, ink_b, ((x + y) / (2.0 * n as f32)).clamp(0.0, 1.0));
        let dark = |x: isize, y: isize| -> bool {
            x >= 0 && y >= 0 && (x as usize) < n && (y as usize) < n && qr.modules[y as usize * n + x as usize]
        };
        let in_finder = |x: usize, y: usize| (x < 7 && y < 7) || (x >= n - 7 && y < 7) || (x < 7 && y >= n - 7);
        let mid = n as f32 / 2.0;
        let clear = LOGO * n as f32 / 2.0;
        let cleared = |x: usize, y: usize| {
            let (dx, dy) = (x as f32 + 0.5 - mid, y as f32 + 0.5 - mid);
            (dx * dx + dy * dy).sqrt() < clear + 0.5
        };

        // The squares: soft where nothing touches, joined where a neighbor is dark.
        let round = cell * 0.5;
        for y in 0..n {
            for x in 0..n {
                if !qr.modules[y * n + x] || in_finder(x, y) || cleared(x, y) {
                    continue;
                }
                let (xi, yi) = (x as isize, y as isize);
                let (l, rt, u, d) = (dark(xi - 1, yi), dark(xi + 1, yi), dark(xi, yi - 1), dark(xi, yi + 1));
                // A neighbor that was cleared for the logo does not join.
                let join = |ok: bool, nx: isize, ny: isize| ok && !(nx >= 0 && ny >= 0 && cleared(nx as usize, ny as usize));
                let (l, rt, u, d) = (join(l, xi - 1, yi), join(rt, xi + 1, yi), join(u, xi, yi - 1), join(d, xi, yi + 1));
                let corner = |a: bool, b: bool| if a || b { 0.0 } else { round };
                // Where two squares meet they overlap a little, so no thin line shows between them.
                let grow = 0.4;
                let rect = Rect::new(
                    x0 + x as f32 * cell - if l { grow } else { 0.0 },
                    y0 + y as f32 * cell - if u { grow } else { 0.0 },
                    cell + if l { grow } else { 0.0 } + if rt { grow } else { 0.0 },
                    cell + if u { grow } else { 0.0 } + if d { grow } else { 0.0 },
                );
                self.cv.fill_rrect4(rect, [corner(l, u), corner(rt, u), corner(rt, d), corner(l, d)], ink_at(x as f32 + 0.5, y as f32 + 0.5));
            }
        }

        // The three corner marks: a ring and a round core (the proportions stay 1:1:3:1:1). The ring's
        // corners are only softened a little: readers look for its straight edges, and a rounder ring
        // stops them from finding the code (checked in tests/window.rs with an independent decoder).
        for (fx, fy) in [(0usize, 0usize), (n - 7, 0), (0, n - 7)] {
            let at = |c: f32| (x0 + (fx as f32 + c) * cell, y0 + (fy as f32 + c) * cell);
            let (ax, ay) = at(0.0);
            self.cv.fill_rrect(Rect::new(ax, ay, 7.0 * cell, 7.0 * cell), 0.6 * cell, ink_at(fx as f32 + 3.5, fy as f32 + 3.5));
            let (bx, by) = at(1.0);
            self.cv.fill_rrect(Rect::new(bx, by, 5.0 * cell, 5.0 * cell), 0.25 * cell, paper);
            let (cx, cy) = at(2.0);
            let (mx, my, color) = (cx + 1.5 * cell, cy + 1.5 * cell, ink_at(fx as f32 + 3.5, fy as f32 + 3.5));
            // Each corner has its own shape from the brand's family: the cookie, a clover, a soft triangle.
            match (fx > 0) as u8 + 2 * (fy > 0) as u8 {
                0 => self.cv.fill_cookie(mx, my, 1.8 * cell, 0.0, 0.0, color),
                1 => self.cv.fill_flower(mx, my, 2.1 * cell, 4, 0.28, std::f32::consts::FRAC_PI_4, color),
                _ => self.cv.fill_flower(mx, my, 2.2 * cell, 3, 0.2, -std::f32::consts::FRAC_PI_2, color),
            }
        }

        // The brand's shape in the middle, on a round patch of paper.
        let (mx, my) = (x0 + mid * cell, y0 + mid * cell);
        self.cv.fill_circle(mx, my, (clear + 0.3) * cell, paper);
        self.cv.fill_cookie(mx, my, clear * cell * 0.98, 0.0, 0.0, ink_b);
        crate::logo::draw_mic(&mut self.cv, mx, my, clear * cell * 1.0, paper, 0.0);
    }
}

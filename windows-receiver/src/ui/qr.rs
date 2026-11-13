//! Adding a device: the QR code for pairing a phone, drawn in the app's own style. The squares are
//! soft and join where they touch, the three corner marks are rounded, and the brand's shape sits in
//! the middle (the code keeps enough redundancy for that). The colors come from the app's accent,
//! dark on light so cameras read it in any theme.

use super::*;

/// The middle, as a fraction of the code's width, that is cleared for the brand's shape.
const LOGO: f32 = 0.2;

/// The dark and light colors of the code, taken from the accent.
fn colors(p: &Palette) -> (Color, Color) {
    (lerp(p.primary, [0, 0, 0, 255], 0.72), lerp([255, 255, 255, 255], p.primary, 0.06))
}

impl Frame<'_> {
    /// "Add device": the code, what it is for and how to do it the other way.
    pub(super) fn qr_dialog(&mut self) {
        if !self.ui.qr_open || self.snap.pairing.is_some() {
            return;
        }
        let p = self.pal;
        let r = self.dialog_frame(400.0, 560.0);
        self.text(self.s.add_device, r.cx(), r.y + 38.0, 18.0, Weight::Semi, p.on_surface, Align::Center);
        let card = Rect::new(r.cx() - 150.0, r.y + 68.0, 300.0, 300.0);
        match self.snap.qr.clone() {
            Some(qr) => self.qr_code(card, &qr),
            None => {
                let (_, paper) = colors(&p);
                self.cv.fill_rrect(card, 28.0, paper);
            }
        }
        let mut y = card.bottom() + 28.0;
        for line in self.cv.wrap(self.s.qr_hint, r.w - 64.0, 14.0, Weight::Regular) {
            self.text(&line, r.cx(), y, 14.0, Weight::Regular, p.on_surface, Align::Center);
            y += 19.0;
        }
        y += 8.0;
        for line in self.cv.wrap(self.s.qr_other_way, r.w - 64.0, 12.5, Weight::Regular) {
            self.text(&line, r.cx(), y, 12.5, Weight::Regular, p.on_surface_variant, Align::Center);
            y += 17.0;
        }
        let close = Rect::new(r.cx() - 60.0, r.bottom() - 28.0 - 44.0, 120.0, 44.0);
        if self.button("close-qr", close, self.s.close, false) {
            self.out.actions.push(Action::QrClose);
            self.ui.qr_open = false;
        }
    }

    /// Draws the code in `card` (a rounded sheet of paper with the squares inside).
    fn qr_code(&mut self, card: Rect, qr: &crate::app::QrView) {
        let p = self.pal;
        let (ink, paper) = colors(&p);
        self.cv.fill_rrect(card, 28.0, paper);
        let n = qr.width;
        if n == 0 || qr.modules.len() != n * n {
            return;
        }
        let inset = 26.0;
        let cell = (card.w - 2.0 * inset) / n as f32;
        let (x0, y0) = (card.x + inset, card.y + inset);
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
                self.cv.fill_rrect4(rect, [corner(l, u), corner(rt, u), corner(rt, d), corner(l, d)], ink);
            }
        }

        // The three corner marks: a ring and a round core (the proportions stay 1:1:3:1:1). The ring's
        // corners are only softened a little: readers look for its straight edges, and a rounder ring
        // stops them from finding the code (checked in tests/window.rs with an independent decoder).
        for (fx, fy) in [(0usize, 0usize), (n - 7, 0), (0, n - 7)] {
            let at = |c: f32| (x0 + (fx as f32 + c) * cell, y0 + (fy as f32 + c) * cell);
            let (ax, ay) = at(0.0);
            self.cv.fill_rrect(Rect::new(ax, ay, 7.0 * cell, 7.0 * cell), 0.6 * cell, ink);
            let (bx, by) = at(1.0);
            self.cv.fill_rrect(Rect::new(bx, by, 5.0 * cell, 5.0 * cell), 0.25 * cell, paper);
            let (cx, cy) = at(2.0);
            self.cv.fill_rrect(Rect::new(cx, cy, 3.0 * cell, 3.0 * cell), 1.5 * cell, ink);
        }

        // The brand's shape in the middle, on a round patch of paper.
        let (mx, my) = (x0 + mid * cell, y0 + mid * cell);
        self.cv.fill_circle(mx, my, (clear + 0.3) * cell, paper);
        self.cv.fill_cookie(mx, my, clear * cell * 0.92, 0.0, 0.0, p.primary);
    }
}

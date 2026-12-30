//! The preferences dialog: a side list of categories and, beside it, the page of the chosen one.

use super::*;
use crate::store::SHORTCUT_ACTIONS;

/// Text being typed in a field.
pub(super) struct Edit {
    pub id: u32,
    pub text: String,
    pub caret: usize,
    /// The other end of the selection (the caret is the moving end); none when nothing is selected.
    pub anchor: Option<usize>,
    /// The mouse went down inside the field and is still down: moving it selects.
    pub dragging: bool,
}

impl Edit {
    pub(super) fn new(id: u32, text: &str) -> Self {
        Edit { id, text: text.to_string(), caret: text.chars().count(), anchor: None, dragging: false }
    }

    /// The selected part as (start, end), when there is one.
    fn selection(&self) -> Option<(usize, usize)> {
        self.anchor.filter(|a| *a != self.caret).map(|a| (a.min(self.caret), a.max(self.caret)))
    }
}

/// Where the word before `at` starts (Ctrl+Left, Ctrl+Backspace).
fn word_start(chars: &[char], at: usize) -> usize {
    let mut i = at.min(chars.len());
    while i > 0 && chars[i - 1].is_whitespace() {
        i -= 1;
    }
    while i > 0 && !chars[i - 1].is_whitespace() {
        i -= 1;
    }
    i
}

/// Where the word after `at` ends, past the spaces that follow it (Ctrl+Right, Ctrl+Delete).
fn word_end(chars: &[char], at: usize) -> usize {
    let mut i = at.min(chars.len());
    while i < chars.len() && !chars[i].is_whitespace() {
        i += 1;
    }
    while i < chars.len() && chars[i].is_whitespace() {
        i += 1;
    }
    i
}

const DIALOG: (f32, f32) = (600.0, 480.0);
const SIDEBAR_W: f32 = 148.0;
const ROW: f32 = 56.0;

fn action_label(s: &Strings, action: &str) -> &'static str {
    match action {
        "toggle_mute" => s.act_toggle_mute,
        "mute" => s.act_mute,
        "unmute" => s.act_unmute,
        "volume_up" => s.act_volume_up,
        "volume_down" => s.act_volume_down,
        "toggle_listen" => s.act_toggle_listen,
        "toggle_noise" => s.act_toggle_noise,
        "toggle_echo" => s.act_toggle_echo,
        "open" => s.act_open,
        "disconnect" => s.act_disconnect,
        _ => "?",
    }
}

impl Frame<'_> {
    pub(super) fn prefs_dialog(&mut self) {
        if self.snap.pairing.is_some() {
            return;
        }
        let open = self.ui.prefs_open;
        self.dialog_anim("prefs-open", open, |f| f.prefs_body());
    }

    fn prefs_body(&mut self) {
        let p = self.pal;
        let s = self.s;
        // The side list sits on a darker ground; the page is a lighter panel with round corners on it.
        let side_w = SIDEBAR_W + 32.0;
        let side_bg = if p.dark { lerp(p.card_high, [0, 0, 0, 255], 0.38) } else { lerp(p.card_high, p.on_surface, 0.08) };
        let r = self.dialog_frame(DIALOG.0, DIALOG.1);
        self.freeze_here(1);
        // The page keeps the dialog's own shape and only its side facing the list is rounded.
        self.cv.fill_rrect4(Rect::new(r.x, r.y, side_w + 24.0, r.h), [28.0, 0.0, 0.0, 28.0], side_bg);
        self.cv.fill_rrect4(Rect::new(r.x + side_w, r.y, r.w - side_w, r.h), [22.0, 28.0, 28.0, 22.0], p.card_high);
        self.text(s.prefs, r.x + 28.0, r.y + 38.0, 18.0, Weight::Semi, p.on_surface, Align::Left);

        // The categories, each with its icon. They answer on the press, not on the release.
        let names = [s.cat_system, s.cat_appearance, s.cat_shortcuts, s.cat_audio, s.cat_connection, s.cat_about];
        use crate::gfx::PrefIcon;
        let icons = [PrefIcon::Computer, PrefIcon::Palette, PrefIcon::Keyboard, PrefIcon::Speaker, PrefIcon::Phone, PrefIcon::Info];
        for (i, name) in names.iter().enumerate() {
            let item = Rect::new(r.x + 16.0, r.y + 68.0 + i as f32 * 48.0, SIDEBAR_W, 44.0);
            let wid = id(&format!("prefs-page{i}"));
            let (hover, _) = self.click_area(wid, item, true);
            let selected = self.ui.prefs_page == i;
            let t = self.anim_with(wid, selected as u8 as f32, 1500.0);
            let glow = self.anim_with(wid ^ 2, (hover && !selected) as u8 as f32, 1500.0);
            let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
            // The icon hops up and grows when the mouse comes, and tips a little.
            let hop = self.spring_with(wid ^ 8, hover as u8 as f32, 520.0, 0.35);
            let item = Rect::new(item.x + 1.5 * press, item.y + 1.0 * press, item.w - 3.0 * press, item.h - 2.0 * press);
            self.cv.fill_rrect(item, 22.0, with_alpha(p.secondary_container, (255.0 * t) as u8));
            self.cv.fill_rrect(item, 22.0, with_alpha(p.on_surface, (30.0 * glow) as u8));
            let fg = lerp(p.on_surface_variant, p.on_secondary_container, t);
            // Outline while it is not the page shown, filled when it is (the two fade into each other).
            let behind = lerp(side_bg, p.secondary_container, t);
            self.cv.icon_filling(icons[i], item.x + 26.0 + 2.5 * hop, item.cy() - 2.0 * hop, 20.0 * (1.0 + 0.28 * hop), fg, behind, t);
            self.text(name, item.x + 48.0 + 2.0 * hop, item.cy(), 14.0, if selected { Weight::Semi } else { Weight::Regular }, fg, Align::Left);
            if self.input.pressed && hover && !selected {
                self.ui.prefs_page = i;
                self.ui.capturing = None;
                self.ui.editing = None;
                self.ui.popup = None;
                self.ui.picker_open = false;
                // The new page comes in with a quick fade and rise.
                self.ui.anim.insert(id("prefs-page-t"), 0.0);
                self.ui.anim_speed.insert(id("prefs-page-t"), 0.0);
            }
        }
        let close = Rect::new(r.x + 16.0, r.bottom() - 20.0 - 40.0, SIDEBAR_W, 40.0);
        if self.button("close-prefs", close, s.close, false) {
            self.ui.prefs_open = false;
            self.ui.capturing = None;
            self.ui.editing = None;
            self.ui.picker_open = false;
        }

        // The X at the top right closes it too, and so does a click anywhere outside the panel
        // (but not in the title bar, whose buttons and dragging go on working).
        let x = Rect::new(r.right() - 16.0 - 36.0, r.y + 16.0, 36.0, 36.0);
        let closing = self.icon_button("prefs-x", x, Canvas::icon_x);
        let (mx, my) = self.input.mouse;
        let busy = self.ui.popup.is_some() || self.ui.capturing.is_some() || self.ui.editing.is_some();
        let outside = self.ui.prefs_open && self.input.pressed && my > TITLE_H && !r.contains(mx, my) && !busy;
        if closing || outside {
            self.ui.prefs_open = false;
            self.ui.capturing = None;
            self.ui.editing = None;
            self.ui.picker_open = false;
        }

        // The page: the same margin (28) from the side panel, from the right edge and from the top.
        let page_t = self.anim_with(id("prefs-page-t"), 1.0, 1500.0);
        let open_t = self.ui.anim.get(&id("prefs-open")).copied().unwrap_or(1.0).clamp(0.0, 1.0);
        self.cv.set_alpha(page_t.clamp(0.0, 1.0) * open_t);
        self.cv.set_offset(0.0, (1.0 - open_t) * 18.0 + (1.0 - page_t) * 8.0);
        let c0 = Rect::new(r.x + side_w + 28.0, r.y + 28.0, r.w - side_w - 56.0, r.h - 56.0);
        self.text(names[self.ui.prefs_page.min(5)], c0.x, c0.y + 14.0, 20.0, Weight::Semi, p.on_surface, Align::Left);
        let c = Rect::new(c0.x, c0.y + 46.0, c0.w, c0.h - 46.0);
        match self.ui.prefs_page {
            0 => self.page_system(c),
            1 => self.page_appearance(c),
            2 => self.page_shortcuts(c),
            3 => self.page_sounds(c),
            4 => self.page_connection(c),
            _ => self.page_about(c),
        }
    }

    /// The small colored title of a group of settings; returns where the group's rows start.
    fn section(&mut self, c: Rect, y: f32, title: &str) -> f32 {
        let color = self.pal.primary;
        self.text(title, c.x, y + 9.0, 12.5, Weight::Semi, color, Align::Left);
        y + 26.0
    }

    /// A thin line between groups; returns where the next group starts.
    fn divider(&mut self, c: Rect, y: f32) -> f32 {
        let color = with_alpha(self.pal.outline, 70);
        self.cv.fill_rrect(Rect::new(c.x, y + 6.0, c.w, 1.0), 0.5, color);
        y + 18.0
    }

    fn note(&mut self, c: Rect, y: f32, text: &str) -> f32 {
        let color = self.pal.on_surface_variant;
        let lines = self.cv.wrap(text, c.w, 12.5, Weight::Regular);
        for (k, line) in lines.iter().enumerate() {
            self.text(line, c.x, y + k as f32 * 17.0, 12.5, Weight::Regular, color, Align::Left);
        }
        y + lines.len() as f32 * 17.0
    }

    fn page_system(&mut self, c: Rect) {
        let prefs = self.snap.prefs.clone();
        let s = self.s;
        let mut y = self.section(c, c.y, s.sec_startup);
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("autostart", row, s.autostart, prefs.autostart, true) {
            self.out.actions.push(Action::Autostart(v));
        }
        y = self.divider(c, y + 48.0 + 10.0);
        y = self.section(c, y, s.sec_window);
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("close-tray", row, s.close_tray, prefs.close_to_tray, true) {
            self.out.actions.push(Action::CloseToTray(v));
        }
        y = self.note(c, y + 48.0 + 8.0, s.close_note);
        // The icon in the tray and on the taskbar when muted.
        y = self.divider(c, y + 6.0);
        y = self.section(c, y, s.tray_muted);
        let choices = [s.tray_inverted, s.tray_red];
        if let Some(i) = self.segmented_n("tray-red", Rect::new(c.x, y, c.w, 40.0), &choices, prefs.tray_red as usize) {
            self.out.actions.push(Action::TrayRed(i == 1));
        }
    }

    fn page_appearance(&mut self, c: Rect) {
        let prefs = self.snap.prefs.clone();
        let s = self.s;
        let mut y = self.section(c, c.y, s.sec_colors);
        let labels = [s.theme_auto, s.theme_light, s.theme_dark];
        if let Some(i) = self.segmented_n("theme", Rect::new(c.x, y, c.w, 40.0), &labels, prefs.theme as usize) {
            self.out.actions.push(Action::Theme(i as u8));
        }
        y += 40.0 + 12.0;
        self.accent_row(Rect::new(c.x, y, c.w, 36.0), prefs.accent);
        // The style of color: five small previews, each in the way it would paint the app.
        y += 36.0 + 14.0;
        self.text(s.sec_scheme, c.x, y + 7.0, 12.5, Weight::Semi, self.pal.on_surface_variant, Align::Left);
        y += 22.0;
        if let Some(i) = self.scheme_row(Rect::new(c.x, y, c.w, 62.0), prefs.scheme, prefs.plain_surfaces) {
            self.out.actions.push(Action::Scheme(i));
        }
        let accent_bottom = y + 62.0;
        let row = Rect::new(c.x, accent_bottom + 6.0, c.w, 48.0);
        if let Some(v) = self.switch_row("plain-surfaces", row, s.plain_surfaces, prefs.plain_surfaces, true) {
            self.out.actions.push(Action::PlainSurfaces(v));
        }
        y = self.divider(c, accent_bottom + 6.0 + 48.0 + 4.0);
        y = self.section(c, y, s.sec_motion);
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("animations", row, s.animations, prefs.animations, true) {
            self.out.actions.push(Action::Animations(v));
        }
        // The color picker floats over the page, below the row of colors.
        let open = self.ui.picker_open;
        let t = self.anim_with(id("picker-t"), open as u8 as f32, 900.0);
        if t > 0.01 {
            // It grows out of the row of colors.
            let (alpha, offset) = (self.cv.alpha(), self.cv.offset());
            self.cv.set_alpha(alpha * t.clamp(0.0, 1.0));
            self.cv.set_offset(offset.0, offset.1 - (1.0 - t) * 10.0);
            if !open {
                self.modal = true;
            }
            self.color_picker(Rect::new(c.x, accent_bottom + 8.0, c.w, 134.0), prefs.accent);
            self.cv.set_alpha(alpha);
            self.cv.set_offset(offset.0, offset.1);
        }
    }

    /// What the accent color is made from: a square of hues (across) and intensities (up and
    /// down), and under it a strip of grays (black to white, for an app without color). Dragging
    /// changes the accent as it goes; it is written to disk when the drag ends.
    fn color_picker(&mut self, r: Rect, chosen: Option<[u8; 3]>) {
        let p = self.pal;
        self.shadow(r, 20.0);
        self.cv.fill_rrect(r, 20.0, p.card);
        self.cv.stroke_rrect(r, 20.0, 1.0, with_alpha(p.outline, 90));
        let sq = Rect::new(r.x + 10.0, r.y + 10.0, r.w - 20.0, 72.0);
        let strip = Rect::new(sq.x, sq.bottom() + 8.0, sq.w, 16.0);
        // What is shown: the color being made (or, with the Windows color, a middle one).
        let (sid, gid) = (id("picker-square"), id("picker-hue"));
        let sq_drag = self.active_start == Some(sid) && self.input.down;
        let hue_drag = self.active_start == Some(gid) && self.input.down;
        self.ui.picker_drag = sq_drag || hue_drag;
        let mut new_square = None;
        let mut new_hue = None;
        let at = |(x, y): (f32, f32), r: Rect| (((x - r.x) / r.w).clamp(0.0, 1.0), ((y - r.y) / r.h).clamp(0.0, 1.0));
        // The dot on the strip stays 8 px inside it: the mouse is measured the same way.
        let strip_at = |x: f32| ((x - strip.x - 8.0) / (strip.w - 16.0)).clamp(0.0, 1.0);
        // Pressing the dot itself and dragging does not make it jump to the mouse: it keeps its place under it.
        let here = if chosen.is_some() { self.ui.pick } else { (270.0, 0.5, 0.8) };
        let dot_sq = (sq.x + here.1 * sq.w, sq.y + (1.0 - here.2) * sq.h);
        let dot_hue = (strip.x + 8.0 + here.0 / 360.0 * (strip.w - 16.0), strip.cy());
        let near = |d: (f32, f32), m: (f32, f32), reach: f32| ((d.0 - m.0).powi(2) + (d.1 - m.1).powi(2)).sqrt() <= reach;
        let (gx, gy) = self.ui.pick_grab;
        if self.hover(sq) {
            self.out.hand = true;
            self.out.hot = sid;
            if self.input.pressed {
                self.ui.active = Some(sid);
                let m = self.input.mouse;
                self.ui.pick_grab = if near(dot_sq, m, 13.0) { (dot_sq.0 - m.0, dot_sq.1 - m.1) } else { (0.0, 0.0) };
                let (gx, gy) = self.ui.pick_grab;
                new_square = Some(at((m.0 + gx, m.1 + gy), sq));
            }
        }
        if self.hover(strip) {
            self.out.hand = true;
            self.out.hot = gid;
            if self.input.pressed {
                self.ui.active = Some(gid);
                let m = self.input.mouse;
                self.ui.pick_grab = if near(dot_hue, m, 12.0) { (dot_hue.0 - m.0, 0.0) } else { (0.0, 0.0) };
                new_hue = Some(strip_at(m.0 + self.ui.pick_grab.0));
            }
        }
        if sq_drag {
            new_square = Some(at((self.input.mouse.0 + gx, self.input.mouse.1 + gy), sq));
        }
        if hue_drag {
            new_hue = Some(strip_at(self.input.mouse.0 + gx));
        }
        // The three numbers are kept as they were picked (a color saved in 8 bits cannot tell the
        // hue of a gray or a black, so reading them back would make the dots jump).
        let (mut h, mut sat, mut val) = if chosen.is_some() || new_square.is_some() || new_hue.is_some() {
            self.ui.pick
        } else {
            (270.0, 0.5, 0.8)
        };
        let changed = new_square.is_some() || new_hue.is_some();
        if let Some((fx, fy)) = new_square {
            sat = fx;
            val = 1.0 - fy;
        }
        if let Some(fx) = new_hue {
            h = fx * 360.0;
        }
        if changed {
            self.ui.pick = (h, sat, val);
        }
        // The pictures of the colors: made again only when the size or the hue changes.
        let scale = self.cv.scale;
        let px = |v: f32| (v * scale).round().max(1.0) as u32;
        let key = (px(sq.w), px(sq.h), px(strip.w), px(strip.h), h.round() as i32);
        if self.ui.picker_img.as_ref().map(|i| i.key) != Some(key) {
            let square = rounded_picture(key.0, key.1, 14.0 * scale, |fx, fy| crate::gfx::hsv(h, fx, 1.0 - fy));
            let rainbow = rounded_picture(key.2, key.3, key.3 as f32 / 2.0, |fx, _| crate::gfx::hsv(fx * 360.0, 0.85, 0.95));
            self.ui.picker_img = square.zip(rainbow).map(|(square, strip)| super::PickerImg { key, square, strip });
        }
        if let Some(img) = self.ui.picker_img.take() {
            self.cv.composite(&img.square, (sq.x * scale).round() as i32, (sq.y * scale).round() as i32);
            self.cv.composite(&img.strip, (strip.x * scale).round() as i32, (strip.y * scale).round() as i32);
            self.ui.picker_img = Some(img);
        }
        if changed {
            let c = crate::gfx::hsv(h, sat, val);
            let rgb = if sat <= 0.004 {
                // A gray: chosen as it looks on the light theme, turned around on the dark one.
                let v = (val * 255.0).round() as u8;
                let v = if p.dark { 255 - v } else { v };
                [v, v, v]
            } else {
                [c[0], c[1], c[2]]
            };
            // The window follows soon (at most 20 times a second; the dot itself always sits under the mouse); the file is written later.
            self.ui.picker_dirty = Some(rgb);
            let last = self.ui.last_send.get(&sid).copied().unwrap_or(0);
            if !self.input.painting && self.input.now_ms.saturating_sub(last) >= 90 {
                self.ui.last_send.insert(sid, self.input.now_ms);
                self.out.actions.push(Action::AccentLive(rgb));
            }
        } else if !self.input.down && !self.input.painting {
            if let Some(rgb) = self.ui.picker_dirty.take() {
                self.out.actions.push(Action::Accent(Some(rgb)));
            }
        }
        // Where the chosen color is: a dot in the square and one on the strip of hues.
        let press = self.anim(sid ^ 1, self.ui.picker_drag as u8 as f32);
        let (mx, my) = (sq.x + sat * sq.w, sq.y + (1.0 - val) * sq.h);
        self.cv.fill_circle(mx, my, 10.0 + 3.0 * press, [255, 255, 255, 255]);
        self.cv.fill_circle(mx, my, 7.0 + 3.0 * press, crate::gfx::hsv(h, sat, val));
        let (hx, hy) = (strip.x + 8.0 + h / 360.0 * (strip.w - 16.0), strip.cy());
        self.cv.fill_circle(hx, hy, 9.0 + 2.0 * press, [255, 255, 255, 255]);
        self.cv.fill_circle(hx, hy, 6.0 + 2.0 * press, crate::gfx::hsv(h, 0.85, 0.95));
        self.text(self.s.pick_hint, r.x + 14.0, r.bottom() - 13.0, 11.5, Weight::Regular, p.on_surface_variant, Align::Left);
        // A click outside the picker closes it.
        let (px, py) = self.input.mouse;
        if self.input.pressed && !r.contains(px, py) && !self.ui.picker_swatch.contains(px, py) {
            self.ui.picker_open = false;
        }
    }

    /// The accent color: "Windows" (the default) and a few colors to choose from.
    /// The styles of color as tiles (each shows a little of the palette it makes from the accent). Returns the
    /// one chosen.
    fn scheme_row(&mut self, r: Rect, chosen: u8, plain: bool) -> Option<u8> {
        let p = self.pal;
        let n = crate::theme::SCHEMES;
        let gap = 8.0;
        let w = ((r.w - gap * (n as f32 - 1.0)) / n as f32).floor();
        let mut picked = None;
        for k in 0..n {
            let tile = Rect::new(r.x + k as f32 * (w + gap), r.y, w, r.h);
            let wid = id(&format!("scheme{k}"));
            let (hover, clicked) = self.click_area(wid, tile, true);
            let on = chosen as usize == k;
            let t = self.anim(wid ^ 2, on as u8 as f32);
            let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
            let sq = 1.0 - 0.05 * press;
            let shown = Rect::new(tile.cx() - tile.w * sq / 2.0, tile.cy() - tile.h * sq / 2.0, tile.w * sq, tile.h * sq);
            // The preview palette: this style on the accent, as it would look in the app.
            let pr = crate::theme::palette_styled(Some(p.seed), p.dark, plain, k as u8);
            let radius = 22.0 - 8.0 * t;
            self.cv.fill_rrect(shown, radius, lerp(pr.card, pr.primary_container, t * 0.9));
            if hover {
                self.overlay(shown, radius, 14);
            }
            if t > 0.01 {
                self.cv.stroke_rrect(shown, radius, 2.0, with_alpha(pr.primary, (t * 255.0) as u8));
            }
            // Three dots: the main color, its soft fill and the secondary one.
            let cy = shown.y + 21.0;
            let cx = shown.cx();
            self.cv.fill_circle(cx - 11.0, cy, 8.5, pr.primary);
            self.cv.fill_circle(cx + 3.0, cy, 8.5, pr.primary_container);
            self.cv.fill_circle(cx + 17.0, cy, 8.5, pr.secondary_container);
            let name = self.cv.fit(self.s.schemes[k], shown.w - 4.0, 11.5, Weight::Semi);
            self.text(&name, shown.cx(), shown.bottom() - 15.0, 11.5, Weight::Semi, lerp(p.on_surface_variant, pr.on_primary_container, t), Align::Center);
            if clicked && !on {
                picked = Some(k as u8);
            }
        }
        picked
    }

    fn accent_row(&mut self, r: Rect, chosen: Option<[u8; 3]>) {
        const COLORS: [[u8; 3]; 7] = [
            [0x67, 0x50, 0xa4], // the logo's purple
            [0x1a, 0x73, 0xe8],
            [0x00, 0x89, 0x7b],
            [0x2e, 0x7d, 0x32],
            [0xf5, 0x7c, 0x00],
            [0xd3, 0x2f, 0x2f],
            [0xd8, 0x1b, 0x60],
        ];
        let p = self.pal;
        let dark = p.dark;
        // The Windows button.
        let wid = id("accent-windows");
        let pill = Rect::new(r.x, r.y, 84.0, r.h);
        let (hover, clicked) = self.click_area(wid, pill, true);
        let t = self.anim(wid ^ 2, chosen.is_none() as u8 as f32);
        self.cv.fill_rrect(pill, r.h / 2.0, lerp(p.secondary_container, p.primary, t));
        if hover {
            self.cv.fill_rrect(pill, r.h / 2.0, with_alpha(lerp(p.on_secondary_container, p.on_primary, t), 20));
        }
        let label = self.s.accent_windows;
        self.text(label, pill.cx(), pill.cy(), 13.0, Weight::Semi, lerp(p.on_secondary_container, p.on_primary, t), Align::Center);
        if clicked && chosen.is_some() {
            self.out.actions.push(Action::Accent(None));
        }
        // The colors, each drawn as it will look in the app.
        let mut x = pill.right() + 10.0;
        for (i, seed) in COLORS.iter().enumerate() {
            let swatch = Rect::new(x, r.y + 2.0, 32.0, 32.0);
            let cid = id(&format!("accent{i}"));
            let (hover, clicked) = self.click_area(cid, swatch, true);
            let on = chosen == Some(*seed);
            let t = self.anim(cid ^ 2, on as u8 as f32);
            let pr = crate::theme::palette_styled(Some(*seed), dark, false, self.snap.prefs.scheme);
            let grow = 1.0 + 0.12 * hover as u8 as f32;
            let radius = 16.0 * grow;
            self.cv.fill_circle(swatch.cx(), swatch.cy(), radius, pr.primary);
            if t > 0.01 {
                let a = (t * 255.0) as u8;
                self.cv.stroke_rrect(Rect::new(swatch.cx() - 17.5, swatch.cy() - 17.5, 35.0, 35.0), 17.5, 2.0, with_alpha(p.on_surface, a));
                self.cv.icon_check(swatch.cx(), swatch.cy(), 16.0, with_alpha(pr.on_primary, a));
            }
            if clicked && !on {
                self.out.actions.push(Action::Accent(Some(*seed)));
            }
            x += 36.0;
        }
        // The last one opens the color picker (it shows the color when a custom one is chosen).
        let swatch = Rect::new(x, r.y + 2.0, 32.0, 32.0);
        self.ui.picker_swatch = swatch;
        let cid = id("accent-custom");
        let (hover, clicked) = self.click_area(cid, swatch, true);
        let custom = chosen.filter(|c| !COLORS.contains(c));
        let t = self.anim(cid ^ 2, custom.is_some() as u8 as f32);
        let open = self.anim(cid ^ 3, self.ui.picker_open as u8 as f32);
        let grow = 1.0 + 0.12 * hover as u8 as f32 + 0.06 * open;
        match custom {
            Some(rgb) => {
                let pr = crate::theme::palette(Some(rgb), dark);
                self.cv.fill_circle(swatch.cx(), swatch.cy(), 16.0 * grow, pr.primary);
                self.cv.stroke_rrect(Rect::new(swatch.cx() - 17.5, swatch.cy() - 17.5, 35.0, 35.0), 17.5, 2.0, with_alpha(p.on_surface, (t * 255.0) as u8));
                self.cv.icon_check(swatch.cx(), swatch.cy(), 16.0, with_alpha(pr.on_primary, (t * 255.0) as u8));
            }
            None => self.pastel_wheel(swatch.cx(), swatch.cy(), 32.0 * grow),
        }
        if clicked {
            self.ui.picker_open = !self.ui.picker_open;
            if self.ui.picker_open {
                if let Some(c) = chosen {
                    let (h, s) = crate::gfx::hue_sat([c[0], c[1], c[2], 255]);
                    let gray = c[0] == c[1] && c[1] == c[2];
                    if gray {
                        // A gray has no hue (the last one stays) and was chosen as on the light theme.
                        let v = c[0] as f32 / 255.0;
                        self.ui.pick = (self.ui.pick.0, 0.0, if dark { 1.0 - v } else { v });
                    } else {
                        self.ui.pick = (h, s, c[0].max(c[1]).max(c[2]) as f32 / 255.0);
                    }
                }
            }
        }
    }

    /// The button that opens the color picker: a soft pastel wheel of hues, white in the middle.
    fn pastel_wheel(&mut self, cx: f32, cy: f32, size: f32) {
        let px = (34.0 * self.cv.scale).round().max(8.0) as u32;
        if self.ui.wheel_img.as_ref().map(|i| i.width()) != Some(px) {
            self.ui.wheel_img = tiny_skia::Pixmap::new(px, px).map(|mut pm| {
                let r = px as f32 / 2.0;
                for y in 0..px {
                    for x in 0..px {
                        let (dx, dy) = (x as f32 + 0.5 - r, y as f32 + 0.5 - r);
                        let d = (dx * dx + dy * dy).sqrt();
                        let edge = (r - d).clamp(0.0, 1.0);
                        if edge <= 0.0 {
                            continue;
                        }
                        let hue = dy.atan2(dx).to_degrees() + 20.0;
                        let k = (d / r).clamp(0.0, 1.0);
                        // Lighter and paler toward the middle, a soft pastel at the rim.
                        let c = crate::theme::oklch(0.97 - 0.12 * k, 0.095 * (k * 1.3).min(1.0), hue);
                        let o = ((y * px + x) * 4) as usize;
                        let d = pm.data_mut();
                        d[o] = (c[0] as f32 * edge) as u8;
                        d[o + 1] = (c[1] as f32 * edge) as u8;
                        d[o + 2] = (c[2] as f32 * edge) as u8;
                        d[o + 3] = (255.0 * edge) as u8;
                    }
                }
                pm
            });
        }
        if let Some(img) = self.ui.wheel_img.take() {
            self.cv.composite_scaled(&img, cx, cy, size);
            self.ui.wheel_img = Some(img);
        }
    }

    fn page_sounds(&mut self, c: Rect) {
        let prefs = self.snap.prefs.clone();
        let s = self.s;
        let mut y = self.section(c, c.y, s.sec_alerts);
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("mute-sound", row, s.mute_sound, prefs.mute_sound, true) {
            self.out.actions.push(Action::MuteSound(v));
        }
        y += 48.0;
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("link-sound", row, s.link_sound, prefs.link_sound, true) {
            self.out.actions.push(Action::LinkSound(v));
        }
        y = self.divider(c, y + 48.0);
        let row = Rect::new(c.x, y, c.w, 48.0);
        let any = prefs.mute_sound || prefs.link_sound;
        if let Some(v) = self.switch_row("mute-vary", row, s.mute_vary, prefs.mute_vary, any) {
            self.out.actions.push(Action::MuteVary(v));
        }
        y += 48.0;
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("classic-sound", row, s.classic_sound, prefs.classic_sounds, any) {
            self.out.actions.push(Action::ClassicSounds(v));
        }
    }

    fn page_connection(&mut self, c: Rect) {
        let s = self.s;
        let y = self.section(c, c.y, s.sec_computer);
        let shown = if self.snap.prefs.pc_name.is_empty() { self.snap.pc_name.clone() } else { self.snap.prefs.pc_name.clone() };
        if let Some(name) = self.text_field("pc-name", Rect::new(c.x, y, c.w, 56.0), s.pc_name_label, &shown) {
            self.out.actions.push(Action::PcName(name));
        }
        let end = self.note(c, y + 56.0 + 16.0, s.pc_name_note);
        self.connection_checks(c, end + 14.0);
    }

    /// Plain checks of what a phone needs to find this computer, each with a tick or a warning.
    fn connection_checks(&mut self, c: Rect, y: f32) {
        let p = self.pal;
        let s = self.s;
        // The addresses are read now and then, not at every frame.
        let now = self.input.now_ms;
        if self.ui.diag_at.is_none_or(|at| now.saturating_sub(at) > 4000) {
            self.ui.diag_ips = crate::qrpair::local_ipv4s().iter().map(|a| a.to_string()).collect();
            self.ui.diag_at = Some(now);
        }
        let y = self.divider(c, y);
        let mut y = self.section(c, y, s.sec_diag);
        let out = &self.snap.output;
        let has_cable = out.devices.iter().any(|d| d.to_lowercase().contains("cable"));
        let on_cable = out.current.to_lowercase().contains("cable");
        let network = self.ui.diag_ips.first().cloned();
        let rows: Vec<(&str, String, bool)> = vec![
            (s.diag_network, network.clone().unwrap_or_else(|| s.diag_no_network.to_string()), network.is_some()),
            (s.diag_phones, if self.snap.phones.is_empty() { s.diag_none.to_string() } else { self.snap.phones.len().to_string() }, !self.snap.phones.is_empty()),
            (s.diag_phone, (if self.snap.phone.is_some() { s.diag_yes } else { s.diag_no }).to_string(), self.snap.phone.is_some()),
            ("VB-CABLE", (if has_cable { s.diag_installed } else { s.diag_missing }).to_string(), has_cable),
            (s.diag_output, if out.current.is_empty() { s.diag_none.to_string() } else { out.current.clone() }, on_cable && !out.error),
        ];
        for (label, value, good) in rows {
            let dot = Rect::new(c.x, y + 3.0, 22.0, 22.0);
            self.cv.fill_circle(dot.cx(), dot.cy(), 11.0, if good { p.primary_container } else { p.error_container });
            if good {
                self.cv.icon_check(dot.cx(), dot.cy(), 13.0, p.on_primary_container);
            } else {
                self.cv.icon_info(dot.cx(), dot.cy(), 13.0, p.on_error_container);
            }
            self.text(label, c.x + 34.0, y + 14.0, 13.5, Weight::Regular, p.on_surface, Align::Left);
            let shown = self.cv.fit(&value, c.w * 0.5, 13.5, Weight::Semi);
            self.text(&shown, c.right(), y + 14.0, 13.5, Weight::Semi, if good { p.on_surface } else { p.error }, Align::Right);
            y += 30.0;
        }
        self.note(c, y + 10.0, s.diag_tip);
    }

    fn page_about(&mut self, c: Rect) {
        let p = self.pal;
        let s = self.s;
        let logo = Rect::new(c.x, c.y + 4.0, 64.0, 64.0);
        self.draw_about_logo(logo);
        self.text(s.app, logo.right() + 18.0, c.y + 26.0, 20.0, Weight::Semi, p.on_surface, Align::Left);
        let version = format!("v{}", self.snap.version);
        self.text(&version, logo.right() + 18.0, c.y + 52.0, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);

        // "Made with ♥ by AndrewMB": the name opens the author's page.
        let y = c.y + 108.0;
        let size = 14.5;
        let before = format!("{} ", s.made_with);
        let by = format!(" {} ", s.made_by);
        let name = "AndrewMB";
        let w_before = self.cv.text_width(&before, size, Weight::Regular);
        self.text(&before, c.x, y, size, Weight::Regular, p.on_surface, Align::Left);
        let heart_x = c.x + w_before + 8.0;
        self.cv.icon_heart(heart_x, y - 0.5, 15.0, p.error);
        let by_x = heart_x + 8.0;
        let w_by = self.cv.text_width(&by, size, Weight::Regular);
        self.text(&by, by_x, y, size, Weight::Regular, p.on_surface, Align::Left);
        let name_x = by_x + w_by;
        let w_name = self.cv.text_width(name, size, Weight::Semi);
        let link = Rect::new(name_x - 4.0, y - 14.0, w_name + 8.0, 28.0);
        let wid = id("author-link");
        let (hover, clicked) = self.click_area(wid, link, true);
        let t = self.anim(wid, hover as u8 as f32);
        self.text(name, name_x, y, size, Weight::Semi, lerp(p.primary, p.on_surface, t * 0.35), Align::Left);
        // The underline only shows while the name is hovered; at rest the colour is enough.
        if t > 0.01 {
            self.cv.fill_rrect(Rect::new(name_x, y + 9.0, w_name * t, 1.5), 0.75, with_alpha(p.primary, (220.0 * t) as u8));
        }
        if clicked {
            self.out.actions.push(Action::OpenUrl("https://yoursit.ee/andrewmb".to_string()));
        }

        self.text(s.license_line, c.x, y + 40.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);

        // Updates: what was found, a button for it, and what to do about a newer version.
        use crate::update::{Mode, Status};
        let mut uy = self.section(c, y + 62.0, s.sec_updates);
        let status = self.snap.update.clone();
        let line = match &status {
            Status::Idle | Status::UpToDate => s.update_up_to_date.to_string(),
            Status::Checking => s.update_checking.to_string(),
            Status::Available(v) => s.update_available.replace("{}", v),
            Status::Installing(v) => s.update_installing.replace("{}", v),
            Status::Failed(None) => s.update_failed.to_string(),
            Status::Failed(Some(v)) => s.update_install_failed.replace("{}", v),
        };
        let color = if matches!(status, Status::Failed(_)) { p.error } else { p.on_surface };
        // The status wraps in the room left of the button and never runs under it.
        let room = c.w - 170.0 - 16.0;
        let mut rows = self.cv.wrap(&line, room, 13.5, Weight::Regular);
        if rows.len() > 2 {
            rows.truncate(2);
            let last = format!("{}…", rows[1]);
            rows[1] = self.cv.fit(&last, room, 13.5, Weight::Regular);
        }
        let first = uy + 18.0 - (rows.len() as f32 - 1.0) * 9.0;
        for (k, row) in rows.iter().enumerate() {
            self.text(row, c.x, first + k as f32 * 18.0, 13.5, Weight::Regular, color, Align::Left);
        }
        let button = Rect::new(c.right() - 170.0, uy, 170.0, 36.0);
        match &status {
            Status::Available(_) | Status::Failed(Some(_)) => {
                if self.button("update-now", button, s.update_now, true) {
                    self.out.actions.push(Action::UpdateInstall);
                }
            }
            Status::Checking | Status::Installing(_) => {}
            _ => {
                if self.button("update-check", button, s.update_check, false) {
                    self.out.actions.push(Action::UpdateCheck);
                }
            }
        }
        uy += 48.0;
        let labels = [s.update_off, s.update_notify, s.update_auto];
        let mode = self.snap.prefs.update_mode;
        if let Some(i) = self.segmented_n("update-mode", Rect::new(c.x, uy, c.w, 40.0), &labels, mode.index()) {
            self.out.actions.push(Action::UpdateMode(Mode::from_index(i)));
        }
        uy += 48.0;
        let channel = self.snap.prefs.update_channel;
        let channels = [s.update_stable, s.update_nightly];
        if let Some(i) = self.segmented_n("update-channel", Rect::new(c.x, uy, c.w, 40.0), &channels, channel.index()) {
            self.out.actions.push(Action::UpdateChannel(crate::update::Channel::from_index(i)));
        }
        let note = if channel == crate::update::Channel::Nightly { s.update_nightly_note } else { s.update_note };
        self.note(c, uy + 40.0 + 14.0, note);
    }

    fn page_shortcuts(&mut self, c: Rect) {
        let p = self.pal;
        let s = self.s;
        let shortcuts = self.snap.prefs.shortcuts.clone();
        let list = Rect::new(c.x, c.y, c.w, c.h - 52.0);
        let total = shortcuts.len() as f32 * ROW;
        let max_scroll = (total - list.h).max(0.0);
        let (mx, my) = self.input.mouse;
        if list.contains(mx, my) && self.input.wheel != 0.0 {
            self.ui.list_scroll = (self.ui.list_scroll - self.input.wheel * 40.0).clamp(0.0, max_scroll);
        }
        self.ui.list_scroll = self.ui.list_scroll.clamp(0.0, max_scroll);
        let scroll = self.ui.list_scroll;

        if shortcuts.is_empty() {
            let note = s.shortcuts_empty;
            self.text(note, c.x, c.y + 20.0, 14.0, Weight::Regular, p.on_surface_variant, Align::Left);
        }

        // Capturing the keys of one row.
        if let Some(i) = self.ui.capturing {
            if let Some((mods, vk)) = self.input.key {
                let clear = matches!(vk, 0x08 | 0x2E) && mods == 0;
                let fkey = (0x70..=0x87).contains(&vk);
                if clear {
                    self.out.actions.push(Action::ShortcutKeys(i, 0, 0));
                    self.ui.capturing = None;
                } else if mods & (1 | 2 | 8) != 0 || fkey || matches!(vk, 0x05 | 0x06) || (vk == 0x04 && mods != 0) {
                    self.out.actions.push(Action::ShortcutKeys(i, mods, vk));
                    self.ui.capturing = None;
                }
            }
        }

        self.cv.set_clip(Some(list));
        let saved_modal = self.modal;
        for (i, item) in shortcuts.iter().enumerate() {
            let top = c.y + i as f32 * ROW - scroll;
            if top + ROW < list.y || top > list.bottom() {
                continue;
            }
            // Only the part of a row that is inside the list reacts to the mouse.
            self.modal = saved_modal || !list.contains(mx, my);

            // What it does.
            let act = Rect::new(c.x, top + 6.0, 150.0, 44.0);
            let aid = id(&format!("sc-act{i}"));
            let (hover, clicked) = self.click_area(aid, act, item.enabled || true);
            let a = self.dim(item.enabled);
            self.cv.fill_rrect(act, 22.0, with_alpha(p.secondary_container, a));
            if hover {
                self.cv.fill_rrect(act, 22.0, with_alpha(p.on_secondary_container, 20));
            }
            let label = self.cv.fit(action_label(s, &item.action), act.w - 50.0, 13.0, Weight::Regular);
            self.text(&label, act.x + 16.0, act.cy(), 13.0, Weight::Regular, with_alpha(p.on_secondary_container, a), Align::Left);
            let is_open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::ShortcutAction(i));
            let turn = self.spring_with(id(&format!("sc-arrow{i}")), is_open as u8 as f32, super::CHEVRON.0, super::CHEVRON.1);
            self.cv.icon_chevron_turn(act.right() - 20.0, act.cy(), 14.0, with_alpha(p.on_secondary_container, a), turn);
            if clicked {
                let items: Vec<(String, String)> =
                    SHORTCUT_ACTIONS.iter().map(|k| (action_label(s, k).to_string(), k.to_string())).collect();
                let selected = SHORTCUT_ACTIONS.iter().position(|k| *k == item.action);
                self.ui.popup = Some(Popup {
                    kind: PopKind::ShortcutAction(i),
                    anchor: Rect::new(act.x, act.y, 230.0, act.h),
                    items,
                    selected,
                    scroll: 0.0,
                    shown: 0.0,
                    fresh: true,
                });
            }

            // Its keys.
            let key = Rect::new(act.right() + 8.0, top + 6.0, 108.0, 44.0);
            let capturing = self.ui.capturing == Some(i);
            let text = if capturing {
                s.shortcut_press.to_string()
            } else if item.key == 0 {
                s.shortcut_none.to_string()
            } else {
                hotkey_label(item.mods, item.key)
            };
            let kid = id(&format!("sc-key{i}"));
            let (khover, kclicked) = self.click_area(kid, key, true);
            let (bg, fg) = if capturing { (p.primary, p.on_primary) } else { (p.card, p.on_surface) };
            self.cv.fill_rrect(key, 22.0, with_alpha(bg, a));
            if khover && !capturing {
                self.overlay(key, 22.0, 16);
            }
            let shown = self.cv.fit(&text, key.w - 20.0, 12.5, Weight::Semi);
            self.text(&shown, key.cx(), key.cy(), 12.5, Weight::Semi, with_alpha(fg, a), Align::Center);
            if kclicked {
                self.ui.capturing = if capturing { None } else { Some(i) };
            }

            // On or off, and remove.
            let on = Rect::new(key.right() + 6.0, top + 4.0, 52.0, 48.0);
            if let Some(v) = self.switch_row(&format!("sc-on{i}"), on, "", item.enabled, true) {
                self.out.actions.push(Action::ShortcutEnabled(i, v));
            }
            let rm = Rect::new(c.right() - 28.0, top + 14.0, 28.0, 28.0);
            let rid = id(&format!("sc-rm{i}"));
            let (rhover, rclicked) = self.click_area(rid, rm, true);
            let rt = self.anim(rid, rhover as u8 as f32);
            self.cv.fill_circle(rm.cx(), rm.cy(), 14.0, with_alpha(p.error_container, (rt * 255.0) as u8));
            self.cv.icon_window_close(rm.cx(), rm.cy(), 16.0, lerp(p.on_surface_variant, p.on_error_container, rt), 0.0);
            self.tip(rid, rm, s.tip_remove);
            if rclicked {
                self.out.actions.push(Action::ShortcutRemove(i));
                self.ui.capturing = None;
            }
        }
        self.modal = saved_modal;
        self.cv.set_clip(None);

        let add = Rect::new(c.x, c.bottom() - 44.0, 190.0, 40.0);
        if self.button("sc-add", add, s.shortcut_add, false) {
            self.out.actions.push(Action::ShortcutAdd);
        }
    }

    /// A row of `labels.len()` joined buttons; the chosen one is a full pill.
    fn segmented_n(&mut self, name: &str, r: Rect, labels: &[&str], selected: usize) -> Option<usize> {
        let wid = id(name);
        let selected = self.held(wid, selected as f32) as usize;
        let p = self.pal;
        let n = labels.len();
        let cell_w = (r.w - 4.0 * (n as f32 - 1.0)) / n as f32;
        let full = r.h / 2.0;
        let mut result = None;
        for (i, label) in labels.iter().enumerate() {
            let cell = Rect::new(r.x + i as f32 * (cell_w + 4.0), r.y, cell_w, r.h);
            let cid = id(&format!("{name}{i}"));
            let (hover, clicked) = self.click_area(cid, cell, true);
            let t = self.anim(cid, (selected == i) as u8 as f32);
            let press = self.anim(cid ^ 1, (hover && self.pressed(cid)) as u8 as f32);
            let inner = (8.0 + (full - 8.0) * t) * (1.0 - 0.5 * press);
            let radii = if i == 0 {
                [full, inner, inner, full]
            } else if i == n - 1 {
                [inner, full, full, inner]
            } else {
                [inner, inner, inner, inner]
            };
            let bg = lerp(p.secondary_container, p.primary, t);
            let fg = lerp(p.on_secondary_container, p.on_primary, t);
            self.cv.fill_rrect4(cell, radii, bg);
            if hover {
                self.cv.fill_rrect4(cell, radii, with_alpha(fg, 20));
            }
            self.text(label, cell.cx(), cell.cy(), 13.5, Weight::Semi, fg, Align::Center);
            if clicked && i != selected {
                self.hold(wid, i as f32);
                result = Some(i);
            }
        }
        result
    }

    /// A filled field with its label inside, where the person can type. Returns the text when
    /// Enter is pressed or the person clicks elsewhere (and the text changed).
    pub(super) fn text_field(&mut self, name: &str, r: Rect, label: &str, value: &str) -> Option<String> {
        let p = self.pal;
        let wid = id(name);
        let (hover, clicked) = self.click_area(wid, r, true);
        let mut done: Option<String> = None;
        let focused = matches!(&self.ui.editing, Some(e) if e.id == wid);
        let (mx, my) = self.input.mouse;
        // Where in the text a mouse position falls (the nearest gap between two letters).
        let caret_at = |f: &Self, text: &str| -> usize {
            let n = text.chars().count();
            let mut best = (f32::MAX, 0);
            for i in 0..=n {
                let before: String = text.chars().take(i).collect();
                let x = r.x + 16.0 + f.cv.text_width(&before, 14.5, Weight::Regular);
                if (mx - x).abs() < best.0 {
                    best = ((mx - x).abs(), i);
                }
            }
            best.1
        };
        if !focused && self.input.pressed && r.contains(mx, my) {
            let mut e = Edit::new(wid, value);
            e.caret = caret_at(self, value);
            e.anchor = Some(e.caret);
            e.dragging = true;
            self.ui.editing = Some(e);
        } else if focused {
            if self.input.pressed && !r.contains(mx, my) {
                done = self.ui.editing.take().map(|e| e.text);
            } else if self.input.pressed {
                let text = self.ui.editing.as_ref().map(|e| e.text.clone()).unwrap_or_default();
                let at = caret_at(self, &text);
                if let Some(e) = self.ui.editing.as_mut() {
                    e.caret = at;
                    e.anchor = Some(at);
                    e.dragging = true;
                }
            } else if self.input.down {
                let dragging = self.ui.editing.as_ref().map(|e| e.dragging).unwrap_or(false);
                if dragging {
                    let text = self.ui.editing.as_ref().map(|e| e.text.clone()).unwrap_or_default();
                    let at = caret_at(self, &text);
                    if let Some(e) = self.ui.editing.as_mut() {
                        e.caret = at;
                    }
                }
            } else if let Some(e) = self.ui.editing.as_mut() {
                e.dragging = false;
            }
        }
        let _ = clicked;
        let mut copy: Option<String> = None;
        if let Some(edit) = self.ui.editing.as_mut().filter(|e| e.id == wid) {
            let mut chars: Vec<char> = edit.text.chars().collect();
            // Replaces the selection (if any) with nothing and puts the caret where it was.
            let cut = |edit: &mut Edit, chars: &mut Vec<char>| -> bool {
                match edit.selection() {
                    Some((a, b)) => {
                        chars.drain(a..b);
                        edit.caret = a;
                        edit.anchor = None;
                        true
                    }
                    None => false,
                }
            };
            for ch in self.input.typed.chars() {
                if ch.is_control() {
                    continue;
                }
                cut(edit, &mut chars);
                if chars.len() < 40 {
                    chars.insert(edit.caret.min(chars.len()), ch);
                    edit.caret += 1;
                }
                edit.anchor = None;
            }
            if let Some((mods, vk)) = self.input.key {
                let ctrl = mods & 0b10 != 0;
                let shift = mods & 0b100 != 0;
                // Moves the caret; with Shift the selection grows, without it the selection goes away.
                let go = |edit: &mut Edit, to: usize| {
                    if shift {
                        edit.anchor.get_or_insert(edit.caret);
                    } else {
                        edit.anchor = None;
                    }
                    edit.caret = to;
                };
                match vk {
                    0x08 => {
                        if !cut(edit, &mut chars) && edit.caret > 0 {
                            let from = if ctrl { word_start(&chars, edit.caret) } else { edit.caret - 1 };
                            chars.drain(from..edit.caret);
                            edit.caret = from;
                        }
                    }
                    0x2E => {
                        if !cut(edit, &mut chars) && edit.caret < chars.len() {
                            let to = if ctrl { word_end(&chars, edit.caret) } else { edit.caret + 1 };
                            chars.drain(edit.caret..to);
                        }
                    }
                    0x25 => {
                        let to = match edit.selection() {
                            Some((a, _)) if !shift && !ctrl => a,
                            _ if ctrl => word_start(&chars, edit.caret),
                            _ => edit.caret.saturating_sub(1),
                        };
                        go(edit, to);
                    }
                    0x27 => {
                        let to = match edit.selection() {
                            Some((_, b)) if !shift && !ctrl => b,
                            _ if ctrl => word_end(&chars, edit.caret),
                            _ => (edit.caret + 1).min(chars.len()),
                        };
                        go(edit, to);
                    }
                    0x24 => go(edit, 0),
                    0x23 => go(edit, chars.len()),
                    // Ctrl+A selects everything, Ctrl+C copies, Ctrl+X cuts (Ctrl+V is the shell's: it types the clipboard).
                    0x41 if ctrl => {
                        edit.anchor = Some(0);
                        edit.caret = chars.len();
                    }
                    0x43 | 0x58 if ctrl => {
                        if let Some((a, b)) = edit.selection() {
                            copy = Some(chars[a..b].iter().collect());
                            if vk == 0x58 {
                                cut(edit, &mut chars);
                            }
                        }
                    }
                    0x0D => done = Some(chars.iter().collect()),
                    _ => {}
                }
            }
            edit.caret = edit.caret.min(chars.len());
            edit.text = chars.into_iter().collect();
            if done.is_some() {
                self.ui.editing = None;
            }
        }
        if copy.is_some() {
            self.out.copy = copy;
        }

        let editing = self.ui.editing.as_ref().filter(|e| e.id == wid);
        let (shown, caret) = match editing {
            Some(e) => (e.text.clone(), Some(e.caret)),
            None => (value.to_string(), None),
        };
        self.cv.fill_rrect(r, 16.0, p.card);
        if hover && caret.is_none() {
            self.overlay(r, 16.0, 14);
        }
        if caret.is_some() {
            self.cv.stroke_rrect(r, 16.0, 2.0, p.primary);
        }
        let label_color = if caret.is_some() { p.primary } else { p.on_surface_variant };
        self.text(label, r.x + 16.0, r.y + 15.0, 11.5, Weight::Regular, label_color, Align::Left);
        if let Some((a, b)) = self.ui.editing.as_ref().filter(|e| e.id == wid).and_then(|e| e.selection()) {
            let x = |n: usize| {
                let before: String = shown.chars().take(n).collect();
                r.x + 16.0 + self.cv.text_width(&before, 14.5, Weight::Regular)
            };
            let (x0, x1) = (x(a), x(b));
            self.cv.fill_rrect(Rect::new(x0, r.y + 25.0, x1 - x0, 22.0), 4.0, p.primary_container);
        }
        self.text(&shown, r.x + 16.0, r.y + 36.0, 14.5, Weight::Regular, p.on_surface, Align::Left);
        if let Some(c) = caret {
            let before: String = shown.chars().take(c).collect();
            let x = r.x + 16.0 + self.cv.text_width(&before, 14.5, Weight::Regular);
            self.cv.fill_rrect(Rect::new(x, r.y + 25.0, 1.5, 22.0), 0.75, p.primary);
        }
        done.filter(|text| text.trim() != value.trim())
    }
}

/// A picture of `w` by `h` pixels with rounded corners (of radius `radius`) whose color at each
/// point is `color(x, y)` with x and y from 0 to 1.
fn rounded_picture(w: u32, h: u32, radius: f32, color: impl Fn(f32, f32) -> crate::gfx::Color) -> Option<tiny_skia::Pixmap> {
    let mut pm = tiny_skia::Pixmap::new(w, h)?;
    let (wf, hf) = (w as f32, h as f32);
    let data = pm.data_mut();
    for y in 0..h {
        for x in 0..w {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // How far inside the rounded corners this pixel is (a soft edge).
            let dx = (radius - fx).max(fx - (wf - radius)).max(0.0);
            let dy = (radius - fy).max(fy - (hf - radius)).max(0.0);
            let inside = (radius - (dx * dx + dy * dy).sqrt() + 0.5).clamp(0.0, 1.0);
            let c = color(fx / wf, fy / hf);
            let o = ((y * w + x) * 4) as usize;
            data[o] = (c[0] as f32 * inside) as u8;
            data[o + 1] = (c[1] as f32 * inside) as u8;
            data[o + 2] = (c[2] as f32 * inside) as u8;
            data[o + 3] = (255.0 * inside) as u8;
        }
    }
    Some(pm)
}

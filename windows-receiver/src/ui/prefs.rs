//! The preferences dialog: a side list of categories and, beside it, the page of the chosen one.

use super::*;
use crate::store::SHORTCUT_ACTIONS;

/// Text being typed in a field.
pub(super) struct Edit {
    pub id: u32,
    pub text: String,
    pub caret: usize,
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
        // The dialog fades and rises in, and does the same backwards when it closes.
        let t = self.anim_with(id("prefs-open"), open as u8 as f32, 260.0);
        if !open && t < 0.01 {
            return;
        }
        let was_modal = self.modal;
        if !open {
            // Going away: nothing in it answers any more.
            self.modal = true;
        }
        self.cv.set_alpha(t.clamp(0.0, 1.0));
        self.cv.set_offset(0.0, (1.0 - t) * 18.0);
        self.prefs_body();
        self.cv.set_alpha(1.0);
        self.cv.set_offset(0.0, 0.0);
        self.modal = was_modal;
    }

    fn prefs_body(&mut self) {
        let p = self.pal;
        let s = self.s;
        let r = self.dialog_frame(DIALOG.0, DIALOG.1);
        // The side list sits on a darker panel.
        let side_bg = if p.dark { lerp(p.card_high, [0, 0, 0, 255], 0.38) } else { lerp(p.card_high, p.on_surface, 0.08) };
        self.cv.fill_rrect4(Rect::new(r.x, r.y, SIDEBAR_W + 32.0, r.h), [28.0, 0.0, 0.0, 28.0], side_bg);
        self.text(s.prefs, r.x + 28.0, r.y + 38.0, 18.0, Weight::Semi, p.on_surface, Align::Left);

        // The categories, each with its icon.
        let names = [s.cat_system, s.cat_appearance, s.cat_shortcuts, s.cat_audio, s.cat_connection, s.cat_about];
        let icons: [fn(&mut Canvas, f32, f32, f32, Color); 6] = [
            Canvas::icon_computer,
            Canvas::icon_palette,
            Canvas::icon_keyboard,
            Canvas::icon_speaker,
            Canvas::icon_phone,
            Canvas::icon_info,
        ];
        for (i, name) in names.iter().enumerate() {
            let item = Rect::new(r.x + 16.0, r.y + 68.0 + i as f32 * 48.0, SIDEBAR_W, 44.0);
            let wid = id(&format!("prefs-page{i}"));
            let (hover, clicked) = self.click_area(wid, item, true);
            let selected = self.ui.prefs_page == i;
            let t = self.anim(wid, selected as u8 as f32);
            let glow = self.anim(wid ^ 2, (hover && !selected) as u8 as f32);
            let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
            let item = Rect::new(item.x + 1.5 * press, item.y + 1.0 * press, item.w - 3.0 * press, item.h - 2.0 * press);
            self.cv.fill_rrect(item, 22.0, with_alpha(p.secondary_container, (255.0 * t) as u8));
            self.cv.fill_rrect(item, 22.0, with_alpha(p.on_surface, (18.0 * glow) as u8));
            let fg = lerp(p.on_surface_variant, p.on_secondary_container, t);
            icons[i](self.cv, item.x + 26.0, item.cy(), 20.0 * (1.0 + 0.1 * glow), fg);
            self.text(name, item.x + 48.0, item.cy(), 14.0, if selected { Weight::Semi } else { Weight::Regular }, fg, Align::Left);
            if clicked && !selected {
                self.ui.prefs_page = i;
                self.ui.capturing = None;
                self.ui.editing = None;
                self.ui.popup = None;
            }
        }

        let c = Rect::new(r.x + 16.0 + SIDEBAR_W + 24.0, r.y + 68.0, r.w - SIDEBAR_W - 16.0 - 24.0 - 28.0, DIALOG.1 - 68.0 - 84.0);
        match self.ui.prefs_page {
            0 => self.page_system(c),
            1 => self.page_appearance(c),
            2 => self.page_shortcuts(c),
            3 => self.page_sounds(c),
            4 => self.page_connection(c),
            _ => self.page_about(c),
        }

        let close = Rect::new(r.right() - 24.0 - 96.0, r.bottom() - 20.0 - 40.0, 96.0, 40.0);
        if self.button("close-prefs", close, s.close, false) {
            self.ui.prefs_open = false;
            self.ui.capturing = None;
            self.ui.editing = None;
        }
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
        let mut y = c.y;
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("autostart", row, s.autostart, prefs.autostart, true) {
            self.out.actions.push(Action::Autostart(v));
        }
        y += ROW;
        let row = Rect::new(c.x, y, c.w, 48.0);
        if let Some(v) = self.switch_row("min-tray", row, s.minimize_tray, prefs.minimize_to_tray, true) {
            self.out.actions.push(Action::MinimizeToTray(v));
        }
        y += ROW;
        self.note(c, y + 8.0, s.close_note);
    }

    fn page_appearance(&mut self, c: Rect) {
        let prefs = self.snap.prefs.clone();
        let s = self.s;
        let p = self.pal;
        self.text(s.theme, c.x, c.y + 8.0, 13.5, Weight::Regular, p.on_surface, Align::Left);
        let labels = [s.theme_auto, s.theme_light, s.theme_dark];
        if let Some(i) = self.segmented_n("theme", Rect::new(c.x, c.y + 24.0, c.w, 40.0), &labels, prefs.theme as usize) {
            self.out.actions.push(Action::Theme(i as u8));
        }
        self.text(s.accent, c.x, c.y + 76.0, 13.5, Weight::Regular, p.on_surface, Align::Left);
        self.accent_row(Rect::new(c.x, c.y + 92.0, c.w, 36.0), prefs.accent);
        let row = Rect::new(c.x, c.y + 136.0, c.w, 48.0);
        if let Some(v) = self.switch_row("animations", row, s.animations, prefs.animations, true) {
            self.out.actions.push(Action::Animations(v));
        }
        self.text(s.tray_muted, c.x, c.y + 192.0, 13.5, Weight::Regular, p.on_surface, Align::Left);
        let choices = [s.tray_inverted, s.tray_red];
        if let Some(i) = self.segmented_n("tray-red", Rect::new(c.x, c.y + 208.0, c.w, 40.0), &choices, prefs.tray_red as usize) {
            self.out.actions.push(Action::TrayRed(i == 1));
        }
        let row = Rect::new(c.x, c.y + 256.0, c.w, 48.0);
        if let Some(v) = self.switch_row("exp-window", row, s.exp_window, prefs.experimental_window, true) {
            self.out.actions.push(Action::ExperimentalWindow(v));
        }
        self.note(c, c.y + 256.0 + 48.0 + 8.0, s.exp_window_note);
    }

    /// The accent color: "Windows" (the default) and a few colors to choose from.
    fn accent_row(&mut self, r: Rect, chosen: Option<[u8; 3]>) {
        const COLORS: [[u8; 3]; 8] = [
            [0x67, 0x50, 0xa4], // the logo's purple
            [0x1a, 0x73, 0xe8],
            [0x00, 0x89, 0x7b],
            [0x2e, 0x7d, 0x32],
            [0xf5, 0x7c, 0x00],
            [0xd3, 0x2f, 0x2f],
            [0xd8, 0x1b, 0x60],
            [0x60, 0x7d, 0x8b],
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
            let pr = crate::theme::palette(Some(*seed), dark);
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
    }

    fn page_sounds(&mut self, c: Rect) {
        let prefs = self.snap.prefs.clone();
        let s = self.s;
        let row = Rect::new(c.x, c.y, c.w, 48.0);
        if let Some(v) = self.switch_row("mute-sound", row, s.mute_sound, prefs.mute_sound, true) {
            self.out.actions.push(Action::MuteSound(v));
        }
        let row = Rect::new(c.x, c.y + ROW, c.w, 48.0);
        if let Some(v) = self.switch_row("link-sound", row, s.link_sound, prefs.link_sound, true) {
            self.out.actions.push(Action::LinkSound(v));
        }
        let row = Rect::new(c.x, c.y + 2.0 * ROW, c.w, 48.0);
        let any = prefs.mute_sound || prefs.link_sound;
        if let Some(v) = self.switch_row("mute-vary", row, s.mute_vary, prefs.mute_vary, any) {
            self.out.actions.push(Action::MuteVary(v));
        }
    }

    fn page_connection(&mut self, c: Rect) {
        let s = self.s;
        let shown = if self.snap.prefs.pc_name.is_empty() { self.snap.pc_name.clone() } else { self.snap.prefs.pc_name.clone() };
        if let Some(name) = self.text_field("pc-name", Rect::new(c.x, c.y, c.w, 56.0), s.pc_name_label, &shown) {
            self.out.actions.push(Action::PcName(name));
        }
        self.note(c, c.y + 78.0, s.pc_name_note);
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
        self.cv.icon_heart(heart_x, y, 17.0, p.error);
        let by_x = heart_x + 9.0;
        let w_by = self.cv.text_width(&by, size, Weight::Regular);
        self.text(&by, by_x, y, size, Weight::Regular, p.on_surface, Align::Left);
        let name_x = by_x + w_by;
        let w_name = self.cv.text_width(name, size, Weight::Semi);
        let link = Rect::new(name_x - 4.0, y - 14.0, w_name + 8.0, 28.0);
        let wid = id("author-link");
        let (hover, clicked) = self.click_area(wid, link, true);
        let t = self.anim(wid, hover as u8 as f32);
        self.text(name, name_x, y, size, Weight::Semi, lerp(p.primary, p.on_surface, t * 0.35), Align::Left);
        self.cv.fill_rrect(Rect::new(name_x, y + 10.0, w_name * (0.35 + 0.65 * t), 1.5), 0.75, with_alpha(p.primary, 200));
        if clicked {
            self.out.actions.push(Action::OpenUrl("https://yoursit.ee/andrewmb".to_string()));
        }

        self.text(s.license_line, c.x, y + 40.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);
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
            let act = Rect::new(c.x, top + 6.0, 168.0, 44.0);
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
            let turn = self.anim(id(&format!("sc-arrow{i}")), is_open as u8 as f32);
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
            let key = Rect::new(act.right() + 8.0, top + 6.0, 118.0, 44.0);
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
    fn text_field(&mut self, name: &str, r: Rect, label: &str, value: &str) -> Option<String> {
        let p = self.pal;
        let wid = id(name);
        let (hover, clicked) = self.click_area(wid, r, true);
        let mut done: Option<String> = None;
        let focused = matches!(&self.ui.editing, Some(e) if e.id == wid);
        if !focused && clicked {
            self.ui.editing = Some(Edit { id: wid, text: value.to_string(), caret: value.chars().count() });
        } else if focused {
            let (mx, my) = self.input.mouse;
            if self.input.pressed && !r.contains(mx, my) {
                done = self.ui.editing.take().map(|e| e.text);
            }
        }
        if let Some(edit) = self.ui.editing.as_mut().filter(|e| e.id == wid) {
            let mut chars: Vec<char> = edit.text.chars().collect();
            for ch in self.input.typed.chars() {
                if !ch.is_control() && chars.len() < 40 {
                    chars.insert(edit.caret.min(chars.len()), ch);
                    edit.caret += 1;
                }
            }
            if let Some((_, vk)) = self.input.key {
                match vk {
                    0x08 if edit.caret > 0 => {
                        chars.remove(edit.caret - 1);
                        edit.caret -= 1;
                    }
                    0x2E if edit.caret < chars.len() => {
                        chars.remove(edit.caret);
                    }
                    0x25 => edit.caret = edit.caret.saturating_sub(1),
                    0x27 => edit.caret = (edit.caret + 1).min(chars.len()),
                    0x24 => edit.caret = 0,
                    0x23 => edit.caret = chars.len(),
                    0x0D => done = Some(chars.iter().collect()),
                    _ => {}
                }
            }
            edit.text = chars.into_iter().collect();
            if done.is_some() {
                self.ui.editing = None;
            }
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
        self.text(&shown, r.x + 16.0, r.y + 36.0, 14.5, Weight::Regular, p.on_surface, Align::Left);
        if let Some(c) = caret {
            let before: String = shown.chars().take(c).collect();
            let x = r.x + 16.0 + self.cv.text_width(&before, 14.5, Weight::Regular);
            self.cv.fill_rrect(Rect::new(x, r.y + 25.0, 1.5, 22.0), 0.75, p.primary);
        }
        done.filter(|text| text.trim() != value.trim())
    }
}

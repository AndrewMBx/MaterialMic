//! The window's content: one screen made for the PC, drawn and hit-tested by the same code.
//!
//! This is an "immediate mode" interface: each frame runs `Ui::frame`, which lays the controls
//! out, draws them (unless the canvas is dry) and reports what the person asked for. Nothing here
//! knows about Windows, so it also runs in tests and can write PNG pictures.

use crate::app::{Action, Snapshot};
use crate::gfx::{with_alpha, Align, Canvas, Color, Rect, Weight};
use crate::strings::Strings;
use crate::theme::Palette;
use std::collections::HashMap;

/// The smallest size (logical pixels) at which everything still fits, and the usual size.
pub const MIN_SIZE: (f32, f32) = (640.0, 552.0);
pub const DEFAULT_SIZE: (f32, f32) = (720.0, 572.0);

const PAD: f32 = 16.0;
const GAP: f32 = 12.0;
const HEADER: f32 = 60.0;
const FOOTER: f32 = 26.0;
const BOTTOM_H: f32 = 146.0;
const ROW_H: f32 = 38.0;
const CARD_RADIUS: f32 = 22.0;
/// A changed setting keeps its new value this long, until the phone has confirmed it.
const HOLD_MS: u64 = 1500;

/// What the mouse and keyboard did since the last frame. `mouse` and `down` are always current;
/// the rest are events that last for one frame.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub mouse: (f32, f32),
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    /// Wheel notches; positive is up.
    pub wheel: f32,
    pub escape: bool,
    pub now_ms: u64,
    /// Seconds since the previous frame.
    pub dt: f32,
}

#[derive(Default)]
pub struct FrameOut {
    pub actions: Vec<Action>,
    /// The mouse is over something clickable.
    pub hand: bool,
    /// An id for what is under the mouse, to know when to repaint.
    pub hot: u32,
    /// Something is still moving, so another frame is needed soon.
    pub animating: bool,
    /// A control is being dragged or a list is open: every mouse move needs a repaint.
    pub busy: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum PopKind {
    Mic,
    Output,
    MonitorDevice,
}

struct Popup {
    kind: PopKind,
    anchor: Rect,
    /// (text, value)
    items: Vec<(String, String)>,
    selected: Option<usize>,
    scroll: usize,
    fresh: bool,
}

pub struct Ui {
    pal: Palette,
    s: &'static Strings,
    active: Option<u32>,
    popup: Option<Popup>,
    phones_open: bool,
    anim: HashMap<u32, f32>,
    holds: HashMap<u32, (f32, u64)>,
    last_send: HashMap<u32, u64>,
}

fn id(name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h = (h ^ b as u32).wrapping_mul(0x0100_0193);
    }
    h
}

fn lerp(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
}

impl Ui {
    pub fn new(pal: Palette, s: &'static Strings) -> Self {
        Self {
            pal,
            s,
            active: None,
            popup: None,
            phones_open: false,
            anim: HashMap::new(),
            holds: HashMap::new(),
            last_send: HashMap::new(),
        }
    }

    pub fn set_theme(&mut self, pal: Palette) {
        self.pal = pal;
    }

    pub fn palette(&self) -> &Palette {
        &self.pal
    }

    /// Runs one frame: lays out, draws on `cv` and returns what the person asked for.
    pub fn frame(&mut self, cv: &mut Canvas, snap: &Snapshot, input: &Input) -> FrameOut {
        let size = (cv.width() as f32 / cv.scale, cv.height() as f32 / cv.scale);
        let mut f = Frame {
            pal: self.pal,
            s: self.s,
            active_start: self.active,
            modal: self.popup.is_some() || self.phones_open || snap.pairing.is_some(),
            ui: self,
            cv,
            input,
            snap,
            out: FrameOut::default(),
            size,
        };
        f.run();
        let mut out = f.out;
        out.busy = self.active.is_some() || self.popup.is_some();
        if input.released {
            self.active = None;
        }
        out
    }
}

struct Frame<'a> {
    ui: &'a mut Ui,
    cv: &'a mut Canvas,
    input: &'a Input,
    snap: &'a Snapshot,
    pal: Palette,
    s: &'static Strings,
    active_start: Option<u32>,
    modal: bool,
    out: FrameOut,
    size: (f32, f32),
}

impl Frame<'_> {
    // ----- small helpers ---------------------------------------------------------------

    fn hover(&self, r: Rect) -> bool {
        !self.modal && r.contains(self.input.mouse.0, self.input.mouse.1)
    }

    /// Hover, press and click of a clickable area.
    fn click_area(&mut self, wid: u32, r: Rect, enabled: bool) -> (bool, bool) {
        let hover = enabled && self.hover(r);
        if hover {
            self.out.hand = true;
            self.out.hot = wid;
            if self.input.pressed {
                self.ui.active = Some(wid);
            }
        }
        let clicked = hover && self.input.released && self.active_start == Some(wid);
        (hover, clicked)
    }

    fn anim(&mut self, wid: u32, target: f32) -> f32 {
        let v = *self.ui.anim.entry(wid).or_insert(target);
        let next = if (target - v).abs() < 0.01 {
            target
        } else {
            v + (target - v) * (self.input.dt * 18.0).clamp(0.0, 1.0)
        };
        if next != target {
            self.out.animating = true;
        }
        self.ui.anim.insert(wid, next);
        next
    }

    fn held(&self, wid: u32, real: f32) -> f32 {
        match self.ui.holds.get(&wid) {
            Some((v, at)) if self.input.now_ms.saturating_sub(*at) < HOLD_MS => *v,
            _ => real,
        }
    }

    fn hold(&mut self, wid: u32, v: f32) {
        self.ui.holds.insert(wid, (v, self.input.now_ms));
    }

    fn dim(&self, enabled: bool) -> u8 {
        if enabled {
            255
        } else {
            90
        }
    }

    fn text(&mut self, s: &str, x: f32, cy: f32, size: f32, w: Weight, c: Color, a: Align) {
        self.cv.text(s, x, cy, size, w, c, a);
    }

    fn card(&mut self, r: Rect) {
        let c = self.pal.card;
        self.cv.fill_rrect(r, CARD_RADIUS, c);
    }

    fn overlay(&mut self, r: Rect, radius: f32, alpha: u8) {
        let c = with_alpha(self.pal.on_surface, alpha);
        self.cv.fill_rrect(r, radius, c);
    }

    // ----- widgets ---------------------------------------------------------------------

    /// A pill button. Returns true when clicked.
    fn button(&mut self, name: &str, r: Rect, label: &str, filled: bool) -> bool {
        let (hover, clicked) = self.click_area(id(name), r, true);
        let (bg, fg) = if filled {
            (self.pal.primary, self.pal.on_primary)
        } else {
            (self.pal.secondary_container, self.pal.on_secondary_container)
        };
        self.cv.fill_rrect(r, r.h / 2.0, bg);
        if hover {
            self.cv.fill_rrect(r, r.h / 2.0, with_alpha(fg, 24));
        }
        self.text(label, r.cx(), r.cy(), 13.5, Weight::Semi, fg, Align::Center);
        clicked
    }

    fn text_button(&mut self, name: &str, r: Rect, label: &str) -> bool {
        let (hover, clicked) = self.click_area(id(name), r, true);
        if hover {
            self.cv.fill_rrect(r, r.h / 2.0, with_alpha(self.pal.primary, 30));
        }
        let c = self.pal.primary;
        self.text(label, r.cx(), r.cy(), 13.5, Weight::Semi, c, Align::Center);
        clicked
    }

    /// A row with a label and a switch. Returns the new value when clicked.
    fn switch_row(&mut self, name: &str, row: Rect, label: &str, on: bool, enabled: bool) -> Option<bool> {
        let wid = id(name);
        let on = self.held(wid, on as u8 as f32) > 0.5;
        let (hover, clicked) = self.click_area(wid, row, enabled);
        let t = self.anim(wid, on as u8 as f32);
        let a = self.dim(enabled);
        let p = self.pal;
        let track = Rect::new(row.right() - 48.0, row.cy() - 14.0, 48.0, 28.0);
        self.cv.fill_rrect(track, 14.0, with_alpha(lerp(p.card_high, p.primary, t), a));
        if t < 0.99 {
            self.cv.stroke_rrect(track, 14.0, 2.0, with_alpha(with_alpha(p.outline, ((1.0 - t) * 255.0) as u8), a));
        }
        let radius = 6.0 + 4.0 * t + if hover { 1.0 } else { 0.0 };
        let cx = track.x + 14.0 + 20.0 * t;
        self.cv.fill_circle(cx, track.cy(), radius, with_alpha(lerp(p.outline, p.on_primary, t), a));
        self.text(label, row.x, row.cy(), 14.0, Weight::Regular, with_alpha(p.on_surface, a), Align::Left);
        if clicked {
            self.hold(wid, (!on) as u8 as f32);
            return Some(!on);
        }
        None
    }

    /// A slider from 0 to `max`. Returns the new value while it is dragged (not too often).
    fn slider(&mut self, name: &str, r: Rect, value: f32, max: f32, enabled: bool) -> Option<f32> {
        let wid = id(name);
        let hover = enabled && self.hover(r);
        let dragging = enabled && self.active_start == Some(wid) && self.input.down;
        let from_mouse = |x: f32| ((x - r.x) / r.w).clamp(0.0, 1.0) * max;
        let mut new = None;
        if hover {
            self.out.hand = true;
            self.out.hot = wid;
            if self.input.pressed {
                self.ui.active = Some(wid);
                new = Some(from_mouse(self.input.mouse.0));
            }
            if self.input.wheel != 0.0 {
                let cur = self.held(wid, value);
                new = Some((cur + self.input.wheel * 0.05 * max).clamp(0.0, max));
            }
        }
        if dragging {
            new = Some(from_mouse(self.input.mouse.0));
        }
        let released_drag = enabled && self.active_start == Some(wid) && self.input.released;
        if released_drag {
            new = Some(from_mouse(self.input.mouse.0));
        }
        let mut emit = None;
        if let Some(v) = new {
            self.hold(wid, v);
            let last = self.ui.last_send.get(&wid).copied().unwrap_or(0);
            if released_drag || self.input.now_ms.saturating_sub(last) >= 60 {
                self.ui.last_send.insert(wid, self.input.now_ms);
                emit = Some(v);
            }
        }
        let shown = self.held(wid, value);
        let a = self.dim(enabled);
        let p = self.pal;
        let x = r.x + (shown / max).clamp(0.0, 1.0) * r.w;
        let track_h = 12.0;
        let ty = r.cy() - track_h / 2.0;
        let handle_w = if hover || dragging { 3.0 } else { 4.0 };
        let left_w = (x - 5.0 - r.x).max(0.0);
        let right_x = (x + 5.0).min(r.right());
        if left_w > 0.5 {
            self.cv.fill_rrect(Rect::new(r.x, ty, left_w, track_h), 6.0, with_alpha(p.primary, a));
        }
        if r.right() - right_x > 0.5 {
            self.cv.fill_rrect(
                Rect::new(right_x, ty, r.right() - right_x, track_h),
                6.0,
                with_alpha(p.secondary_container, a),
            );
        }
        self.cv.fill_rrect(Rect::new(x - handle_w / 2.0, r.cy() - 14.0, handle_w, 28.0), 2.0, with_alpha(p.primary, a));
        emit
    }

    /// A drop-down field. True when clicked (the caller opens the list).
    fn dropdown(&mut self, name: &str, r: Rect, text: &str, enabled: bool, open: bool) -> bool {
        let (hover, clicked) = self.click_area(id(name), r, enabled);
        let a = self.dim(enabled);
        let p = self.pal;
        self.cv.fill_rrect(r, 14.0, with_alpha(p.card_high, a));
        if hover {
            self.overlay(r, 14.0, 14);
        }
        if open {
            self.cv.stroke_rrect(r, 14.0, 2.0, p.primary);
        }
        let shown = self.cv.fit(text, r.w - 52.0, 14.0, Weight::Regular);
        self.text(&shown, r.x + 16.0, r.cy(), 14.0, Weight::Regular, with_alpha(p.on_surface, a), Align::Left);
        self.cv.icon_chevron_down(r.right() - 24.0, r.cy(), 16.0, with_alpha(p.on_surface_variant, a));
        clicked
    }

    /// Two choices side by side. Returns the new index when the other one is clicked.
    fn segmented(&mut self, name: &str, r: Rect, labels: [&str; 2], selected: usize, enabled: bool) -> Option<usize> {
        let wid = id(name);
        let selected = self.held(wid, selected as f32) as usize;
        let a = self.dim(enabled);
        let p = self.pal;
        let t = self.anim(wid, selected as f32);
        self.cv.fill_rrect(r, r.h / 2.0, with_alpha(p.card_high, a));
        let half = (r.w - 8.0) / 2.0;
        let pill = Rect::new(r.x + 4.0 + t * half, r.y + 4.0, half, r.h - 8.0);
        self.cv.fill_rrect(pill, pill.h / 2.0, with_alpha(p.primary, a));
        let mut result = None;
        for i in 0..2 {
            let cell = Rect::new(r.x + 4.0 + i as f32 * half, r.y + 4.0, half, r.h - 8.0);
            let (_, clicked) = self.click_area(id(&format!("{name}{i}")), cell, enabled);
            let c = if (t - i as f32).abs() < 0.5 { p.on_primary } else { p.on_surface_variant };
            self.text(labels[i], cell.cx(), cell.cy(), 13.5, Weight::Semi, with_alpha(c, a), Align::Center);
            if clicked && i != selected {
                self.hold(wid, i as f32);
                result = Some(i);
            }
        }
        result
    }

    fn meter(&mut self, r: Rect, level: u8, enabled: bool) {
        let a = self.dim(enabled);
        let p = self.pal;
        self.cv.fill_rrect(r, r.h / 2.0, with_alpha(p.secondary_container, a));
        // A square root makes quiet voices visible.
        let frac = (level as f32 / 64.0).sqrt();
        let w = (r.w * frac).max(if level > 0 { r.h } else { 0.0 });
        if w > 0.5 {
            self.cv.fill_rrect(Rect::new(r.x, r.y, w.min(r.w), r.h), r.h / 2.0, with_alpha(p.primary, a));
        }
    }

    // ----- the screen ------------------------------------------------------------------

    fn run(&mut self) {
        let p = self.pal;
        self.cv.clear(p.surface);
        let (w, h) = self.size;

        self.header(Rect::new(0.0, 0.0, w, HEADER));
        let content = Rect::new(PAD, HEADER, w - 2.0 * PAD, (h - HEADER - FOOTER - 6.0).max(0.0));
        let col_w = (content.w - GAP) / 2.0;
        let top_h = (content.h - GAP - BOTTOM_H).clamp(280.0, 340.0);
        let a = Rect::new(content.x, content.y, col_w, top_h);
        let c = Rect::new(content.x + col_w + GAP, content.y, col_w, top_h);
        let bottom = Rect::new(content.x, content.y + top_h + GAP, content.w, (content.h - top_h - GAP).max(BOTTOM_H));
        self.card(a);
        if self.snap.phone.is_some() {
            self.microphone_card(a);
        } else {
            self.empty_card(a);
        }
        self.card(c);
        self.sound_card(c);
        self.card(bottom);
        self.bottom_card(bottom);
        self.footer(Rect::new(0.0, h - FOOTER, w, FOOTER));

        self.modal = false;
        self.popup_layer();
        self.phones_dialog();
        self.pairing_dialog();

        if self.input.escape {
            if self.snap.pairing.is_some() {
                self.out.actions.push(Action::Pair(false));
            } else if self.ui.popup.is_some() {
                self.ui.popup = None;
            } else {
                self.ui.phones_open = false;
            }
        }
    }

    fn header(&mut self, r: Rect) {
        let p = self.pal;
        let logo = Rect::new(PAD, 12.0, 36.0, 36.0);
        self.cv.fill_rrect(logo, 12.0, p.primary);
        self.cv.icon_mic(logo.cx(), logo.cy(), 22.0, p.on_primary, None);
        self.text(self.s.app, 62.0, 22.0, 16.0, Weight::Semi, p.on_surface, Align::Left);
        let pc = self.cv.fit(&self.snap.pc_name, 200.0, 12.0, Weight::Regular);
        self.text(&pc, 62.0, 40.0, 12.0, Weight::Regular, p.on_surface_variant, Align::Left);

        // Right side: the phones button, then the status chip to its left.
        let label = if self.snap.phones.is_empty() {
            self.s.phones.to_string()
        } else {
            format!("{} · {}", self.s.phones, self.snap.phones.len())
        };
        let bw = self.cv.text_width(&label, 13.5, Weight::Semi) + 32.0;
        let button = Rect::new(r.right() - PAD - bw, 12.0, bw, 36.0);
        if self.button("phones", button, &label, false) {
            self.ui.phones_open = true;
        }

        let connected = self.snap.phone.is_some();
        let text = if connected { self.snap.phone_name.clone() } else { self.s.waiting.to_string() };
        let max = (button.x - 12.0 - 150.0).max(80.0);
        let text = self.cv.fit(&text, max, 13.0, Weight::Semi);
        let cw = self.cv.text_width(&text, 13.0, Weight::Semi) + 42.0;
        let chip = Rect::new(button.x - 10.0 - cw, 14.0, cw, 32.0);
        let (bg, fg) = if connected { (p.primary_container, p.on_primary_container) } else { (p.card_high, p.on_surface_variant) };
        self.cv.fill_rrect(chip, 16.0, bg);
        self.cv.fill_circle(chip.x + 17.0, chip.cy(), 4.5, if connected { p.primary } else { p.outline });
        self.text(&text, chip.x + 30.0, chip.cy(), 13.0, Weight::Semi, fg, Align::Left);
    }

    fn footer(&mut self, r: Rect) {
        let p = self.pal;
        let st = &self.snap.stats;
        let line = format!(
            "{} {} ms  ·  {} {}  ·  Jitter {:.1} ms",
            self.s.delay, st.delay_ms, self.s.lost, st.lost, st.jitter_ms
        );
        self.text(&line, PAD + 4.0, r.cy(), 12.0, Weight::Regular, p.on_surface_variant, Align::Left);
        let v = format!("v{}", self.snap.version);
        self.text(&v, r.right() - PAD - 4.0, r.cy(), 12.0, Weight::Regular, p.on_surface_variant, Align::Right);
    }

    // ----- left column: the phone's microphone and listening ---------------------------

    fn empty_card(&mut self, r: Rect) {
        let p = self.pal;
        self.cv.icon_phone(r.cx(), r.y + 48.0, 64.0, p.primary);
        self.text(self.s.connect_title, r.cx(), r.y + 98.0, 17.0, Weight::Semi, p.on_surface, Align::Center);
        let width = r.w - 56.0;
        let mut y = r.y + 126.0;
        if self.snap.phones.is_empty() {
            for (i, step) in self.s.steps_first.iter().enumerate() {
                let lines = self.cv.wrap(step, width - 34.0, 13.0, Weight::Regular);
                let badge = Rect::new(r.x + 28.0, y - 9.0, 22.0, 22.0);
                self.cv.fill_circle(badge.cx(), badge.cy(), 11.0, p.primary_container);
                self.text(&(i + 1).to_string(), badge.cx(), badge.cy(), 12.0, Weight::Semi, p.on_primary_container, Align::Center);
                for (k, line) in lines.iter().enumerate() {
                    self.text(line, r.x + 62.0, y + k as f32 * 17.0, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
                }
                y += lines.len() as f32 * 17.0 + 9.0;
            }
        } else {
            for (k, line) in self.cv.wrap(self.s.steps_again, width, 13.5, Weight::Regular).iter().enumerate() {
                self.text(line, r.cx(), y + k as f32 * 18.0, 13.5, Weight::Regular, p.on_surface_variant, Align::Center);
            }
        }
    }

    fn microphone_card(&mut self, r: Rect) {
        let Some(phone) = self.snap.phone.clone() else { return };
        let p = self.pal;
        let x = r.x + PAD;
        let inner = r.w - 2.0 * PAD;

        // Mute button and what it says.
        let mute_id = id("mute");
        let muted = self.held(mute_id, phone.muted as u8 as f32) > 0.5;
        let btn = Rect::new(x, r.y + PAD, 60.0, 60.0);
        let (hover, clicked) = self.click_area(mute_id, btn, true);
        let t = self.anim(id("mute-shape"), (muted || hover) as u8 as f32);
        let (bg, fg) = if muted { (p.error_container, p.on_error_container) } else { (p.primary, p.on_primary) };
        self.cv.fill_rrect(btn, 20.0 + 10.0 * t, bg);
        self.cv.icon_mic(btn.cx(), btn.cy(), 30.0, fg, if muted { Some(bg) } else { None });
        if clicked {
            self.hold(mute_id, (!muted) as u8 as f32);
            self.out.actions.push(Action::Mute(!muted));
        }
        let title = if muted { self.s.mic_muted } else { self.s.mic_on };
        let hint = if muted { self.s.tap_unmute } else { self.s.tap_mute };
        self.text(title, x + 76.0, btn.y + 21.0, 16.0, Weight::Semi, p.on_surface, Align::Left);
        self.text(hint, x + 76.0, btn.y + 42.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);

        // Volume.
        let vy = r.y + 92.0;
        let vol_id = id("volume");
        let shown = self.held(vol_id, phone.volume);
        self.text(self.s.volume, x, vy + 8.0, 13.0, Weight::Regular, p.on_surface, Align::Left);
        self.text(&format!("{}%", (shown * 100.0).round()), x + inner, vy + 8.0, 13.0, Weight::Semi, p.primary, Align::Right);
        if let Some(v) = self.slider("volume", Rect::new(x, vy + 20.0, inner, 28.0), phone.volume, 2.0, true) {
            self.out.actions.push(Action::Volume(v));
        }

        // Level meters: one bar, or one per side in stereo.
        let my = vy + 58.0;
        if phone.stereo {
            for (i, label) in ["L", "R"].iter().enumerate() {
                let y = my + i as f32 * 14.0;
                self.text(label, x, y + 4.0, 10.5, Weight::Semi, p.on_surface_variant, Align::Left);
                self.meter(Rect::new(x + 16.0, y, inner - 16.0, 8.0), self.snap.levels[i], true);
            }
        } else {
            let level = self.snap.levels[0].max(self.snap.levels[1]);
            self.meter(Rect::new(x, my, inner, 8.0), level, true);
        }

        // Microphone choice.
        let dy = r.bottom() - PAD - 40.0;
        self.text(self.s.microphone, x + 2.0, dy - 12.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);
        let mic_id = id("mic");
        let mic = self.held(mic_id, phone.mic.map(|m| m as f32).unwrap_or(-1.0));
        let current = phone
            .mics
            .iter()
            .find(|(i, _)| *i as f32 == mic)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| self.s.automatic.to_string());
        let field = Rect::new(x, dy, inner, 40.0);
        let open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::Mic);
        if self.dropdown("mic-field", field, &current, !phone.mics.is_empty(), open) {
            let mut items = vec![(self.s.automatic.to_string(), String::new())];
            items.extend(phone.mics.iter().map(|(i, l)| (l.clone(), i.to_string())));
            let selected = items.iter().position(|(_, v)| *v == if mic < 0.0 { String::new() } else { (mic as i64).to_string() });
            self.open_popup(PopKind::Mic, field, items, selected);
        }
    }

    fn sound_card(&mut self, r: Rect) {
        let ph = self.snap.phone.clone();
        let enabled = ph.is_some();
        let ph = ph.unwrap_or_default();
        let (can_echo, can_gain, can_stereo) = if enabled { (ph.can_echo, ph.can_gain, ph.can_stereo) } else { (true, true, false) };
        let p = self.pal;
        let a = self.dim(enabled);
        let t = self.s;
        let x = r.x + PAD + 2.0;
        let inner = r.w - 2.0 * PAD - 2.0;
        self.text(t.sound, x, r.y + 24.0, 12.0, Weight::Semi, with_alpha(p.primary, a), Align::Left);
        let mut y = r.y + 34.0;
        let mut row = |this: &mut Self, name: &str, label: &str, value: bool, make: fn(bool) -> Action| {
            let rect = Rect::new(x, y, inner, ROW_H);
            if let Some(v) = this.switch_row(name, rect, label, value, enabled) {
                this.out.actions.push(make(v));
            }
            y += ROW_H;
        };
        if can_echo {
            row(self, "echo", t.echo, ph.echo, Action::Echo);
        }
        row(self, "noise", t.noise, ph.noise, Action::Noise);
        if can_gain {
            row(self, "gain", t.gain, ph.gain, Action::Gain);
        }
        if can_stereo {
            row(self, "stereo", t.stereo, ph.stereo, Action::Stereo);
        }
        y += 10.0;
        self.text(t.sending, x, y + 6.0, 12.5, Weight::Regular, with_alpha(p.on_surface_variant, a), Align::Left);
        let seg = Rect::new(x, y + 18.0, inner, 38.0);
        let selected = ph.low_latency as usize;
        if let Some(i) = self.segmented("send-mode", seg, [t.compact, t.low_latency], selected, enabled) {
            self.out.actions.push(Action::LowLatency(i == 1));
        }
        let shown = self.held(id("send-mode"), selected as f32) as usize;
        let hint = if shown == 1 { t.hint_low } else { t.hint_compact };
        self.text(hint, x + 2.0, seg.bottom() + 14.0, 12.0, Weight::Regular, with_alpha(p.on_surface_variant, a), Align::Left);
    }

    /// The PC side: where the sound goes (left half) and listening on the PC (right half).
    fn bottom_card(&mut self, r: Rect) {
        let p = self.pal;
        let half = (r.w - 3.0 * PAD) / 2.0;
        let left = Rect::new(r.x + PAD + 2.0, r.y, half - 2.0, r.h);
        let right = Rect::new(r.x + 2.0 * PAD + half + 2.0, r.y, half - 2.0, r.h);
        self.cv.fill_rrect(Rect::new(r.x + PAD + half + PAD / 2.0 - 0.5, r.y + 20.0, 1.0, r.h - 40.0), 0.5, with_alpha(p.outline, 60));

        // Output for the apps.
        self.text(self.s.output, left.x, r.y + 24.0, 12.0, Weight::Semi, p.primary, Align::Left);
        let out = self.snap.output.clone();
        let current = out
            .devices
            .iter()
            .find(|d| **d == out.wanted)
            .or_else(|| out.devices.iter().find(|d| !out.wanted.is_empty() && d.to_lowercase().contains(&out.wanted.to_lowercase())))
            .cloned()
            .or_else(|| (!out.current.is_empty()).then(|| out.current.clone()))
            .unwrap_or_else(|| self.s.no_output.to_string());
        let field = Rect::new(left.x, r.y + 36.0, left.w, 40.0);
        let open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::Output);
        if self.dropdown("output-field", field, &current, !out.devices.is_empty(), open) {
            let items: Vec<(String, String)> = out.devices.iter().map(|d| (d.clone(), d.clone())).collect();
            let selected = items.iter().position(|(_, v)| *v == current);
            self.open_popup(PopKind::Output, field, items, selected);
        }
        let y = field.bottom() + 10.0;
        if !out.devices.iter().any(|d| d.to_lowercase().contains("cable")) {
            let lines = self.cv.wrap(self.s.cable_missing, left.w - 112.0, 12.0, Weight::Regular);
            let box_ = Rect::new(left.x, y, left.w, (lines.len() as f32 * 15.0 + 18.0).max(48.0));
            self.cv.fill_rrect(box_, 16.0, p.primary_container);
            let top = box_.cy() - (lines.len() as f32 - 1.0) * 7.5;
            for (k, line) in lines.iter().enumerate() {
                self.text(line, box_.x + 14.0, top + k as f32 * 15.0, 12.0, Weight::Regular, p.on_primary_container, Align::Left);
            }
            let btn = Rect::new(box_.right() - 86.0, box_.cy() - 16.0, 76.0, 32.0);
            if self.button("cable", btn, self.s.cable_download, true) {
                self.out.actions.push(Action::GetVbCable);
            }
        } else {
            let (text, color) = if out.error { (self.s.output_error, p.error) } else { (self.s.output_hint, p.on_surface_variant) };
            for (k, line) in self.cv.wrap(text, left.w, 12.0, Weight::Regular).iter().enumerate() {
                self.text(line, left.x + 2.0, y + 8.0 + k as f32 * 15.0, 12.0, Weight::Regular, color, Align::Left);
            }
        }

        // Listening on the PC.
        let m = self.snap.monitor.clone();
        self.text(self.s.listen, right.x, r.y + 24.0, 12.0, Weight::Semi, p.primary, Align::Left);
        let row = Rect::new(right.x, r.y + 34.0, right.w, 40.0);
        let on = match self.switch_row("listen", row, self.s.listen_hint, m.enabled, true) {
            Some(v) => {
                self.out.actions.push(Action::Monitor(v));
                v
            }
            None => self.held(id("listen"), m.enabled as u8 as f32) > 0.5,
        };
        if on {
            let field = Rect::new(right.x, r.y + 84.0, right.w * 0.5, 40.0);
            let current = if m.device.is_empty() { self.s.windows_default.to_string() } else { m.device.clone() };
            let open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::MonitorDevice);
            if self.dropdown("monitor-field", field, &current, true, open) {
                let mut items = vec![(self.s.windows_default.to_string(), String::new())];
                items.extend(self.snap.output.devices.iter().map(|d| (d.clone(), d.clone())));
                let selected = items.iter().position(|(_, v)| *v == m.device);
                self.open_popup(PopKind::MonitorDevice, field, items, selected);
            }
            let shown = self.held(id("monitor-volume"), m.volume);
            let slider = Rect::new(field.right() + 14.0, field.y + 6.0, right.right() - field.right() - 14.0 - 42.0, 28.0);
            self.text(&format!("{}%", (shown * 100.0).round()), right.right(), field.cy(), 13.0, Weight::Semi, p.primary, Align::Right);
            if let Some(v) = self.slider("monitor-volume", slider, m.volume, 2.0, true) {
                self.out.actions.push(Action::MonitorVolume(v));
            }
        }
    }

    // ----- popups and dialogs ------------------------------------------------------------

    fn open_popup(&mut self, kind: PopKind, anchor: Rect, items: Vec<(String, String)>, selected: Option<usize>) {
        let scroll = selected.map(|s| s.saturating_sub(3)).unwrap_or(0);
        self.ui.popup = Some(Popup { kind, anchor, items, selected, scroll, fresh: true });
    }

    fn popup_layer(&mut self) {
        let Some(mut pop) = self.ui.popup.take() else { return };
        let p = self.pal;
        let item_h = 36.0;
        let visible = pop.items.len().min(7);
        let h = visible as f32 * item_h + 12.0;
        let below = pop.anchor.bottom() + 4.0;
        let y = if below + h <= self.size.1 - 6.0 { below } else { (pop.anchor.y - 4.0 - h).max(6.0) };
        let r = Rect::new(pop.anchor.x, y, pop.anchor.w, h);
        let (mx, my) = self.input.mouse;

        // Scrolling and picking.
        if r.contains(mx, my) && self.input.wheel != 0.0 && pop.items.len() > visible {
            let max = pop.items.len() - visible;
            let step = if self.input.wheel > 0.0 { -1i32 } else { 1 };
            pop.scroll = (pop.scroll as i32 + step).clamp(0, max as i32) as usize;
        }
        pop.scroll = pop.scroll.min(pop.items.len().saturating_sub(visible));
        let mut closed = false;
        if !pop.fresh {
            if self.input.pressed && !r.contains(mx, my) {
                closed = true;
            }
            if self.input.released && r.contains(mx, my) {
                let row = ((my - r.y - 6.0) / item_h).floor();
                if row >= 0.0 && (row as usize) < visible {
                    let index = pop.scroll + row as usize;
                    let value = pop.items[index].1.clone();
                    let action = match pop.kind {
                        PopKind::Mic => {
                            let mic = value.parse::<i64>().ok();
                            self.hold(id("mic"), mic.map(|m| m as f32).unwrap_or(-1.0));
                            Action::Mic(mic)
                        }
                        PopKind::Output => Action::Output(value),
                        PopKind::MonitorDevice => Action::MonitorDevice(value),
                    };
                    self.out.actions.push(action);
                    closed = true;
                }
            }
        }
        pop.fresh = false;

        self.cv.fill_rrect(Rect::new(r.x - 1.0, r.y + 2.0, r.w + 2.0, r.h + 2.0), 16.0, [0, 0, 0, 40]);
        self.cv.fill_rrect(r, 16.0, p.card_high);
        self.cv.stroke_rrect(r, 16.0, 1.0, with_alpha(p.outline, 90));
        for i in 0..visible {
            let index = pop.scroll + i;
            let item = Rect::new(r.x + 6.0, r.y + 6.0 + i as f32 * item_h, r.w - 12.0, item_h);
            let hover = item.contains(mx, my);
            if hover {
                self.out.hand = true;
                self.out.hot = id("popup") + index as u32;
            }
            let selected = pop.selected == Some(index);
            if selected {
                self.cv.fill_rrect(item, 12.0, p.secondary_container);
            } else if hover {
                self.overlay(item, 12.0, 20);
            }
            let color = if selected { p.on_secondary_container } else { p.on_surface };
            let text = self.cv.fit(&pop.items[index].0, item.w - 50.0, 13.5, Weight::Regular);
            self.text(&text, item.x + 12.0, item.cy(), 13.5, Weight::Regular, color, Align::Left);
            if selected {
                self.cv.icon_check(item.right() - 20.0, item.cy(), 16.0, color);
            }
        }
        if !closed {
            self.ui.popup = Some(pop);
        }
    }

    fn dialog_frame(&mut self, w: f32, h: f32) -> Rect {
        let p = self.pal;
        let (sw, sh) = self.size;
        self.cv.fill_rrect(Rect::new(0.0, 0.0, sw, sh), 0.0, p.scrim);
        let r = Rect::new((sw - w) / 2.0, ((sh - h) / 2.0).max(8.0), w, h);
        self.cv.fill_rrect(r, 28.0, p.card_high);
        r
    }

    fn phones_dialog(&mut self) {
        if !self.ui.phones_open || self.snap.pairing.is_some() {
            return;
        }
        let p = self.pal;
        let rows = self.snap.phones.len().max(1).min(6);
        let r = self.dialog_frame(380.0, 130.0 + rows as f32 * 46.0);
        self.text(self.s.phones_title, r.x + 24.0, r.y + 36.0, 17.0, Weight::Semi, p.on_surface, Align::Left);
        let phones = self.snap.phones.clone();
        if phones.is_empty() {
            self.text(self.s.none_paired, r.x + 24.0, r.y + 84.0, 14.0, Weight::Regular, p.on_surface_variant, Align::Left);
        }
        for (i, (pid, name)) in phones.iter().take(6).enumerate() {
            let row = Rect::new(r.x + 24.0, r.y + 62.0 + i as f32 * 46.0, r.w - 48.0, 40.0);
            let shown = self.cv.fit(name, row.w - 100.0, 14.0, Weight::Regular);
            self.text(&shown, row.x, row.cy(), 14.0, Weight::Regular, p.on_surface, Align::Left);
            let forget = Rect::new(row.right() - 90.0, row.y + 3.0, 90.0, 34.0);
            if self.text_button(&format!("forget{i}"), forget, self.s.forget) {
                self.out.actions.push(Action::Forget(pid.clone()));
            }
        }
        let close = Rect::new(r.right() - 24.0 - 96.0, r.bottom() - 20.0 - 40.0, 96.0, 40.0);
        if self.button("close-phones", close, self.s.close, false) {
            self.ui.phones_open = false;
        }
    }

    fn pairing_dialog(&mut self) {
        let Some((name, code)) = self.snap.pairing.clone() else { return };
        let p = self.pal;
        let r = self.dialog_frame(360.0, 270.0);
        let title = self.cv.fit(&format!("{} {}", self.s.pair_title, name), r.w - 48.0, 17.0, Weight::Semi);
        self.text(&title, r.cx(), r.y + 38.0, 17.0, Weight::Semi, p.on_surface, Align::Center);
        self.text(self.s.pair_ask, r.cx(), r.y + 66.0, 13.5, Weight::Regular, p.on_surface_variant, Align::Center);
        let spaced: String = code.chars().flat_map(|c| [c, ' ']).collect::<String>().trim_end().to_string();
        self.text(&spaced, r.cx(), r.y + 128.0, 40.0, Weight::Semi, p.primary, Align::Center);
        let no = Rect::new(r.cx() - 8.0 - 120.0, r.bottom() - 28.0 - 44.0, 120.0, 44.0);
        let yes = Rect::new(r.cx() + 8.0, no.y, 120.0, 44.0);
        if self.button("pair-no", no, self.s.different, false) {
            self.out.actions.push(Action::Pair(false));
        }
        if self.button("pair-yes", yes, self.s.same, true) {
            self.out.actions.push(Action::Pair(true));
        }
    }
}

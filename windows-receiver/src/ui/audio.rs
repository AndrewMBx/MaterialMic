//! The audio treatment page. Simple: ready-made settings, "my voice", five named sliders and four
//! effects with one slider each. Advanced: a parametric equalizer drawn over the live spectrum
//! (click the graph to make a band), the gate, the compressor and the cleaning strength.

use super::*;
use crate::fx::{self, Band, BandKind, Fx, FxSet, Part, Which};
use crate::spectrum;
use crate::theme::rotate_hue;

/// How wide the equalizer's graph is in octaves: 20 Hz to 20 kHz.
const OCTAVES: f32 = 9.966;
/// The graph shows this many dB up and down.
const GRAPH_DB: f32 = 18.0;
/// The spectrum is drawn between these levels (dB).
const SPEC_TOP: f32 = -10.0;
const SPEC_BOTTOM: f32 = -90.0;
/// Height of a labelled slider (the name and value above, the slider under).
const ROW: f32 = 54.0;

fn push(f: &mut Frame, change: FxSet) {
    // After a change that moves many controls at once, what was held from the mouse is stale.
    if matches!(change, FxSet::Preset(_) | FxSet::Clear | FxSet::Reset | FxSet::EqStandard | FxSet::EqFlat | FxSet::RemoveBand(_) | FxSet::Enabled(_)) {
        f.ui.holds.clear();
    }
    f.out.actions.push(Action::Fx(change));
}

fn hz_text(hz: f32) -> String {
    if hz >= 1000.0 {
        format!("{} kHz", format!("{:.2}", hz / 1000.0).trim_end_matches('0').trim_end_matches('.').replace('.', ","))
    } else {
        format!("{} Hz", hz.round())
    }
}

fn db_text(db: f32) -> String {
    if db.abs() < 0.05 {
        "0 dB".to_string()
    } else {
        format!("{db:+.1} dB").replace('.', ",")
    }
}

fn whole_db(db: f32) -> String {
    format!("{} dB", db.round())
}

fn plus_db(db: f32) -> String {
    format!("+{} dB", db.round())
}

fn ms_text(ms: f32) -> String {
    if ms >= 100.0 {
        format!("{} ms", ms.round())
    } else {
        format!("{} ms", format!("{ms:.1}").replace('.', ","))
    }
}

fn q_text(q: f32) -> String {
    format!("Q {}", format!("{q:.1}").replace('.', ","))
}

fn ratio_text(r: f32) -> String {
    format!("{}:1", format!("{r:.1}").replace('.', ","))
}

/// A level (dB) as a position along `from..to`.
fn along(db: f32, from: f32, to: f32) -> f32 {
    ((db - from) / (to - from)).clamp(0.0, 1.0)
}

/// The height (0 to 1) of a band's response across `t` (0 to 1), for the little pictures.
fn shape(kind: BandKind, t: f32) -> f32 {
    let step = |x: f32| 0.5 + 0.5 * ((x - 0.5) * 9.0).tanh();
    match kind {
        BandKind::Bell => 0.25 + 0.75 * (-((t - 0.5) * 4.2).powi(2)).exp(),
        BandKind::LowShelf => 0.25 + 0.5 * (1.0 - step(t)),
        BandKind::HighShelf => 0.25 + 0.5 * step(t),
        BandKind::HighPass => 0.15 + 0.7 * step(t * 0.85 + 0.05).powf(1.6),
        BandKind::LowPass => 0.15 + 0.7 * (1.0 - step(t * 0.85 + 0.1)).powf(1.6),
        BandKind::Notch => 1.0 - 0.85 * (-((t - 0.5) * 7.0).powi(2)).exp(),
    }
}

/// A round button that takes the shape of the thing it controls: used for the bands' kinds, the
/// tabs and the ready-made settings.
struct Pill {
    rect: Rect,
    /// How selected it looks (0 to 1), animated.
    t: f32,
    clicked: bool,
}

impl Frame<'_> {
    fn pill(&mut self, name: &str, r: Rect, selected: bool, enabled: bool) -> Pill {
        let wid = id(name);
        let p = self.pal;
        let (hover, clicked) = self.click_area(wid, r, enabled);
        let t = self.anim(wid, selected as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let k = 1.0 - 0.05 * press;
        let rect = Rect::new(r.cx() - r.w * k / 2.0, r.cy() - r.h * k / 2.0, r.w * k, r.h * k);
        let round = (rect.h / 2.0).min(30.0);
        let radius = round + (12.0_f32.min(round) - round) * t;
        self.cv.fill_rrect(rect, radius, lerp(p.card_high, p.primary_container, t));
        if hover {
            self.overlay(rect, radius, 14);
        }
        Pill { rect, t, clicked }
    }

    /// The "Presets" button of a part (the equalizer, the gate, the compressor): it shows the
    /// setting in use, and opens a menu with the ready-made ones, the saved ones and "save". Its
    /// right edge is at `right`; returns its left edge.
    fn presets_button(&mut self, part: Part, right: f32, y: f32, fx: &Fx, max_label: f32) -> f32 {
        let t = self.s;
        let (names, key): (Vec<&str>, &str) = match part {
            Part::Eq => (t.eq_presets.to_vec(), "presets-eq"),
            Part::Gate => (t.gate_presets.to_vec(), "presets-gate"),
            Part::Comp => (t.comp_presets.to_vec(), "presets-comp"),
            Part::All => (t.presets.to_vec(), "presets-all"),
        };
        let saved = fx.saved.names(part);
        // A number is the name it got when saved ("My setting 3"); a name of the person's own shows as it is.
        let mine = |n: &str| if n.parse::<u32>().is_ok() { format!("{} {}", t.preset_mine, n) } else { n.to_string() };
        let current = fx.current(part);
        let label = match current {
            Some(Which::Ready(i)) => names[i].to_string(),
            Some(Which::Saved(i)) => mine(&saved[i]),
            None => t.preset_btn.to_string(),
        };
        // The one of the whole treatment sits in the header beside the on/off pill, so it is as big as that one.
        let (hh, fs, pad, chev) = if part == Part::All { (40.0, 13.5, 18.0, 16.0) } else { (28.0, 13.0, 14.0, 14.0) };
        let label = self.cv.fit(&label, max_label, fs, Weight::Semi);
        let w = self.cv.text_width(&label, fs, Weight::Semi) + pad + if part == Part::All { 28.0 } else { 20.0 } + chev;
        let r = Rect::new(right - w, y, w, hh);
        self.ui.preset_at[part as usize] = (r.cx(), r.cy());
        let open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::FxPreset(part));
        let pill = self.pill(key, r, open || current.is_some(), true);
        let fg = self.pill_fg(pill.t);
        self.text(&label, pill.rect.x + pad, pill.rect.cy(), fs, Weight::Semi, fg, Align::Left);
        let turn = self.spring_with(id(key) ^ 2, open as u8 as f32, super::CHEVRON.0, super::CHEVRON.1);
        self.cv.icon_chevron_turn(pill.rect.right() - pad + 2.0 - chev / 2.0, pill.rect.cy(), chev, fg, turn);
        self.tip(id(&format!("{key}-tip")), r, t.tip_presets);
        if pill.clicked {
            let mut items: Vec<(String, String)> = names.iter().enumerate().map(|(i, n)| (n.to_string(), format!("r{i}"))).collect();
            items.extend(saved.iter().enumerate().map(|(i, n)| (mine(n), format!("s{i}"))));
            if saved.len() < fx::MAX_SAVED {
                items.push((t.preset_save.to_string(), "save".to_string()));
            }
            if part == Part::All {
                items.push((t.preset_reset.to_string(), "reset".to_string()));
            }
            let selected = current.map(|w| match w {
                Which::Ready(i) => i,
                Which::Saved(i) => names.len() + i,
            });
            self.open_popup(PopKind::FxPreset(part), r, items, selected);
        }
        r.x
    }

    /// The fill of a vertical meter: `fh` high from the bottom of the track `m`. Its bottom follows
    /// the track's rounded bottom and its top is rounded too, at any height (a low level is a little
    /// rounded cap at the bottom, not a pill floating in the track).
    fn meter_fill(&mut self, m: Rect, fh: f32, color: Color) {
        let r = 14.0_f32.min(m.w / 2.0);
        let top = m.bottom() - fh;
        let rt = r.min(fh / 2.0);
        // How far in from the track's side the fill is at height `y`.
        let inset = |y: f32| {
            let below = (y - (m.bottom() - r)).max(0.0);
            let bottom_in = r - (r * r - below * below).max(0.0).sqrt();
            let above = (top + rt - y).max(0.0);
            let top_in = rt - (rt * rt - above * above).max(0.0).sqrt();
            bottom_in.max(top_in)
        };
        let mut ys: Vec<f32> = Vec::new();
        for k in 0..=10 {
            ys.push(top + rt * k as f32 / 10.0);
            ys.push(m.bottom() - r + r * k as f32 / 10.0);
        }
        ys.push(top);
        ys.push(m.bottom());
        ys.retain(|y| *y >= top - 0.01 && *y <= m.bottom() + 0.01);
        ys.sort_by(|a, b| a.partial_cmp(b).unwrap());
        ys.dedup_by(|a, b| (*a - *b).abs() < 0.05);
        let mut pts: Vec<(f32, f32)> = ys.iter().map(|y| (m.x + inset(*y), *y)).collect();
        pts.extend(ys.iter().rev().map(|y| (m.right() - inset(*y), *y)));
        self.cv.fill_poly(&pts, color);
    }

    fn pill_fg(&self, t: f32) -> Color {
        lerp(self.pal.on_surface_variant, self.pal.on_primary_container, t)
    }

    /// A round on/off button with only a picture. Returns the new value when clicked.
    fn chip(&mut self, name: &str, r: Rect, icon: TileIcon, on: bool, enabled: bool) -> Option<bool> {
        let wid = id(name);
        let p = self.pal;
        let on = self.held(wid, on as u8 as f32) > 0.5;
        let (hover, clicked) = self.click_area(wid, r, enabled);
        let shape = self.spring_with(wid ^ 3, on as u8 as f32, 330.0, 0.6);
        let color = self.anim(wid ^ 4, on as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let k = 1.0 - 0.06 * press;
        let rr = Rect::new(r.cx() - r.w * k / 2.0, r.cy() - r.h * k / 2.0, r.w * k, r.h * k);
        let radius = rr.h / 2.0 + (13.0 - rr.h / 2.0) * shape;
        self.cv.fill_rrect(rr, radius.max(6.0), lerp(p.card_high, p.primary_container, color));
        if hover {
            self.overlay(rr, radius.max(6.0), 14);
        }
        let fg = lerp(p.on_surface_variant, p.on_primary_container, color);
        let hov = self.anim(wid ^ 5, hover as u8 as f32);
        self.tile_icon(icon, rr.cx(), rr.cy(), 22.0 * (0.92 + 0.08 * shape) * (1.0 + 0.1 * hov), fg, color);
        if clicked {
            self.hold(wid, (!on) as u8 as f32);
            return Some(!on);
        }
        None
    }

    pub(super) fn audio_page(&mut self, content: Rect) {
        let t = self.s;
        let fx = self.snap.prefs.fx.clone();
        // Ctrl+Z takes back the last change to the treatment; Ctrl+Shift+Z (or Ctrl+Y) puts it back.
        if (self.input.undo || self.input.redo) && !self.modal && self.ui.popup.is_none() {
            self.ui.holds.clear();
            self.out.actions.push(if self.input.undo { Action::FxUndo } else { Action::FxRedo });
        }
        // The mode is read first: a click on the switch changes it for the next picture, so the
        // change can fade from one screen to the other.
        let advanced = self.ui.adv_shown;
        let head = Rect::new(content.x, content.y, content.w, 40.0);
        // Back to the main window.
        let back = Rect::new(head.x, head.y, 40.0, 40.0);
        if self.icon_button("fx-back", back, Canvas::icon_back) {
            if advanced {
                self.ui.adv_shown = false;
            } else {
                self.ui.page = 0;
            }
        }
        self.tip(id("fx-back"), back, t.tip_back);
        // The page has no modes: the main screen has what most people want, and an arrow beside each
        // setting opens the page with more of it (the way back goes to the main screen of the treatment).
        self.text(t.audio_title, back.right() + 14.0, head.cy(), 17.0, Weight::Semi, self.pal.on_surface, Align::Left);
        // On the right: the treatment as a whole (on or off, the settings are kept), and the
        // settings of the whole treatment (ready-made, saved, and back to the default).
        let on_now = self.held(id("fx-power"), fx.active() as u8 as f32) > 0.5;
        let label = if on_now { t.fx_on } else { t.fx_off };
        let lw = self.cv.text_width(label, 13.5, Weight::Semi).max(self.cv.text_width(t.fx_on, 13.5, Weight::Semi));
        let power = Rect::new(head.right() - (lw + 56.0), head.y, lw + 56.0, 40.0);
        let pill = self.pill("fx-power", power, on_now, true);
        let fg = self.pill_fg(pill.t);
        let start = pill.rect.cx() - (18.0 + 8.0 + self.cv.text_width(label, 13.5, Weight::Semi)) / 2.0;
        self.cv.icon_power(start + 9.0, pill.rect.cy(), 18.0, fg);
        self.text(label, start + 26.0, pill.rect.cy(), 13.5, Weight::Semi, fg, Align::Left);
        self.tip(id("fx-power-tip"), power, t.tip_fx_on);
        if pill.clicked {
            push(self, FxSet::Enabled(!on_now));
            self.hold(id("fx-power"), (!on_now) as u8 as f32);
        }
        self.presets_button(Part::All, power.x - 10.0, head.y, &fx, 110.0);
        let body = Rect::new(content.x, head.bottom() + 12.0, content.w, content.bottom() - head.bottom() - 12.0);
        self.ui.spectrum_wanted = false;
        self.ui.live_wanted = false;
        // Turned off, the page is dimmed: what is set is kept, but not heard.
        let before = self.cv.alpha();
        if !fx.enabled {
            self.cv.set_alpha(before * 0.55);
        }
        if advanced {
            self.audio_advanced(body, &fx);
        } else {
            self.audio_simple(body, &fx);
        }
        self.cv.set_alpha(before);
    }

    // ----- simple ------------------------------------------------------------------------------

    /// A name followed by a round button with an arrow: it opens the page with more settings (the button and the
    /// name are one target). Returns true when clicked.
    fn more_link(&mut self, name: &str, x: f32, cy: f32, label: &str, size: f32, color: Color) -> bool {
        let p = self.pal;
        let wid = id(name);
        let w = self.cv.text_width(label, size, Weight::Semi);
        let r = Rect::new(x - 6.0, cy - 15.0, w + 8.0 + 26.0 + 10.0, 30.0);
        let (hover, clicked) = self.click_area(wid, r, true);
        let glow = self.anim(wid ^ 2, hover as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let d = 26.0 * (1.0 - 0.12 * press);
        let (bx, by) = (x + w + 8.0 + 13.0, cy);
        self.cv.fill_circle(bx, by, d / 2.0, lerp(p.secondary_container, p.primary, glow));
        self.cv.icon_chevron(bx + 1.0 + 2.0 * glow, by, 14.0, lerp(p.on_secondary_container, p.on_primary, glow));
        self.text(label, x, cy, size, Weight::Semi, lerp(color, p.primary, 0.7 * glow), Align::Left);
        self.tip(wid ^ 0x51, r, self.s.more_settings);
        clicked
    }

    /// Opens the page with more settings: 0 equalizer, 1 gate, 2 leveling, 3 noise removal.
    fn open_detail(&mut self, tab: u8) {
        self.ui.audio_tab = tab;
        self.ui.adv_shown = true;
    }

    fn audio_simple(&mut self, body: Rect, fx: &Fx) {
        let t = self.s;
        let p = self.pal;
        // --- the ready-made settings and the voice match: a row of chips
        let gap = 8.0;
        let ph = 44.0;
        let icons = [TileIcon::Sparkle, TileIcon::Mic, TileIcon::Headphones, TileIcon::Gain, TileIcon::Magic];
        let left_ms = self.snap.stats.calib_left_ms;
        let busy = left_ms > 0;
        let connected = self.snap.phone.is_some();
        let mut items: Vec<(bool, bool, String, String)> = Vec::new();
        for i in 0..5usize {
            items.push(if i < 4 {
                let mut probe = fx.clone();
                probe.apply(FxSet::Preset(i as u8));
                (probe == *fx, true, t.presets[i].to_string(), t.preset_tips[i].to_string())
            } else if busy {
                (true, false, format!("{} {}", t.voice_speak, (left_ms as f32 / 1000.0).ceil()), t.voice_hint.to_string())
            } else {
                (false, connected, t.my_voice.to_string(), if connected { t.voice_hint } else { t.voice_need_phone }.to_string())
            });
        }
        // Each chip is as wide as its icon and name; when they do not all fit, they shrink together.
        let room = body.w - gap * 4.0;
        let mut natural: Vec<f32> = items.iter().map(|it| 14.0 + 20.0 + 8.0 + self.cv.text_width(&it.2, 13.0, Weight::Semi) + 18.0).collect();
        // When even the names alone are too wide with their icons, the icons go and the names stay whole.
        let icons_shown = natural.iter().sum::<f32>() <= room;
        if !icons_shown {
            natural = items.iter().map(|it| 18.0 + self.cv.text_width(&it.2, 13.0, Weight::Semi) + 18.0).collect();
        }
        let k = (room / natural.iter().sum::<f32>()).min(1.0);
        let mut x = body.x;
        for (i, (selected, enabled, label, tip)) in items.into_iter().enumerate() {
            let w = if k < 1.0 { natural[i] * k } else { natural[i] + (room - natural.iter().sum::<f32>()) / 5.0 };
            let r = Rect::new(x, body.y, w, ph);
            x += w + gap;
            let pill = self.pill(&format!("fx-auto{i}"), r, selected, enabled);
            let fg = self.pill_fg(pill.t);
            let fg = if enabled || busy { fg } else { with_alpha(fg, 110) };
            if icons_shown {
                self.tile_icon(icons[i], r.x + 14.0 + 10.0, r.cy(), 20.0, fg, pill.t);
                let text = self.cv.fit(&label, w - 14.0 - 20.0 - 8.0 - 12.0, 13.0, Weight::Semi);
                self.text(&text, r.x + 14.0 + 28.0, r.cy(), 13.0, Weight::Semi, fg, Align::Left);
            } else {
                let text = self.cv.fit(&label, w - 12.0, 13.0, Weight::Semi);
                self.text(&text, r.cx(), r.cy(), 13.0, Weight::Semi, fg, Align::Center);
            }
            self.tip(id(&format!("fx-auto-tip{i}")), r, &tip);
            if pill.clicked && enabled {
                if i < 4 {
                    // Clicking the chosen one takes it back.
                    push(self, if selected { FxSet::Clear } else { FxSet::Preset(i as u8) });
                } else if !busy {
                    self.out.actions.push(Action::VoiceCalibrate);
                }
            }
        }

        // --- two cards: the equalizer and the effects
        let top = body.y + ph + 12.0;
        let h = (body.bottom() - top).max(0.0);
        // The equalizer is wider than the effects when there is room: a curve wants to be wider than it is tall.
        let share = if body.w >= 660.0 { 0.54 } else { 0.5 };
        let left_w = ((body.w - 12.0) * share).round();
        let eq_card = Rect::new(body.x, top, left_w, h);
        let fx_card = Rect::new(body.x + left_w + 12.0, top, body.w - left_w - 12.0, h);
        self.card(eq_card);
        let fx_area = fx_card;

        // The equalizer: five sliders with names, or the graph (the same bands, seen as a curve).
        if self.more_link("eq-more", eq_card.x + 20.0, eq_card.y + 28.0, t.eq_title, 15.0, p.on_surface) {
            self.open_detail(0);
        }
        let standard = fx.is_standard_layout();
        let seg = Rect::new(eq_card.right() - 16.0 - 104.0, eq_card.y + 12.0, 104.0, 32.0);
        if let Some(i) = self.segmented("eq-view", seg, t.eq_view, self.ui.eq_graph_view as usize, true) {
            self.ui.eq_graph_view = i == 1;
        }
        if self.ui.eq_graph_view {
            // Wider than tall (about 1.4 to 1): a taller graph stretches the curve up and down. What is left over is
            // shared above and below it.
            let (gx, gw) = (eq_card.x + 38.0, eq_card.w - 38.0 - 18.0);
            let avail = (eq_card.h - 62.0 - 34.0).max(40.0);
            let gh = avail.min((gw / 1.4).floor()).max(40.0);
            let g = Rect::new(gx, eq_card.y + 62.0 + ((avail - gh) / 2.0).floor(), gw, gh);
            self.eq_graph(g, fx);
            self.tip(id("eq-graph-tip"), Rect::new(g.x, g.y - 6.0, g.w, 6.0), t.eq_hint);
        } else if standard {
            let flat = Rect::new(seg.x - 6.0 - 56.0, eq_card.y + 12.0, 56.0, 32.0);
            if fx.bands.iter().any(|b| b.gain.abs() > 0.05) && self.text_button("eq-flat", flat, t.eq_flat) {
                push(self, FxSet::EqFlat);
            }
            let col_w = (eq_card.w - 16.0) / 5.0;
            let (y0, y1) = (eq_card.y + 74.0, eq_card.bottom() - 40.0);
            for i in 0..5 {
                let cx = eq_card.x + 8.0 + col_w * (i as f32 + 0.5);
                let slider = Rect::new(cx - 15.0, y0, 30.0, (y1 - y0).max(40.0));
                if let Some(v) = self.vslider(&format!("eq-{i}"), slider, fx.bands[i].gain, -12.0, 12.0) {
                    push(self, FxSet::Eq(i, v));
                }
                let shown = self.held(id(&format!("eq-{i}")), fx.bands[i].gain);
                let lit = shown.abs() >= 0.05;
                let value = if lit { format!("{shown:+.1}").replace('.', ",") } else { "0".to_string() };
                self.text(&value, cx, y0 - 14.0, 12.5, Weight::Semi, if lit { p.primary } else { p.on_surface_variant }, Align::Center);
                let name = self.cv.fit(t.eq_names[i], col_w - 4.0, 12.5, Weight::Regular);
                self.text(&name, cx, slider.bottom() + 20.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Center);
                self.tip(id(&format!("eq-tip{i}")), Rect::new(cx - col_w / 2.0, y0 - 24.0, col_w, slider.h + 48.0), &hz_text(fx::EQ_HZ[i]));
            }
        } else {
            // The bands were made in the advanced page: these sliders no longer match them.
            let lines = self.cv.wrap(t.eq_custom, eq_card.w - 40.0, 13.0, Weight::Regular);
            for (k, line) in lines.iter().enumerate() {
                self.text(line, eq_card.x + 20.0, eq_card.y + 76.0 + 19.0 * k as f32, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
            }
            let back = Rect::new(eq_card.x + 20.0, eq_card.y + 92.0 + 19.0 * lines.len() as f32, 110.0, 38.0);
            if self.button("eq-standard", back, t.band_default, false) {
                push(self, FxSet::EqStandard);
            }
        }

        // The effects: four tiles, each with its own color and its own shape.
        let gap = 12.0;
        let tw = ((fx_area.w - gap) / 2.0).floor();
        let th = ((fx_area.h - gap) / 2.0).floor();
        for i in 0..4usize {
            let tile = Rect::new(fx_area.x + (i % 2) as f32 * (tw + gap), fx_area.y + (i / 2) as f32 * (th + gap), tw, th);
            self.fx_tile(i, tile, fx);
        }
    }

    /// The colors of one effect: strong, light (the tile), the text on the strong one and the text on the light one.
    /// They are the person's accent color with its hue turned, so they follow it (Material You): the
    /// noise cleaning keeps the accent itself, the others are near it on the color wheel (so they look like
    /// its relatives, not like strangers).
    fn fx_accent(&self, i: usize) -> (Color, Color, Color, Color) {
        let p = self.pal;
        let mut turn = [-28.0, 40.0, 14.0, 0.0][i.min(3)];
        // A yellow-olive tile looks muddy next to most accents: when a turn lands there it goes the other way round.
        let (hue, _) = crate::theme::hue_chroma([p.primary[0], p.primary[1], p.primary[2]]);
        if (50.0..=115.0).contains(&(hue + turn).rem_euclid(360.0)) {
            turn = -turn * 1.8;
        }
        (
            rotate_hue(p.primary, turn),
            rotate_hue(p.primary_container, turn),
            rotate_hue(p.on_primary, turn),
            rotate_hue(p.on_primary_container, turn),
        )
    }

    /// One effect as a tile: a round button that turns it on, an arrow to its page, the value in
    /// big numbers, the name and a slider. The color and the corners are the effect's own.
    fn fx_tile(&mut self, i: usize, r: Rect, fx: &Fx) {
        let t = self.s;
        let saved = self.pal;
        let (solid, light, on_solid, text) = self.fx_accent(i);
        let (icon, label, tip, on, toggles) = match i {
            0 => (TileIcon::HighPass, t.fx_highpass, t.hp_hint, fx.high_pass, true),
            1 => (TileIcon::Gate, t.fx_gate, t.gate_hint, fx.gate_on, true),
            2 => (TileIcon::Compress, t.fx_comp, t.comp_hint, fx.comp_on, true),
            _ => {
                // The suppressor is the phone's own switch (it is kept and sent when a phone connects).
                let noise = match &self.snap.phone {
                    Some(ph) => ph.noise,
                    None => self.snap.prefs.send.get("noise").copied().unwrap_or(false),
                };
                (TileIcon::Sparkle, t.fx_strength, t.fx_strength_hint, noise, true)
            }
        };
        let wid = id(&format!("fx-chip{i}"));
        let held_on = if toggles { self.held(wid, on as u8 as f32) > 0.5 } else { true };
        let k = self.anim(wid ^ 0x77, held_on as u8 as f32);
        // The whole tile turns the effect on and off (the slider and the arrow on it do their own).
        let body = id(&format!("fx-body{i}"));
        let hov = self.hover(r);
        if toggles && hov {
            self.out.hand = true;
            self.out.hot = body;
            if self.input.pressed {
                self.ui.active = Some(body);
            }
        }
        let body_clicked = toggles && hov && self.input.released && self.active_start == Some(body);
        let down = toggles && hov && self.pressed(body);
        // The shape: opposite corners are round and the other two tighter, the pairs swap from tile to
        // tile. With the pointer over it the corners spring over to the other pair; pressed, it
        // squeezes in and all its corners settle in between.
        let base = if (i % 2 + i / 2) % 2 == 0 { [40.0, 16.0, 40.0, 16.0] } else { [16.0, 40.0, 16.0, 40.0] };
        let flip = self.spring_with(wid ^ 0x31, hov as u8 as f32, 260.0, 0.5);
        let press = self.anim(wid ^ 0x32, down as u8 as f32);
        let max_r = (r.w.min(r.h) / 2.0).floor();
        let mut radii = [0.0; 4];
        for c in 0..4 {
            let to = base[(c + 1) % 4];
            let v = base[c] + (to - base[c]) * flip;
            radii[c] = (v + (26.0 - v) * 0.7 * press).clamp(8.0, max_r);
        }
        let sq = 1.0 - 0.045 * press;
        let shape = Rect::new(r.cx() - r.w * sq / 2.0, r.cy() - r.h * sq / 2.0, r.w * sq, r.h * sq);
        let fill = lerp(lerp(saved.card, light, 0.55), light, k);
        self.cv.fill_rrect4(shape, radii, lerp(fill, solid, 0.07 * flip.clamp(0.0, 1.0)));

        // The button, the slider and the arrow take the effect's colors.
        self.pal.primary = solid;
        self.pal.on_primary = on_solid;
        self.pal.secondary_container = lerp(light, solid, 0.3);
        self.pal.primary_container = solid;
        self.pal.on_primary_container = on_solid;
        // The button when the effect is off is a tint of the tile's own color, not a gray.
        self.pal.card_high = lerp(light, solid, 0.22);
        self.pal.on_surface_variant = lerp(saved.on_surface_variant, solid, 0.6);
        let chip = Rect::new(r.x + 14.0, r.y + 14.0, 40.0, 40.0);
        if let Some(v) = self.chip(&format!("fx-chip{i}"), chip, icon, on, toggles) {
            self.fx_tile_set(i, v);
        }
        if body_clicked {
            let v = !held_on;
            self.hold(wid, v as u8 as f32);
            self.fx_tile_set(i, v);
        }
        if i > 0 && self.round_arrow(&format!("fx-more{i}"), r.right() - 14.0 - 15.0, chip.cy(), solid, light, on_solid) {
            self.open_detail(i as u8);
        }

        // From the bottom: the slider, the name, the value.
        let sl = Rect::new(r.x + 16.0, r.bottom() - 26.0 - 11.0, r.w - 32.0, 22.0);
        let name_y = sl.cy() - 36.0;
        let value_y = name_y - 26.0;
        let before = self.cv.alpha();
        if !held_on {
            self.cv.set_alpha(before * 0.7);
        }
        let shown = match i {
            0 => {
                if let Some(v) = self.slider("fx-hp-hz", sl, fx.high_pass_hz - 40.0, 260.0, true) {
                    push(self, FxSet::HighPassHz(v + 40.0));
                }
                hz_text((self.held(id("fx-hp-hz"), fx.high_pass_hz - 40.0) + 40.0).round())
            }
            1 if fx.gate_auto => {
                if let Some(v) = self.slider("fx-gate-margin", sl, fx.gate_margin_db - 3.0, 21.0, true) {
                    push(self, FxSet::GateMargin(v + 3.0));
                }
                t.val_auto.to_string()
            }
            1 => {
                if let Some(v) = self.slider("fx-gate-db", sl, fx.gate_db + 80.0, 70.0, true) {
                    push(self, FxSet::GateDb(v - 80.0));
                }
                whole_db(self.held(id("fx-gate-db"), fx.gate_db + 80.0) - 80.0)
            }
            2 => {
                if let Some(v) = self.slider("fx-comp-amount", sl, fx.comp_amount(), 1.0, true) {
                    push(self, FxSet::CompAmount(v));
                }
                format!("{}%", (self.held(id("fx-comp-amount"), fx.comp_amount()) * 100.0).round())
            }
            _ => {
                if let Some(v) = self.slider("fx-strength", sl, fx.strength, 1.0, true) {
                    push(self, FxSet::Strength(v));
                }
                format!("{}%", (self.held(id("fx-strength"), fx.strength) * 100.0).round())
            }
        };
        let value = self.cv.fit(&shown, r.w - 28.0, 26.0, Weight::Semi);
        self.text(&value, r.x + 16.0, value_y, 26.0, Weight::Semi, lerp(lerp(saved.on_surface_variant, text, 0.5), text, k), Align::Left);
        self.cv.set_alpha(before);
        let name = self.cv.fit(label, r.w - 32.0, 13.0, Weight::Semi);
        self.text(&name, r.x + 16.0, name_y, 13.0, Weight::Semi, saved.on_surface, Align::Left);
        self.tip(id(&format!("fx-row-tip{i}")), Rect::new(r.x + 8.0, value_y - 16.0, r.w - 16.0, 58.0), tip);
        self.pal = saved;
    }

    /// Turns the effect of tile `i` on or off.
    fn fx_tile_set(&mut self, i: usize, v: bool) {
        match i {
            0 => push(self, FxSet::HighPass(v)),
            1 => push(self, FxSet::GateOn(v)),
            2 => push(self, FxSet::CompOn(v)),
            _ => self.out.actions.push(crate::app::Action::Noise(v)),
        }
    }

    /// A small round button with an arrow: it fills with the effect's color when the pointer is on it.
    fn round_arrow(&mut self, name: &str, cx: f32, cy: f32, solid: Color, light: Color, on_solid: Color) -> bool {
        let wid = id(name);
        let r = Rect::new(cx - 17.0, cy - 17.0, 34.0, 34.0);
        let (hover, clicked) = self.click_area(wid, r, true);
        let glow = self.anim(wid ^ 2, hover as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let d = 30.0 * (1.0 - 0.12 * press);
        self.cv.fill_circle(cx, cy, d / 2.0, lerp(with_alpha(solid, 56), solid, glow));
        let _ = light;
        self.cv.icon_chevron(cx + 1.0 + 2.0 * glow, cy, 16.0, lerp(solid, on_solid, glow));
        self.tip(wid ^ 0x51, r, self.s.more_settings);
        clicked
    }

    /// The volume of the sound as it goes into the treatment, in dB.
    fn level_db(&self) -> f32 {
        self.ui.lvl_shown
    }

    /// The volume now as it is measured, without any gliding.
    fn level_db_raw(&self) -> f32 {
        let peak = if self.snap.input_peak > 0.0 {
            self.snap.input_peak
        } else {
            // Only the rounded levels are known (square roots of the amplitude, 0 to 64).
            (self.snap.levels[2] as f32 / 64.0).powi(2)
        };
        if peak < 3e-5 {
            -90.0
        } else {
            20.0 * peak.log10()
        }
    }

    /// Makes the meter and the spectrum glide toward the latest measurements, a little at every
    /// frame: they are measured about 50 times a second, in steps, and a picture that only jumped
    /// from one to the next would stutter. Up is fast, down is slow, like a meter. The window is
    /// asked for 60 frames a second while this is on screen (`FrameOut::live`).
    fn follow_sound(&mut self) {
        self.ui.live_wanted = true;
        self.out.live = true;
        let dt = self.input.dt;
        let glide = |tau: f32| 1.0 - (-dt / tau).exp();
        let target = self.level_db_raw();
        let shown = self.ui.lvl_shown;
        self.ui.lvl_shown = if dt <= 0.0 {
            // A frame that does not draw: nothing glides (but the first picture starts right).
            if shown <= -89.9 { target } else { shown }
        } else if target > shown {
            shown + (target - shown) * glide(0.02)
        } else {
            shown + (target - shown) * glide(0.18)
        };
        if self.snap.spectrum.len() == spectrum::BINS {
            let bars: Vec<f32> = self.snap.spectrum.iter().map(|b| spectrum::byte_to_db(*b)).collect();
            let up = glide(0.03);
            let down = glide(0.14);
            if self.ui.spec_shown.len() != bars.len() {
                self.ui.spec_shown = bars;
            } else if dt > 0.0 {
                for (s, t) in self.ui.spec_shown.iter_mut().zip(&bars) {
                    *s += (t - *s) * if t > s { up } else { down };
                }
            }
        }
    }

    // ----- advanced ----------------------------------------------------------------------------

    fn audio_advanced(&mut self, body: Rect, fx: &Fx) {
        let t = self.s;
        let names = [t.eq_title, t.tab_gate, t.tab_comp, t.tab_suppressor];
        let icons = [TileIcon::Equalizer, TileIcon::Gate, TileIcon::Compress, TileIcon::Sparkle];
        let gap = 8.0;
        let tab = self.ui.audio_tab;
        let each = ((body.w - 3.0 * gap) / 4.0).min(190.0);
        let mut x = body.x;
        for i in 0..4usize {
            let r = Rect::new(x, body.y, each, 36.0);
            let selected = self.ui.audio_tab == i as u8;
            let pill = self.pill(&format!("fx-tab{i}"), r, selected, true);
            let fg = self.pill_fg(pill.t);
            let label = self.cv.fit(names[i], each - 56.0, 13.5, Weight::Semi);
            let tw = self.cv.text_width(&label, 13.5, Weight::Semi);
            let start = pill.rect.cx() - (20.0 + 8.0 + tw) / 2.0;
            self.tile_icon(icons[i], start + 10.0, pill.rect.cy(), 20.0, fg, pill.t);
            self.text(&label, start + 28.0, pill.rect.cy(), 13.5, Weight::Semi, fg, Align::Left);
            if pill.clicked {
                self.ui.audio_tab = i as u8;
            }
            x += each + gap;
        }
        let panel = Rect::new(body.x, body.y + 36.0 + 10.0, body.w, (body.bottom() - body.y - 36.0 - 10.0).max(0.0));
        if tab < 3 {
            self.follow_sound();
        }
        match tab {
            0 => self.eq_tab(panel, fx),
            1 => self.gate_tab(panel, fx),
            2 => self.comp_tab(panel, fx),
            _ => self.cleaning_tab(panel, fx),
        }
    }

    /// A setting with its name and value above a slider. `log` spreads it by ratio instead of by
    /// amount (frequencies and times); `invert` puts the larger values on the left.
    #[allow(clippy::too_many_arguments)]
    fn param(&mut self, name: &str, r: Rect, label: &str, tip: &str, value: f32, range: (f32, f32), log: bool, invert: bool, text: fn(f32) -> String, enabled: bool) -> Option<f32> {
        let p = self.pal;
        let a = self.dim(enabled);
        let (min, max) = range;
        let to_t = move |v: f32| {
            let t = if log { (v / min).ln() / (max / min).ln() } else { (v - min) / (max - min) };
            let t = t.clamp(0.0, 1.0);
            if invert {
                1.0 - t
            } else {
                t
            }
        };
        let from_t = move |t: f32| {
            let t = if invert { 1.0 - t } else { t }.clamp(0.0, 1.0);
            if log {
                min * (max / min).powf(t)
            } else {
                min + t * (max - min)
            }
        };
        // A cell taller than the control keeps it together in the middle.
        let r = Rect::new(r.x, r.y + ((r.h - ROW) / 2.0).max(0.0), r.w, ROW);
        let sl = Rect::new(r.x + 2.0, r.y + 25.0, r.w - 4.0, 22.0);
        let changed = self.slider(name, sl, to_t(value), 1.0, enabled).map(from_t);
        let shown = from_t(self.held(id(name), to_t(value)));
        let value_text = text(shown);
        let value_w = self.cv.text_width(&value_text, 13.0, Weight::Semi);
        let label = self.cv.fit(label, r.w - value_w - 14.0, 13.0, Weight::Regular);
        self.text(&label, r.x + 2.0, r.y + 8.0, 13.0, Weight::Regular, with_alpha(p.on_surface, a), Align::Left);
        self.text(&value_text, r.right() - 2.0, r.y + 8.0, 13.0, Weight::Semi, with_alpha(p.primary, a), Align::Right);
        self.tip(id(name) ^ 0x51, Rect::new(r.x, r.y - 2.0, r.w, 20.0), tip);
        changed
    }

    /// The title of a tab's card: a round picture, the name, and a switch.
    fn card_title(&mut self, card: Rect, icon: TileIcon, title: &str, hint: &str, switch: (&str, bool)) -> f32 {
        let p = self.pal;
        let pad = 18.0;
        let ic = Rect::new(card.x + pad, card.y + 14.0, 36.0, 36.0);
        self.cv.fill_rrect(ic, 13.0, p.primary_container);
        self.tile_icon(icon, ic.cx(), ic.cy(), 20.0, p.on_primary_container, 1.0);
        self.text(title, ic.right() + 12.0, ic.cy(), 15.0, Weight::Semi, p.on_surface, Align::Left);
        if let Some(v) = self.switch_row(switch.0, Rect::new(card.right() - pad - 52.0, ic.cy() - 16.0, 52.0, 32.0), "", switch.1, true) {
            self.out.actions.push(Action::Fx(match switch.0 {
                "gate-on" => FxSet::GateOn(v),
                _ => FxSet::CompOn(v),
            }));
        }
        let lines = self.cv.wrap(hint, card.w - 2.0 * pad, 12.5, Weight::Regular);
        let mut y = ic.bottom() + 12.0;
        for line in lines.iter().take(2) {
            self.text(line, card.x + pad, y + 6.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);
            y += 17.0;
        }
        y + 6.0
    }

    // ----- the equalizer -----------------------------------------------------------------------

    /// The graph of the equalizer: grid, the spectrum of the sound, the curve, and the points that make,
    /// move and remove bands. Returns the bands as they are shown now (what the mouse has just set wins).
    fn eq_graph(&mut self, g: Rect, fx: &Fx) -> Vec<Band> {
        let t = self.s;
        let p = self.pal;
        self.ui.spectrum_wanted = true;
        self.ui.eq_sel = self.ui.eq_sel.min((fx.bands.len() + self.ui.eq_pending.is_some() as usize).saturating_sub(1));
        let fx_of = |hz: f32| g.x + (hz / 20.0).ln() / std::f32::consts::LN_2 / OCTAVES * g.w;
        let fy_of = |db: f32| g.cy() - db / GRAPH_DB * g.h / 2.0;
        let hz_of = |x: f32| 20.0 * 2f32.powf(((x - g.x) / g.w).clamp(0.0, 1.0) * OCTAVES);
        let db_of = |y: f32| ((g.cy() - y) / (g.h / 2.0) * GRAPH_DB).clamp(-GRAPH_DB, GRAPH_DB);

        // The bands as shown now (what the mouse has just set wins over what the store says).
        let mut bands: Vec<Band> = fx
            .bands
            .iter()
            .enumerate()
            .map(|(i, b)| Band {
                hz: self.held(id(&format!("bhz{i}")), b.hz),
                gain: self.held(id(&format!("bgain{i}")), b.gain),
                q: self.held(id(&format!("bq{i}")), b.q),
                ..*b
            })
            .collect();
        // A band that was just made by pressing the graph is drawn (and dragged) before the store has it.
        if let Some((i, nb)) = self.ui.eq_pending {
            if fx.bands.len() > i || self.input.now_ms > self.ui.eq_wait_until + 1500 {
                self.ui.eq_pending = None;
            } else if bands.len() == i {
                bands.push(Band {
                    hz: self.held(id(&format!("bhz{i}")), nb.hz),
                    gain: self.held(id(&format!("bgain{i}")), nb.gain),
                    q: self.held(id(&format!("bq{i}")), nb.q),
                    ..nb
                });
            }
        }
        if self.ui.eq_sel >= bands.len() && self.input.now_ms >= self.ui.eq_wait_until {
            self.ui.eq_sel = 0;
        }

        // The grid.
        let grid = with_alpha(p.outline, 60);
        for hz in [20.0f32, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0] {
            let x = fx_of(hz);
            self.cv.line(x, g.y, x, g.bottom(), 1.0, grid);
            let label = if hz >= 1000.0 { format!("{}k", hz / 1000.0) } else { format!("{hz}") };
            // A narrow graph names only some of them.
            if g.w >= 420.0 || [100.0f32, 1000.0, 10000.0].contains(&hz) {
                self.text(&label, x, g.bottom() + 16.0, 11.5, Weight::Regular, p.on_surface_variant, Align::Center);
            }
        }
        for db in [-12.0f32, -6.0, 0.0, 6.0, 12.0] {
            let y = fy_of(db);
            self.cv.line(g.x, y, g.right(), y, if db == 0.0 { 1.6 } else { 1.0 }, if db == 0.0 { with_alpha(p.outline, 140) } else { grid });
            self.text(&format!("{db:+}").replace("+0", "0"), g.x - 8.0, y, 11.5, Weight::Regular, p.on_surface_variant, Align::Right);
        }

        // The spectrum of the sound, behind the curve.
        let bars = self.ui.spec_shown.clone();
        if bars.len() == spectrum::BINS {
            // A little smoothing across neighbours, then a smooth line through the points (the
            // low bars come from fewer measurements and would look like steps).
            let n = bars.len();
            let blur: Vec<f32> = (0..n).map(|i| (bars[i.saturating_sub(1)] + 2.0 * bars[i] + bars[(i + 1).min(n - 1)]) / 4.0).collect();
            let ys: Vec<f32> = blur.iter().map(|db| g.bottom() - along(*db, SPEC_BOTTOM, SPEC_TOP) * g.h).collect();
            let xs: Vec<f32> = (0..n).map(|i| fx_of(spectrum::bin_hz(i))).collect();
            let mut line: Vec<(f32, f32)> = Vec::with_capacity(n * 3);
            for i in 0..n - 1 {
                let (y0, y1, y2, y3) = (ys[i.saturating_sub(1)], ys[i], ys[i + 1], ys[(i + 2).min(n - 1)]);
                for k in 0..3 {
                    let u = k as f32 / 3.0;
                    let y = 0.5 * (2.0 * y1 + (y2 - y0) * u + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * u * u + (3.0 * y1 - y0 - 3.0 * y2 + y3) * u * u * u);
                    line.push((xs[i] + (xs[i + 1] - xs[i]) * u, y.clamp(g.y, g.bottom())));
                }
            }
            line.push((xs[n - 1], ys[n - 1]));
            let mut area = Vec::with_capacity(line.len() + 2);
            area.push((line[0].0, g.bottom()));
            area.extend_from_slice(&line);
            area.push((line[line.len() - 1].0, g.bottom()));
            // Neutral, so it does not get mixed up with the equalizer's own (colored) curve.
            self.cv.fill_poly(&area, with_alpha(p.on_surface_variant, 40));
            self.cv.stroke_poly(&line, 1.4, with_alpha(p.on_surface_variant, 150));
        }

        // The curve the bands make; the rumble filter is drawn apart (dashed), so a flat equalizer looks flat.
        let shown = Fx { bands: bands.clone(), high_pass: false, ..fx.clone() };
        let steps = 140;
        let mut curve: Vec<(f32, f32)> = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let hz = 20.0 * 1000f32.powf(k as f32 / steps as f32);
            curve.push((fx_of(hz), fy_of(fx::curve_db(&shown, hz).clamp(-GRAPH_DB, GRAPH_DB))));
        }
        let mut area = curve.clone();
        area.push((g.right(), fy_of(0.0)));
        area.push((g.x, fy_of(0.0)));
        self.cv.fill_poly(&area, with_alpha(p.primary, 26));
        if fx.high_pass {
            let rumble = Fx { eq_on: false, high_pass: true, ..fx.clone() };
            let pts: Vec<(f32, f32, f32)> = (0..=steps)
                .map(|k| {
                    let hz = 20.0 * 1000f32.powf(k as f32 / steps as f32);
                    let db = fx::curve_db(&rumble, hz).clamp(-GRAPH_DB, GRAPH_DB);
                    (fx_of(hz), fy_of(db), db)
                })
                .collect();
            let color = with_alpha(p.on_surface_variant, 200);
            // Dashes: two steps drawn, two skipped; nothing where it does not change the sound.
            for (i, w) in pts.windows(2).enumerate() {
                if (i / 2) % 2 == 0 && w[0].2 < -0.25 {
                    self.cv.line(w[0].0, w[0].1, w[1].0, w[1].1, 2.0, color);
                }
            }
            let label = self.cv.fit(t.fx_highpass, g.w * 0.45, 11.5, Weight::Regular);
            self.cv.line(g.x + 10.0, g.y + 12.0, g.x + 18.0, g.y + 12.0, 2.0, color);
            self.cv.line(g.x + 22.0, g.y + 12.0, g.x + 30.0, g.y + 12.0, 2.0, color);
            self.text(&label, g.x + 36.0, g.y + 12.0, 11.5, Weight::Regular, p.on_surface_variant, Align::Left);
        }
        // The band being edited, alone.
        if let Some(b) = bands.get(self.ui.eq_sel).filter(|b| b.on) {
            let mut one: Vec<(f32, f32)> = Vec::with_capacity(steps + 1);
            for k in 0..=steps {
                let hz = 20.0 * 1000f32.powf(k as f32 / steps as f32);
                one.push((fx_of(hz), fy_of(fx::band_db(b, hz).clamp(-GRAPH_DB, GRAPH_DB))));
            }
            self.cv.stroke_poly(&one, 1.5, with_alpha(p.primary, 110));
        }
        self.cv.stroke_poly(&curve, 2.6, p.primary);

        // The points. Pressing one selects it and drags it; pressing empty space makes a new band
        // there (and keeps dragging it); the wheel over the graph changes the width.
        let wid = id("eq-node");
        let mouse = self.input.mouse;
        let over_graph = g.contains(mouse.0, mouse.1) && !self.modal && self.ui.active.is_none_or(|a| a == wid);
        let pos_of = |b: &Band| (fx_of(b.hz), fy_of(if b.kind.has_gain() { b.gain } else { 0.0 }));
        self.ui.node_at = bands.iter().map(pos_of).collect();
        let near = bands
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let (x, y) = pos_of(b);
                (i, ((x - mouse.0).powi(2) + (y - mouse.1).powi(2)).sqrt())
            })
            .filter(|(_, d)| *d < 15.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let dragging = self.active_start == Some(wid) && self.input.down;
        let released = self.active_start == Some(wid) && self.input.released;
        let can_add = bands.len() < fx::MAX_BANDS;
        if over_graph {
            self.out.hand = near.is_some();
            if self.input.pressed && self.active_start != Some(wid) {
                if let Some(i) = near {
                    self.ui.eq_sel = i;
                    self.ui.active = Some(wid);
                    // The node keeps its place under the mouse: it does not jump to it.
                    let (x, y) = pos_of(&bands[i]);
                    self.ui.eq_grab = (x - mouse.0, y - mouse.1);
                } else if can_add {
                    self.ui.eq_grab = (0.0, 0.0);
                    let gain = (db_of(mouse.1) * 2.0).round() / 2.0;
                    let nb = Band { hz: hz_of(mouse.0), gain: if gain.abs() < 0.4 { 0.0 } else { gain }, ..Band::default() };
                    let i = bands.len();
                    self.ui.eq_sel = i;
                    self.ui.eq_wait_until = self.input.now_ms + 800;
                    self.ui.active = Some(wid);
                    self.hold(id(&format!("bhz{i}")), nb.hz);
                    self.hold(id(&format!("bgain{i}")), nb.gain);
                    self.hold(id(&format!("bq{i}")), nb.q);
                    push(self, FxSet::AddBand(nb));
                    self.ui.eq_pending = Some((i, nb));
                    bands.push(nb);
                }
            }
        }
        // The right button on a band takes it away.
        if over_graph && self.input.right_click && self.ui.active.is_none() {
            if let Some(i) = near {
                self.ui.eq_sel = if self.ui.eq_sel > i || self.ui.eq_sel + 1 >= bands.len() { self.ui.eq_sel.saturating_sub(1) } else { self.ui.eq_sel };
                push(self, FxSet::RemoveBand(i));
                if i < bands.len() {
                    bands.remove(i);
                }
            }
        }
        let sel = self.ui.eq_sel.min(bands.len().saturating_sub(1));
        let mut edit: Option<Band> = None;
        if (dragging || released) && sel < bands.len() {
            let mut b = bands[sel];
            let (gx, gy) = self.ui.eq_grab;
            b.hz = hz_of(mouse.0 + gx);
            if b.kind.has_gain() {
                b.gain = (db_of(mouse.1 + gy) * 10.0).round() / 10.0;
                if b.gain.abs() < 0.3 {
                    b.gain = 0.0;
                }
            }
            edit = Some(b);
        } else if over_graph && self.input.wheel != 0.0 {
            let target = near.unwrap_or(sel);
            if let Some(b) = bands.get(target).filter(|b| matches!(b.kind, BandKind::Bell | BandKind::Notch)) {
                self.ui.eq_sel = target;
                let mut b = *b;
                b.q = (b.q * (1.0 + 0.15 * self.input.wheel)).clamp(0.1, 10.0);
                edit = Some(b);
            }
        }
        if let Some(b) = edit {
            let i = self.ui.eq_sel;
            self.hold(id(&format!("bhz{i}")), b.hz);
            self.hold(id(&format!("bgain{i}")), b.gain);
            self.hold(id(&format!("bq{i}")), b.q);
            bands[i] = b;
            let last = self.ui.last_send.get(&wid).copied().unwrap_or(0);
            if released || (!self.input.painting && self.input.now_ms.saturating_sub(last) >= 50) {
                self.ui.last_send.insert(wid, self.input.now_ms);
                push(self, FxSet::Band(i, b));
            }
        }
        // A faint "+" where a click would make a band.
        if over_graph && near.is_none() && can_add && !dragging && self.ui.active != Some(wid) {
            let hot = with_alpha(p.primary, 150);
            self.cv.fill_circle(mouse.0, mouse.1, 9.0, with_alpha(p.primary, 30));
            self.cv.line(mouse.0 - 4.0, mouse.1, mouse.0 + 4.0, mouse.1, 1.8, hot);
            self.cv.line(mouse.0, mouse.1 - 4.0, mouse.0, mouse.1 + 4.0, 1.8, hot);
        }
        for (i, b) in bands.iter().enumerate() {
            let (x, y) = pos_of(b);
            let selected = i == self.ui.eq_sel;
            let hot = near == Some(i) || (selected && dragging);
            let hov = self.anim(id(&format!("eq-node-hov{i}")), hot as u8 as f32);
            let sel_t = self.anim(id(&format!("eq-node-sel{i}")), selected as u8 as f32);
            let r = 6.5 + 2.0 * sel_t + 2.0 * hov;
            let (x, y) = (x.clamp(g.x, g.right()), y.clamp(g.y, g.bottom()));
            if sel_t > 0.01 {
                self.cv.fill_circle(x, y, r + 5.0 * sel_t, with_alpha(p.primary, (60.0 * sel_t) as u8));
            }
            let fill = if b.on { lerp(p.primary_container, p.primary, sel_t) } else { p.card_high };
            self.cv.fill_circle(x, y, r, if b.on { p.primary } else { p.outline });
            self.cv.fill_circle(x, y, r - 2.0, fill);
            self.text(&format!("{}", i + 1), x, y, 9.5, Weight::Semi, lerp(p.on_primary_container, p.on_primary, sel_t), Align::Center);
        }
        bands
    }

    fn eq_tab(&mut self, panel: Rect, fx: &Fx) {
        let t = self.s;
        let p = self.pal;
        let strip_h = 120.0;
        let graph_card = Rect::new(panel.x, panel.y, panel.w, (panel.h - strip_h - 10.0).max(120.0));
        let strip = Rect::new(panel.x, graph_card.bottom() + 10.0, panel.w, strip_h);
        self.card(graph_card);
        self.card(strip);
        self.ui.spectrum_wanted = true;
        self.ui.eq_sel = self.ui.eq_sel.min((fx.bands.len() + self.ui.eq_pending.is_some() as usize).saturating_sub(1));

        // The line above the graph: how to use it, and the two automatic things.
        let top_row = graph_card.y + 8.0;
        let hint = self.cv.fit(t.eq_hint, graph_card.w * 0.4, 12.5, Weight::Regular);
        self.text(&hint, graph_card.x + 20.0, top_row + 14.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);
        let mut rx = graph_card.right() - 14.0;
        let touched = !fx.is_standard_layout() || fx.bands.iter().any(|b| b.gain.abs() > 0.05);
        if touched {
            let w = self.cv.text_width(t.band_default, 13.5, Weight::Semi) + 28.0;
            rx -= w;
            if self.text_button("eq-standard-adv", Rect::new(rx, top_row, w, 28.0), t.band_default) {
                push(self, FxSet::EqStandard);
            }
            rx -= 6.0;
        }
        {
            let connected = self.snap.phone.is_some();
            let busy = self.snap.stats.calib_left_ms > 0;
            let label = if busy { format!("{} {}", t.voice_speak, (self.snap.stats.calib_left_ms as f32 / 1000.0).ceil()) } else { t.my_voice.to_string() };
            let w = self.cv.text_width(&label, 13.5, Weight::Semi) + 28.0 + 22.0;
            rx -= w;
            let r = Rect::new(rx, top_row, w, 28.0);
            let pill = self.pill("eq-voice", r, busy, connected && !busy);
            let fg = if connected { self.pill_fg(pill.t) } else { with_alpha(self.pill_fg(pill.t), 110) };
            self.tile_icon(TileIcon::Magic, pill.rect.x + 18.0, pill.rect.cy(), 16.0, fg, pill.t);
            self.text(&label, pill.rect.x + 32.0, pill.rect.cy(), 13.0, Weight::Semi, fg, Align::Left);
            self.tip(id("eq-voice-tip"), r, if connected { t.voice_hint } else { t.voice_need_phone });
            if pill.clicked && connected && !busy {
                self.out.actions.push(Action::VoiceCalibrate);
            }
            rx -= 6.0;
        }
        self.presets_button(Part::Eq, rx, top_row, fx, 150.0);

        let g = Rect::new(graph_card.x + 46.0, graph_card.y + 44.0, graph_card.w - 46.0 - 22.0, (graph_card.h - 44.0 - 30.0).max(40.0));
        let bands = self.eq_graph(g, fx);

        // --- the band being edited
        let pad = 16.0;
        let Some(&b) = bands.get(self.ui.eq_sel) else {
            self.text(t.band_none, strip.x + pad + 4.0, strip.cy(), 14.0, Weight::Regular, p.on_surface_variant, Align::Left);
            return;
        };
        let sel = self.ui.eq_sel;
        // Its kind, as little pictures of what each one does.
        let kinds = [t.kind_bell, t.kind_lowshelf, t.kind_highshelf, t.kind_highpass, t.kind_lowpass, t.kind_notch];
        for (k, name) in kinds.iter().enumerate() {
            let r = Rect::new(strip.x + pad + 52.0 * k as f32, strip.y + 12.0, 46.0, 34.0);
            let on = b.kind == BandKind::ALL[k];
            let pill = self.pill(&format!("band-kind{k}"), r, on, true);
            let fg = self.pill_fg(pill.t);
            let pts: Vec<(f32, f32)> = (0..=20)
                .map(|i| {
                    let u = i as f32 / 20.0;
                    (pill.rect.cx() - 10.0 + 20.0 * u, pill.rect.cy() + 6.0 - 12.0 * shape(BandKind::ALL[k], u))
                })
                .collect();
            self.cv.stroke_poly(&pts, 2.0, fg);
            self.tip(id(&format!("band-kind-tip{k}")), r, name);
            if pill.clicked && !on {
                let mut nb = b;
                nb.kind = BandKind::ALL[k];
                if matches!(nb.kind, BandKind::HighPass | BandKind::LowPass) {
                    nb.q = 0.707;
                }
                self.hold(id(&format!("bq{sel}")), nb.q);
                push(self, FxSet::Band(sel, nb));
            }
        }
        let remove_w = (self.cv.text_width(t.band_remove, 13.5, Weight::Semi) + 32.0).max(100.0);
        let remove = Rect::new(strip.right() - pad - remove_w, strip.y + 12.0, remove_w, 34.0);
        if self.button("eq-remove", remove, t.band_remove, false) {
            push(self, FxSet::RemoveBand(sel));
            self.ui.eq_sel = sel.saturating_sub(1);
        }
        // What can be set for this kind: frequency, volume and width.
        let (has_gain, has_width) = (b.kind.has_gain(), matches!(b.kind, BandKind::Bell | BandKind::Notch));
        let cols = 1 + has_gain as usize + has_width as usize;
        let gap = 24.0;
        let cw = ((strip.w - 2.0 * pad - (cols as f32 - 1.0) * gap) / cols as f32).min(300.0);
        let y = strip.y + 56.0;
        let mut x = strip.x + pad;
        let freq = Rect::new(x, y, cw, ROW);
        if let Some(v) = self.param(&format!("band-hz{sel}"), freq, t.p_freq, "", b.hz, (20.0, 20000.0), true, false, hz_text, true) {
            self.hold(id(&format!("bhz{sel}")), v);
            push(self, FxSet::Band(sel, Band { hz: v, ..b }));
        }
        x += cw + gap;
        if has_gain {
            let r = Rect::new(x, y, cw, ROW);
            if let Some(v) = self.param(&format!("band-gain{sel}"), r, t.p_gain, "", b.gain, (-fx::EQ_RANGE, fx::EQ_RANGE), false, false, db_text, true) {
                let v = (v * 2.0).round() / 2.0;
                self.hold(id(&format!("bgain{sel}")), v);
                push(self, FxSet::Band(sel, Band { gain: v, ..b }));
            }
            x += cw + gap;
        }
        if has_width {
            let r = Rect::new(x, y, cw, ROW);
            if let Some(v) = self.param(&format!("band-q{sel}"), r, t.p_q, "", b.q, (0.1, 10.0), true, true, q_text, true) {
                self.hold(id(&format!("bq{sel}")), v);
                push(self, FxSet::Band(sel, Band { q: v, ..b }));
            }
        }
    }

    // ----- the gate ----------------------------------------------------------------------------

    /// A setting that can be worked out by itself ("Auto") or set by hand ("Manual"): the choice
    /// sits right beside the slider it is about. Returns the new choice and the new value.
    #[allow(clippy::too_many_arguments)]
    fn auto_param(&mut self, key: &str, name: &str, r: Rect, label: &str, tip: &str, value: f32, range: (f32, f32), text: fn(f32) -> String, auto: bool, slider_on: bool) -> (Option<bool>, Option<f32>) {
        let t = self.s;
        let seg_w = 128.0;
        let block = r.y + ((r.h - ROW) / 2.0).max(0.0);
        let seg = Rect::new(r.right() - seg_w, block + 22.0, seg_w, 28.0);
        let choice = self.segmented(&format!("{key}-mode"), seg, [t.mode_auto, t.mode_manual], if auto { 0 } else { 1 }, true).map(|i| i == 0);
        let changed = self.param(name, Rect::new(r.x, r.y, r.w - seg_w - 16.0, r.h), label, tip, value, range, false, false, text, slider_on);
        (choice, changed)
    }

    fn gate_tab(&mut self, panel: Rect, fx: &Fx) {
        let t = self.s;
        let p = self.pal;
        let right_w = (panel.w * 0.3).clamp(200.0, 260.0);
        let left = Rect::new(panel.x, panel.y, panel.w - right_w - 10.0, panel.h);
        let right = Rect::new(left.right() + 10.0, panel.y, right_w, panel.h);
        self.card(left);
        self.card(right);
        let pad = 18.0;
        let mut y = self.card_title(left, TileIcon::Gate, t.tab_gate, t.gate_hint, ("gate-on", fx.gate_on));
        self.presets_button(Part::Gate, left.right() - pad - 52.0 - 10.0, left.y + 18.0, fx, 150.0);
        let gap = 24.0;
        let cw = (left.w - 2.0 * pad - gap) / 2.0;
        let row_h = ((left.bottom() - y - 14.0) / 3.0).clamp(ROW, 78.0);
        y = y.min(left.bottom() - 3.0 * row_h - 8.0);
        let cell = |col: usize, row: usize| Rect::new(left.x + pad + (cw + gap) * col as f32, y + row_h * row as f32, cw, row_h);
        let before = self.cv.alpha();
        if !fx.gate_on {
            self.cv.set_alpha(before * 0.55);
        }
        // Where it closes: by itself (a little above the room's noise) or at a level set by hand.
        let wide = Rect::new(left.x + pad, y, left.w - 2.0 * pad, row_h);
        let auto = fx.gate_auto;
        let (choice, changed) = if auto {
            self.auto_param("gate-level", "gate-margin", wide, t.gate_margin, t.gate_tips[1], fx.gate_margin_db, (3.0, 24.0), plus_db, true, true)
        } else {
            self.auto_param("gate-level", "gate-db", wide, t.gate_level, t.gate_tips[0], fx.gate_db, (-80.0, -10.0), whole_db, false, true)
        };
        if let Some(v) = choice {
            push(self, FxSet::GateAuto(v));
        }
        if let Some(v) = changed {
            push(self, if auto { FxSet::GateMargin(v) } else { FxSet::GateDb(v) });
        }
        // How it opens and closes.
        if let Some(v) = self.param("gate-attack", cell(0, 1), t.gate_attack, t.gate_tips[2], fx.gate_attack_ms, (0.5, 50.0), true, false, ms_text, true) {
            push(self, FxSet::GateAttack(v));
        }
        if let Some(v) = self.param("gate-hold", cell(1, 1), t.gate_hold, t.gate_tips[3], fx.gate_hold_ms, (0.0, 1000.0), false, false, ms_text, true) {
            push(self, FxSet::GateHold(v));
        }
        if let Some(v) = self.param("gate-release", cell(0, 2), t.gate_release, t.gate_tips[4], fx.gate_release_ms, (10.0, 1000.0), true, false, ms_text, true) {
            push(self, FxSet::GateRelease(v));
        }
        if let Some(v) = self.param("gate-range", cell(1, 2), t.gate_range, t.gate_tips[5], fx.gate_range_db, (-80.0, -6.0), false, false, whole_db, true) {
            push(self, FxSet::GateRange(v));
        }
        self.cv.set_alpha(before);

        // --- the meter: the volume now against the level where the gate closes
        self.text(t.meter_now, right.cx(), right.y + 28.0, 14.0, Weight::Semi, p.on_surface, Align::Center);
        let m = Rect::new(right.cx() - 20.0, right.y + 52.0, 40.0, (right.h - 52.0 - 64.0).max(40.0));
        self.cv.fill_rrect(m, 14.0, p.secondary_container);
        let level = self.level_db();
        let limit = if fx.gate_auto { self.snap.gate_db } else { fx.gate_db };
        let open = level >= limit;
        let fh = (along(level, -80.0, 0.0) * m.h).max(0.0);
        if fh > 1.0 {
            self.meter_fill(m, fh, if open || !fx.gate_on { p.primary } else { p.outline });
        }
        if fx.gate_on {
            let ty = m.bottom() - along(limit, -80.0, 0.0) * m.h;
            self.cv.fill_rrect(Rect::new(m.x - 8.0, ty - 1.0, m.w + 16.0, 2.0), 1.0, p.on_surface);
            self.text(&format!("{}", limit.round()), m.right() + 12.0, ty, 12.0, Weight::Semi, p.on_surface, Align::Left);
        }
        for db in [0.0f32, -20.0, -40.0, -60.0, -80.0] {
            let yy = m.bottom() - along(db, -80.0, 0.0) * m.h;
            self.text(&format!("{db}"), m.x - 8.0, yy, 11.0, Weight::Regular, p.on_surface_variant, Align::Right);
        }
        if fx.gate_on {
            let chip = Rect::new(right.cx() - 48.0, right.bottom() - 14.0 - 30.0, 96.0, 30.0);
            self.cv.fill_rrect(chip, 15.0, if open { p.primary_container } else { p.card_high });
            self.text(if open { t.gate_open } else { t.gate_closed }, chip.cx(), chip.cy(), 13.0, Weight::Semi, if open { p.on_primary_container } else { p.on_surface_variant }, Align::Center);
        }
    }

    // ----- the compressor ----------------------------------------------------------------------

    fn comp_tab(&mut self, panel: Rect, fx: &Fx) {
        let t = self.s;
        let p = self.pal;
        let right_w = (panel.w * 0.3).clamp(200.0, 260.0);
        let left = Rect::new(panel.x, panel.y, panel.w - right_w - 10.0, panel.h);
        let right = Rect::new(left.right() + 10.0, panel.y, right_w, panel.h);
        self.card(left);
        self.card(right);
        let pad = 18.0;
        let mut y = self.card_title(left, TileIcon::Compress, t.tab_comp, t.comp_hint, ("comp-on", fx.comp_on));
        self.presets_button(Part::Comp, left.right() - pad - 52.0 - 10.0, left.y + 18.0, fx, 150.0);
        let gap = 24.0;
        let cw = (left.w - 2.0 * pad - gap) / 2.0;
        let row_h = ((left.bottom() - y - 14.0) / 3.0).clamp(ROW, 78.0);
        y = y.min(left.bottom() - 3.0 * row_h - 8.0);
        let cell = |col: usize, row: usize| Rect::new(left.x + pad + (cw + gap) * col as f32, y + row_h * row as f32, cw, row_h);
        let before = self.cv.alpha();
        if !fx.comp_on {
            self.cv.set_alpha(before * 0.55);
        }
        if let Some(v) = self.param("comp-threshold", cell(0, 0), t.comp_threshold, t.comp_tips[0], fx.comp_threshold_db, (-50.0, -3.0), false, false, whole_db, true) {
            push(self, FxSet::CompThreshold(v));
        }
        if let Some(v) = self.param("comp-ratio", cell(1, 0), t.comp_ratio, t.comp_tips[1], fx.comp_ratio, (1.0, 20.0), true, false, ratio_text, true) {
            push(self, FxSet::CompRatio(v));
        }
        if let Some(v) = self.param("comp-attack", cell(0, 1), t.comp_attack, t.comp_tips[2], fx.comp_attack_ms, (0.5, 100.0), true, false, ms_text, true) {
            push(self, FxSet::CompAttack(v));
        }
        if let Some(v) = self.param("comp-release", cell(1, 1), t.comp_release, t.comp_tips[3], fx.comp_release_ms, (10.0, 1000.0), true, false, ms_text, true) {
            push(self, FxSet::CompRelease(v));
        }
        // The lift after compressing: worked out by itself, or set by hand.
        let wide = Rect::new(left.x + pad, y + 2.0 * row_h, left.w - 2.0 * pad, row_h);
        let manual = fx.comp_makeup_db.is_some();
        let (choice, changed) = self.auto_param("comp-makeup", "comp-makeup-db", wide, t.comp_makeup, t.comp_tips[4], fx.makeup_db(), (0.0, 24.0), plus_db, !manual, manual);
        if let Some(auto) = choice {
            push(self, FxSet::CompMakeup(if auto { None } else { Some(fx.makeup_db().round()) }));
        }
        if let Some(v) = changed {
            push(self, FxSet::CompMakeup(Some(v)));
        }
        self.cv.set_alpha(before);

        // --- what the compressor does: the level that comes out for each level that goes in
        let g = Rect::new(right.x + 40.0, right.y + 30.0, right.w - 40.0 - 22.0, (right.h - 30.0 - 48.0).max(60.0));
        self.cv.fill_rrect(g, 12.0, with_alpha(p.secondary_container, 120));
        let to_x = |db: f32| g.x + along(db, -60.0, 0.0) * g.w;
        let to_y = |db: f32| g.bottom() - along(db, -60.0, 0.0) * g.h;
        self.text(t.comp_out, g.x - 8.0, right.y + 14.0, 11.5, Weight::Semi, p.on_surface_variant, Align::Right);
        self.text(&format!("{} (dB)", t.comp_in), g.cx(), g.bottom() + 30.0, 11.5, Weight::Semi, p.on_surface_variant, Align::Center);
        for db in [-60.0f32, -40.0, -20.0, 0.0] {
            self.text(&format!("{db}"), to_x(db), g.bottom() + 14.0, 11.0, Weight::Regular, p.on_surface_variant, Align::Center);
            self.text(&format!("{db}"), g.x - 8.0, to_y(db), 11.0, Weight::Regular, p.on_surface_variant, Align::Right);
        }
        for db in [-40.0f32, -20.0] {
            self.cv.line(to_x(db), g.y + 4.0, to_x(db), g.bottom() - 4.0, 1.0, with_alpha(p.outline, 45));
            self.cv.line(g.x + 4.0, to_y(db), g.right() - 4.0, to_y(db), 1.0, with_alpha(p.outline, 45));
        }
        let makeup_db = if fx.comp_on { fx.makeup_db() } else { 0.0 };
        let (thr, ratio) = (fx.comp_threshold_db, fx.comp_ratio.max(1.0));
        let lift = |x: f32| (x + makeup_db).clamp(-60.0, 0.0);
        let out_of = |x: f32| {
            if !fx.comp_on {
                x
            } else if x <= thr {
                x + makeup_db
            } else {
                thr + (x - thr) / ratio + makeup_db
            }
        };
        // What is above the threshold is where it works: that part of the graph is tinted, and
        // what it takes away (the space between "as it came" and the curve) is filled.
        if fx.comp_on {
            let tx = to_x(thr.clamp(-60.0, 0.0));
            self.cv.fill_rrect(Rect::new(tx, g.y, g.right() - tx, g.h), 12.0, with_alpha(p.primary, 14));
            let mut area: Vec<(f32, f32)> = Vec::new();
            for k in 0..=40 {
                let x = thr + (0.0 - thr) * k as f32 / 40.0;
                area.push((to_x(x), to_y(out_of(x).clamp(-60.0, 0.0))));
            }
            for k in (0..=40).rev() {
                let x = thr + (0.0 - thr) * k as f32 / 40.0;
                area.push((to_x(x), to_y(lift(x))));
            }
            self.cv.fill_poly(&area, with_alpha(p.primary, 60));
            // The threshold, marked and named.
            let mut y = g.y + 4.0;
            while y < g.bottom() - 6.0 {
                self.cv.line(tx, y, tx, (y + 5.0).min(g.bottom() - 4.0), 1.4, with_alpha(p.primary, 150));
                y += 10.0;
            }
            self.text(&format!("{}", thr.round()), tx, g.y - 8.0, 11.5, Weight::Semi, p.primary, Align::Center);
        }
        // The way it would be with nothing changed.
        self.cv.line(to_x(-60.0), to_y(-60.0), to_x(0.0), to_y(0.0), 1.2, with_alpha(p.outline, 130));
        let pts: Vec<(f32, f32)> = (0..=60)
            .map(|k| {
                let x = -60.0 + k as f32;
                (to_x(x), to_y(out_of(x).clamp(-60.0, 0.0)))
            })
            .collect();
        self.cv.stroke_poly(&pts, 2.8, p.primary);
        // The sound now, on the curve, and how much is being taken off it.
        let lv = self.level_db().clamp(-60.0, 0.0);
        let (px, py) = (to_x(lv), to_y(out_of(lv).clamp(-60.0, 0.0)));
        let reduction = (lift(lv) - out_of(lv).clamp(-60.0, 0.0)).max(0.0);
        if fx.comp_on && reduction > 0.4 {
            self.cv.line(px, to_y(lift(lv)), px, py, 2.0, with_alpha(p.on_surface, 190));
            self.text(&format!("-{} dB", reduction.round()), px - 8.0, (py + to_y(lift(lv))) / 2.0, 11.5, Weight::Semi, p.on_surface, Align::Right);
        }
        self.cv.fill_circle(px, py, 6.5, with_alpha(p.primary, 70));
        self.cv.fill_circle(px, py, 4.5, p.on_surface);
    }

    // ----- the cleaning ------------------------------------------------------------------------

    fn cleaning_tab(&mut self, panel: Rect, fx: &Fx) {
        let t = self.s;
        let p = self.pal;
        let pad = 22.0;
        let lines_n = self.cv.wrap(t.supp_hint, panel.w - 2.0 * pad, 13.0, Weight::Regular).len().min(3) as f32;
        let strong = crate::denoise::STRONG;
        // Without the strong build, the same place offers to get it.
        let deep_text = if strong { t.deep_hint } else { t.deep_get_hint };
        let deep_wrap = if strong { panel.w - 2.0 * pad - 60.0 } else { panel.w - 2.0 * pad - 10.0 };
        let deep_lines = self.cv.wrap(deep_text, deep_wrap, 12.0, Weight::Regular).len().min(4) as f32;
        let deep_room = 22.0 + 32.0 + 8.0 + 17.0 * deep_lines;
        let panel = Rect::new(panel.x, panel.y, panel.w, (18.0 + 36.0 + 14.0 + 19.0 * lines_n + 26.0 + 28.0 + 26.0 + deep_room + 8.0).min(panel.h));
        self.card(panel);
        let ic = Rect::new(panel.x + pad, panel.y + 18.0, 36.0, 36.0);
        self.cv.fill_rrect(ic, 13.0, p.primary_container);
        self.tile_icon(TileIcon::Sparkle, ic.cx(), ic.cy(), 20.0, p.on_primary_container, 1.0);
        self.text(t.fx_strength, ic.right() + 12.0, ic.cy(), 15.0, Weight::Semi, p.on_surface, Align::Left);
        let lines = self.cv.wrap(t.supp_hint, panel.w - 2.0 * pad, 13.0, Weight::Regular);
        let mut y = ic.bottom() + 14.0;
        for line in lines.iter().take(3) {
            self.text(line, panel.x + pad, y + 7.0, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
            y += 19.0;
        }
        let sl = Rect::new(panel.x + pad, y + 26.0, panel.w - 2.0 * pad - 70.0, 28.0);
        if let Some(v) = self.slider("fx-strength-adv", sl, fx.strength, 1.0, true) {
            push(self, FxSet::Strength(v));
        }
        let shown = self.held(id("fx-strength-adv"), fx.strength);
        self.text(&format!("{}%", (shown * 100.0).round()), panel.right() - pad, sl.cy(), 16.0, Weight::Semi, p.primary, Align::Right);
        // Strong isolation (experimental): a switch in the build that has it, a way to get it otherwise.
        let row = Rect::new(panel.x + pad, sl.bottom() + 22.0, panel.w - 2.0 * pad, 32.0);
        self.cv.line(row.x, row.y - 11.0, row.right(), row.y - 11.0, 1.0, with_alpha(p.outline, 90));
        if strong {
            if let Some(v) = self.switch_row("fx-deep", row, t.deep_title, fx.deep, true) {
                push(self, FxSet::Deep(v));
            }
        } else {
            self.text(t.deep_title, row.x, row.cy(), 14.5, Weight::Regular, p.on_surface, Align::Left);
            let working = self.snap.strong == crate::update::StrongState::Working;
            let button = Rect::new(row.right() - 118.0, row.y - 2.0, 118.0, 36.0);
            if working {
                // Waiting: the receiver reopens by itself when it is done.
                self.cv.fill_rrect(button, 18.0, with_alpha(p.on_surface, 20));
                self.text(t.deep_working, button.cx(), button.cy(), 13.5, Weight::Semi, p.on_surface_variant, Align::Center);
            } else if self.button("fx-deep-get", button, t.deep_get, true) {
                self.out.actions.push(Action::InstallStrong);
            }
        }
        let mut hy = row.bottom() + 8.0;
        let hint_w = if strong { panel.w - 2.0 * pad - 60.0 } else { panel.w - 2.0 * pad - 10.0 };
        for line in self.cv.wrap(deep_text, hint_w, 12.0, Weight::Regular).iter().take(4) {
            self.text(line, row.x, hy + 7.0, 12.0, Weight::Regular, p.on_surface_variant, Align::Left);
            hy += 17.0;
        }
    }
}

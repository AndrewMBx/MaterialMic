//! The audio treatment page: a simple version (ready-made settings, a voice match, five sliders and
//! three effects) and an advanced one (a parametric equalizer drawn over the live spectrum, and
//! every setting of the gate and the compressor).

use super::*;
use crate::fx::{self, Band, BandKind, Fx, FxSet};
use crate::spectrum;

/// How wide the equalizer's graph is in octaves: 20 Hz to 20 kHz.
const OCTAVES: f32 = 9.966;
/// The graph shows this many dB up and down.
const GRAPH_DB: f32 = 18.0;
/// The spectrum is drawn between these levels (dB).
const SPEC_TOP: f32 = -10.0;
const SPEC_BOTTOM: f32 = -90.0;

fn push(f: &mut Frame, change: FxSet) {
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

fn ms_text(ms: f32) -> String {
    if ms >= 100.0 {
        format!("{} ms", ms.round())
    } else {
        format!("{} ms", format!("{ms:.1}").replace('.', ","))
    }
}

/// A level (dB) as a position along `from..to`.
fn along(db: f32, from: f32, to: f32) -> f32 {
    ((db - from) / (to - from)).clamp(0.0, 1.0)
}

impl Frame<'_> {
    pub(super) fn audio_page(&mut self, content: Rect) {
        let fx = self.snap.prefs.fx.clone();
        let head = Rect::new(content.x, content.y, content.w, 40.0);
        let seg = Rect::new(head.x, head.y, 250.0, 40.0);
        if let Some(i) = self.segmented("fx-mode", seg, [self.s.tab_simple, self.s.tab_advanced], fx.advanced as usize, true) {
            push(self, FxSet::Advanced(i == 1));
        }
        let advanced = self.held(id("fx-mode"), fx.advanced as u8 as f32) > 0.5;
        if (Fx { advanced: fx.advanced, ..Fx::default() }) != fx {
            let reset = Rect::new(head.right() - 140.0, head.y + 2.0, 140.0, 36.0);
            if self.button("fx-reset", reset, self.s.fx_reset, false) {
                push(self, FxSet::Reset);
            }
        }
        let body = Rect::new(content.x, head.bottom() + GAP, content.w, content.bottom() - head.bottom() - GAP);
        self.ui.spectrum_wanted = false;
        if advanced {
            self.audio_advanced(body, &fx);
        } else {
            self.audio_simple(body, &fx);
        }
    }

    // ----- simple ------------------------------------------------------------------------------

    fn audio_simple(&mut self, body: Rect, fx: &Fx) {
        let p = self.pal;
        // The ready-made settings and the voice match.
        let auto = Rect::new(body.x, body.y, body.w, 102.0);
        self.card(auto);
        self.text(self.s.auto_title, auto.x + 22.0, auto.y + 28.0, 14.5, Weight::Semi, p.on_surface, Align::Left);
        let left_ms = self.snap.stats.calib_left_ms;
        let busy = left_ms > 0;
        let voice = Rect::new(auto.right() - 22.0 - 210.0, auto.y + 12.0, 210.0, 34.0);
        let label = if busy { format!("{}… {}s", self.s.voice_speak, (left_ms as f32 / 1000.0).ceil()) } else { self.s.my_voice.to_string() };
        let connected = self.snap.phone.is_some();
        self.tip(id("fx-voice-tip"), voice, if connected { self.s.voice_hint } else { self.s.voice_need_phone });
        if self.button("fx-voice", voice, &label, busy) && connected && !busy {
            self.out.actions.push(Action::VoiceCalibrate);
        }
        let gap = 8.0;
        let w = (auto.w - 44.0 - 3.0 * gap) / 4.0;
        for i in 0..4u8 {
            let chip = Rect::new(auto.x + 22.0 + (w + gap) * i as f32, auto.bottom() - 16.0 - 36.0, w, 36.0);
            let mut t = fx.clone();
            t.apply(FxSet::Preset(i));
            let active = t == *fx;
            if self.button(&format!("fx-preset{i}"), chip, self.s.presets[i as usize], active) {
                push(self, FxSet::Preset(i));
            }
        }

        let top = Rect::new(body.x, auto.bottom() + GAP, body.w, body.bottom() - auto.bottom() - GAP);
        let left_w = ((top.w - GAP) * 0.54).round();
        let eq_card = Rect::new(top.x, top.y, left_w, top.h);
        let fx_card = Rect::new(top.x + left_w + GAP, top.y, top.w - left_w - GAP, top.h);
        self.card(eq_card);
        self.card(fx_card);

        // --- the five sliders
        self.text(self.s.eq_title, eq_card.x + 22.0, eq_card.y + 28.0, 15.5, Weight::Semi, p.on_surface, Align::Left);
        let standard = fx.is_standard_layout();
        if standard {
            let flat = Rect::new(eq_card.right() - 22.0 - 76.0, eq_card.y + 12.0, 76.0, 32.0);
            if fx.bands.iter().any(|b| b.gain.abs() > 0.05) && self.text_button("eq-flat", flat, self.s.eq_flat) {
                push(self, FxSet::EqFlat);
            }
            let col_w = (eq_card.w - 24.0) / 5.0;
            let (y0, y1) = (eq_card.y + 76.0, eq_card.bottom() - 40.0);
            let names = ["100", "320", "1k", "3,2k", "9k"];
            for i in 0..5 {
                let cx = eq_card.x + 12.0 + col_w * (i as f32 + 0.5);
                let slider = Rect::new(cx - 14.0, y0, 28.0, (y1 - y0).max(36.0));
                if let Some(v) = self.vslider(&format!("eq-{i}"), slider, fx.bands[i].gain, -12.0, 12.0) {
                    push(self, FxSet::Eq(i, v));
                }
                let shown = self.held(id(&format!("eq-{i}")), fx.bands[i].gain);
                let lit = shown.abs() >= 0.05;
                let label = if lit { format!("{shown:+.1}").replace('.', ",") } else { "0".to_string() };
                self.text(&label, cx, y0 - 14.0, 12.5, Weight::Semi, if lit { p.primary } else { p.on_surface_variant }, Align::Center);
                self.text(names[i], cx, y1 + 20.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Center);
            }
        } else {
            // The bands were changed in the advanced page: these sliders no longer match them.
            let lines = self.cv.wrap(self.s.eq_custom, eq_card.w - 44.0, 13.5, Weight::Regular);
            for (k, line) in lines.iter().enumerate() {
                self.text(line, eq_card.x + 22.0, eq_card.y + 84.0 + 20.0 * k as f32, 13.5, Weight::Regular, p.on_surface_variant, Align::Left);
            }
            let back = Rect::new(eq_card.x + 22.0, eq_card.y + 100.0 + 20.0 * lines.len() as f32, 140.0, 38.0);
            if self.button("eq-standard", back, self.s.band_default, false) {
                push(self, FxSet::EqStandard);
            }
        }

        // --- three effects with one slider each, and the suppressor's strength
        let pad = 14.0;
        let rows = 4.0;
        let row_h = (fx_card.h - 2.0 * pad - (rows - 1.0) * 6.0) / rows;
        let tile_h = 40.0_f32.min(row_h * 0.6);
        let before = self.cv.alpha();
        for i in 0..4 {
            let y = fx_card.y + pad + (row_h + 6.0) * i as f32;
            let x = fx_card.x + pad;
            let w = fx_card.w - 2.0 * pad;
            let sl_y = y + tile_h + (row_h - tile_h) / 2.0 - 11.0;
            if i < 3 {
                let tile = Rect::new(x, y, w, tile_h);
                let (name, label, icon, on) = match i {
                    0 => ("fx-hp", self.s.fx_highpass, TileIcon::HighPass, fx.high_pass),
                    1 => ("fx-gate", self.s.fx_gate, TileIcon::Gate, fx.gate_on),
                    _ => ("fx-comp", self.s.fx_comp, TileIcon::Compress, fx.comp_on),
                };
                if let Some(v) = self.toggle_tile(name, tile, label, icon, on, true) {
                    push(self, match i {
                        0 => FxSet::HighPass(v),
                        1 => FxSet::GateOn(v),
                        _ => FxSet::CompOn(v),
                    });
                }
                if !on {
                    self.cv.set_alpha(before * 0.55);
                }
                let sl = Rect::new(x + 6.0, sl_y, w - 12.0 - 70.0, 22.0);
                let text = match i {
                    0 => {
                        let v = self.slider("fx-hp-hz", sl, fx.high_pass_hz - 40.0, 260.0, true);
                        if let Some(v) = v {
                            push(self, FxSet::HighPassHz(v + 40.0));
                        }
                        format!("{} Hz", (self.held(id("fx-hp-hz"), fx.high_pass_hz - 40.0) + 40.0).round())
                    }
                    1 => {
                        let v = self.slider("fx-gate-db", sl, fx.gate_db + 80.0, 70.0, !fx.gate_auto);
                        if let Some(v) = v {
                            push(self, FxSet::GateDb(v - 80.0));
                        }
                        if fx.gate_auto {
                            self.text(self.s.gate_auto, x + w - 4.0, sl.cy(), 13.0, Weight::Semi, p.primary, Align::Right);
                            String::new()
                        } else {
                            format!("{} dB", (self.held(id("fx-gate-db"), fx.gate_db + 80.0) - 80.0).round())
                        }
                    }
                    _ => {
                        let v = self.slider("fx-comp-amount", sl, fx.comp_amount(), 1.0, true);
                        if let Some(v) = v {
                            push(self, FxSet::CompAmount(v));
                        }
                        format!("{}%", (self.held(id("fx-comp-amount"), fx.comp_amount()) * 100.0).round())
                    }
                };
                self.text(&text, x + w - 4.0, sl.cy(), 13.0, Weight::Semi, p.primary, Align::Right);
                if i == 1 && on {
                    self.gate_marker(sl, fx);
                }
                self.cv.set_alpha(before);
            } else {
                // The suppressor's strength.
                let sl = Rect::new(x + 6.0, y + row_h / 2.0 + 2.0, w - 12.0 - 70.0, 22.0);
                self.text(self.s.fx_strength, x + 6.0, y + row_h / 2.0 - 12.0, 13.0, Weight::Semi, p.on_surface, Align::Left);
                self.tip(id("fx-strength-tip"), Rect::new(x, y, w, row_h), self.s.fx_strength_hint);
                if let Some(v) = self.slider("fx-strength", sl, fx.strength, 1.0, true) {
                    push(self, FxSet::Strength(v));
                }
                let shown = self.held(id("fx-strength"), fx.strength);
                self.text(&format!("{}%", (shown * 100.0).round()), x + w - 4.0, sl.cy(), 13.0, Weight::Semi, p.primary, Align::Right);
            }
        }
    }

    /// A mark along the gate's slider showing the volume now.
    fn gate_marker(&mut self, sl: Rect, fx: &Fx) {
        let p = self.pal;
        let level_db = self.level_db();
        let t = along(level_db, -80.0, -10.0);
        let mx = sl.x + t * sl.w;
        let limit = if fx.gate_auto { self.snap.gate_db } else { fx.gate_db };
        self.cv.fill_rrect(Rect::new(mx - 1.5, sl.y - 4.0, 3.0, sl.h + 8.0), 1.5, if level_db >= limit { p.on_surface } else { p.outline });
    }

    /// The volume of the sound as it goes into the treatment, in dB.
    fn level_db(&self) -> f32 {
        let l = self.snap.levels[2];
        if l == 0 {
            -90.0
        } else {
            40.0 * (l as f32 / 64.0).log10()
        }
    }

    // ----- advanced ----------------------------------------------------------------------------

    fn audio_advanced(&mut self, body: Rect, fx: &Fx) {
        let p = self.pal;
        // The tabs.
        let names = [self.s.eq_title, self.s.fx_gate, self.s.fx_comp, self.s.tab_suppressor];
        let mut x = body.x;
        for (i, name) in names.iter().enumerate() {
            let w = self.cv.text_width(name, 13.5, Weight::Semi) + 36.0;
            let pill = Rect::new(x, body.y, w, 36.0);
            let selected = self.ui.audio_tab == i as u8;
            let wid = id(&format!("fx-tab{i}"));
            let (hover, clicked) = self.click_area(wid, pill, true);
            let t = self.anim(wid, selected as u8 as f32);
            let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
            let bg = lerp(p.card_high, p.primary_container, t);
            let fg = lerp(p.on_surface_variant, p.on_primary_container, t);
            let k = 1.0 - 0.05 * press;
            let rr = Rect::new(pill.cx() - pill.w * k / 2.0, pill.cy() - pill.h * k / 2.0, pill.w * k, pill.h * k);
            self.cv.fill_rrect(rr, 18.0 - 4.0 * t, bg);
            if hover {
                self.overlay(rr, 18.0 - 4.0 * t, 14);
            }
            self.text(name, rr.cx(), rr.cy(), 13.5, Weight::Semi, fg, Align::Center);
            if clicked {
                self.ui.audio_tab = i as u8;
            }
            x += w + 8.0;
        }
        let panel = Rect::new(body.x, body.y + 36.0 + GAP, body.w, body.bottom() - body.y - 36.0 - GAP);
        match self.ui.audio_tab {
            0 => self.eq_tab(panel, fx),
            1 => self.gate_tab(panel, fx),
            2 => self.comp_tab(panel, fx),
            _ => self.suppressor_tab(panel, fx),
        }
    }

    /// A setting with its name and value above a slider. `log` spreads it by ratio instead of by
    /// amount (for frequencies and times).
    fn param(&mut self, name: &str, r: Rect, label: &str, value: f32, min: f32, max: f32, log: bool, text: fn(f32) -> String, enabled: bool) -> Option<f32> {
        let p = self.pal;
        let a = self.dim(enabled);
        let to_t = |v: f32| if log { (v / min).ln() / (max / min).ln() } else { (v - min) / (max - min) };
        let from_t = |t: f32| if log { min * (max / min).powf(t.clamp(0.0, 1.0)) } else { min + t.clamp(0.0, 1.0) * (max - min) };
        let sl = Rect::new(r.x + 2.0, r.y + 26.0, r.w - 4.0, 22.0);
        let changed = self.slider(name, sl, to_t(value).clamp(0.0, 1.0), 1.0, enabled).map(from_t);
        let shown = from_t(self.held(id(name), to_t(value).clamp(0.0, 1.0)));
        self.text(label, r.x + 2.0, r.y + 10.0, 13.0, Weight::Regular, with_alpha(p.on_surface_variant, a), Align::Left);
        self.text(&text(shown), r.right() - 2.0, r.y + 10.0, 13.0, Weight::Semi, with_alpha(p.primary, a), Align::Right);
        changed
    }

    // ----- the equalizer -----------------------------------------------------------------------

    fn eq_tab(&mut self, panel: Rect, fx: &Fx) {
        let p = self.pal;
        let strip_h = 128.0;
        let graph_card = Rect::new(panel.x, panel.y, panel.w, panel.h - strip_h - GAP);
        let strip = Rect::new(panel.x, graph_card.bottom() + GAP, panel.w, strip_h);
        self.card(graph_card);
        self.card(strip);
        self.ui.spectrum_wanted = true;

        let g = Rect::new(graph_card.x + 46.0, graph_card.y + 16.0, graph_card.w - 46.0 - 22.0, graph_card.h - 16.0 - 34.0);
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
        if self.ui.eq_sel >= bands.len() {
            self.ui.eq_sel = 0;
        }

        // The grid.
        let grid = with_alpha(p.outline, 60);
        for hz in [20.0f32, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0, 20000.0] {
            let x = fx_of(hz);
            self.cv.line(x, g.y, x, g.bottom(), 1.0, grid);
            let label = if hz >= 1000.0 { format!("{}k", hz / 1000.0) } else { format!("{hz}") };
            self.text(&label, x, g.bottom() + 16.0, 11.5, Weight::Regular, p.on_surface_variant, Align::Center);
        }
        for db in [-12.0f32, -6.0, 0.0, 6.0, 12.0] {
            let y = fy_of(db);
            self.cv.line(g.x, y, g.right(), y, if db == 0.0 { 1.6 } else { 1.0 }, if db == 0.0 { with_alpha(p.outline, 140) } else { grid });
            self.text(&format!("{db:+}").replace("+0", "0"), g.x - 8.0, y, 11.5, Weight::Regular, p.on_surface_variant, Align::Right);
        }

        // The spectrum of the sound, behind the curve.
        let bars = self.snap.spectrum.clone();
        if bars.len() == spectrum::BINS {
            let mut pts: Vec<(f32, f32)> = Vec::with_capacity(bars.len() + 2);
            pts.push((fx_of(spectrum::bin_hz(0)), g.bottom()));
            for (i, b) in bars.iter().enumerate() {
                let t = along(spectrum::byte_to_db(*b), SPEC_BOTTOM, SPEC_TOP);
                pts.push((fx_of(spectrum::bin_hz(i)), g.bottom() - t * g.h));
            }
            pts.push((fx_of(spectrum::bin_hz(bars.len() - 1)), g.bottom()));
            self.cv.fill_poly(&pts, with_alpha(p.primary, 46));
            self.cv.stroke_poly(&pts[1..pts.len() - 1], 1.2, with_alpha(p.primary, 120));
        }

        // The curve the equalizer makes (the rumble filter included).
        let shown = Fx { bands: bands.clone(), ..fx.clone() };
        let steps = 140;
        let mut curve: Vec<(f32, f32)> = Vec::with_capacity(steps + 1);
        for k in 0..=steps {
            let hz = 20.0 * 1000f32.powf(k as f32 / steps as f32);
            curve.push((fx_of(hz), fy_of(fx::curve_db(&shown, hz).clamp(-GRAPH_DB, GRAPH_DB))));
        }
        let mut area = curve.clone();
        area.push((g.right(), fy_of(0.0)));
        area.push((g.x, fy_of(0.0)));
        self.cv.fill_poly(&area, with_alpha(p.primary, 38));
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

        // The points. Pressing one selects it and drags it; the wheel over it changes its width.
        let wid = id("eq-node");
        let mouse = self.input.mouse;
        let in_graph = g.contains(mouse.0, mouse.1) || self.active_start == Some(wid);
        let pos_of = |b: &Band| (fx_of(b.hz), fy_of(if b.kind.has_gain() { b.gain } else { 0.0 }));
        let near = bands
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let (x, y) = pos_of(b);
                (i, ((x - mouse.0).powi(2) + (y - mouse.1).powi(2)).sqrt())
            })
            .filter(|(_, d)| *d < 14.0)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i);
        let dragging = self.active_start == Some(wid) && self.input.down;
        let released = self.active_start == Some(wid) && self.input.released;
        if in_graph && !self.modal {
            if near.is_some() {
                self.out.hand = true;
            }
            if self.input.pressed {
                if let Some(i) = near {
                    self.ui.eq_sel = i;
                    self.ui.active = Some(wid);
                }
            }
        }
        let sel = self.ui.eq_sel;
        let mut edit: Option<Band> = None;
        if (dragging || released) && sel < bands.len() {
            let mut b = bands[sel];
            b.hz = hz_of(mouse.0);
            if b.kind.has_gain() {
                b.gain = (db_of(mouse.1) * 2.0).round() / 2.0;
                if b.gain.abs() < 0.4 {
                    b.gain = 0.0;
                }
            }
            edit = Some(b);
        } else if in_graph && self.input.wheel != 0.0 && sel < bands.len() && (near.is_some() || g.contains(mouse.0, mouse.1)) {
            let target = near.unwrap_or(sel);
            self.ui.eq_sel = target;
            let mut b = bands[target];
            b.q = (b.q * (1.0 + 0.15 * self.input.wheel)).clamp(0.1, 10.0);
            edit = Some(b);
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

        // The default bands, in a corner of the graph.
        let std_btn = Rect::new(graph_card.right() - 22.0 - 82.0, graph_card.y + 4.0, 82.0, 26.0);
        if !fx.is_standard_layout() || fx.bands.iter().any(|b| b.gain.abs() > 0.05) {
            if self.text_button("eq-standard-adv", std_btn, self.s.band_default) {
                push(self, FxSet::EqStandard);
            }
        }

        // --- the band being edited
        let pad = 16.0;
        let Some(&b) = bands.get(self.ui.eq_sel) else {
            self.text(self.s.band_none, strip.x + pad + 6.0, strip.y + 32.0, 14.0, Weight::Regular, p.on_surface_variant, Align::Left);
            let add = Rect::new(strip.x + pad + 6.0, strip.y + 54.0, 110.0, 38.0);
            if self.button("eq-add", add, self.s.band_add, true) {
                push(self, FxSet::AddBand(Band::default()));
            }
            return;
        };
        let sel = self.ui.eq_sel;
        let btn_w = 96.0;
        let kinds = [self.s.kind_bell, self.s.kind_lowshelf, self.s.kind_highshelf, self.s.kind_highpass, self.s.kind_lowpass, self.s.kind_notch];
        let kinds_w = strip.w - 2.0 * pad - 2.0 * btn_w - 2.0 * 10.0 - 12.0;
        let kw = (kinds_w - 5.0 * 6.0) / 6.0;
        for (k, name) in kinds.iter().enumerate() {
            let pill = Rect::new(strip.x + pad + (kw + 6.0) * k as f32, strip.y + 14.0, kw, 32.0);
            let on = b.kind == BandKind::ALL[k];
            if self.button(&format!("band-kind{k}"), pill, name, on) && !on {
                let mut nb = b;
                nb.kind = BandKind::ALL[k];
                if matches!(nb.kind, BandKind::HighPass | BandKind::LowPass) {
                    nb.q = 0.707;
                }
                push(self, FxSet::Band(sel, nb));
            }
        }
        let remove = Rect::new(strip.right() - pad - btn_w, strip.y + 14.0, btn_w, 32.0);
        let add = Rect::new(remove.x - 10.0 - btn_w, strip.y + 14.0, btn_w, 32.0);
        if fx.bands.len() < fx::MAX_BANDS && self.button("eq-add", add, self.s.band_add, false) {
            push(self, FxSet::AddBand(Band::default()));
            self.ui.eq_sel = fx.bands.len();
        }
        if self.button("eq-remove", remove, self.s.band_remove, false) {
            push(self, FxSet::RemoveBand(sel));
            self.ui.eq_sel = sel.saturating_sub(1);
        }
        // Frequency, gain and width.
        let cols = if b.kind.has_gain() { 3.0 } else { 2.0 };
        let cw = (strip.w - 2.0 * pad - (cols - 1.0) * 22.0) / cols;
        let y = strip.y + 58.0;
        let freq = Rect::new(strip.x + pad, y, cw, 52.0);
        if let Some(v) = self.param(&format!("band-hz{sel}"), freq, self.s.p_freq, b.hz, 20.0, 20000.0, true, hz_text, true) {
            self.hold(id(&format!("bhz{sel}")), v);
            push(self, FxSet::Band(sel, Band { hz: v, ..b }));
        }
        let mut next = freq.right() + 22.0;
        if b.kind.has_gain() {
            let gain = Rect::new(next, y, cw, 52.0);
            if let Some(v) = self.param(&format!("band-gain{sel}"), gain, self.s.p_gain, b.gain, -fx::EQ_RANGE, fx::EQ_RANGE, false, db_text, true) {
                let v = (v * 2.0).round() / 2.0;
                self.hold(id(&format!("bgain{sel}")), v);
                push(self, FxSet::Band(sel, Band { gain: v, ..b }));
            }
            next = gain.right() + 22.0;
        }
        let q = Rect::new(next, y, cw, 52.0);
        if let Some(v) = self.param(&format!("band-q{sel}"), q, self.s.p_q, b.q, 0.1, 10.0, true, |q| format!("{}", format!("{q:.2}").replace('.', ",")), true) {
            self.hold(id(&format!("bq{sel}")), v);
            push(self, FxSet::Band(sel, Band { q: v, ..b }));
        }
    }

    // ----- the gate ----------------------------------------------------------------------------

    fn gate_tab(&mut self, panel: Rect, fx: &Fx) {
        let p = self.pal;
        let left_w = ((panel.w - GAP) * 0.62).round();
        let left = Rect::new(panel.x, panel.y, left_w, panel.h);
        let right = Rect::new(left.right() + GAP, panel.y, panel.w - left_w - GAP, panel.h);
        self.card(left);
        self.card(right);
        let pad = 18.0;
        let w = left.w - 2.0 * pad;
        let mut y = left.y + pad;
        if let Some(v) = self.toggle_tile("fx-gate-adv", Rect::new(left.x + pad, y, w, 44.0), self.s.fx_gate, TileIcon::Gate, fx.gate_on, true) {
            push(self, FxSet::GateOn(v));
        }
        y += 44.0 + 10.0;
        let auto = Rect::new(left.x + pad, y, w, 38.0);
        self.tip(id("gate-auto-tip"), auto, self.s.gate_auto_hint);
        if let Some(v) = self.switch_row("gate-auto", auto, self.s.gate_auto, fx.gate_auto, fx.gate_on) {
            push(self, FxSet::GateAuto(v));
        }
        y += 38.0 + 6.0;
        let auto_on = self.held(id("gate-auto"), fx.gate_auto as u8 as f32) > 0.5;
        let row = |y: f32| Rect::new(left.x + pad, y, w, 50.0);
        let on = fx.gate_on;
        let before = self.cv.alpha();
        if !on {
            self.cv.set_alpha(before * 0.55);
        }
        if auto_on {
            if let Some(v) = self.param("gate-margin", row(y), self.s.gate_margin, fx.gate_margin_db, 3.0, 24.0, false, |v| format!("+{} dB", v.round()), true) {
                push(self, FxSet::GateMargin(v));
            }
        } else if let Some(v) = self.param("gate-db", row(y), self.s.gate_level, fx.gate_db, -80.0, -10.0, false, |v| format!("{} dB", v.round()), true) {
            push(self, FxSet::GateDb(v));
        }
        y += 50.0;
        if let Some(v) = self.param("gate-attack", row(y), self.s.gate_attack, fx.gate_attack_ms, 0.5, 50.0, true, ms_text, true) {
            push(self, FxSet::GateAttack(v));
        }
        y += 50.0;
        if let Some(v) = self.param("gate-hold", row(y), self.s.gate_hold, fx.gate_hold_ms, 0.0, 1000.0, false, ms_text, true) {
            push(self, FxSet::GateHold(v));
        }
        y += 50.0;
        if let Some(v) = self.param("gate-release", row(y), self.s.gate_release, fx.gate_release_ms, 10.0, 1000.0, true, ms_text, true) {
            push(self, FxSet::GateRelease(v));
        }
        y += 50.0;
        if let Some(v) = self.param("gate-range", row(y), self.s.gate_range, fx.gate_range_db, -80.0, -6.0, false, |v| format!("{} dB", v.round()), true) {
            push(self, FxSet::GateRange(v));
        }
        self.cv.set_alpha(before);

        // --- the meter: the volume now against the level where the gate closes
        self.text(self.s.meter_now, right.cx(), right.y + 28.0, 14.0, Weight::Semi, p.on_surface, Align::Center);
        let m = Rect::new(right.cx() - 28.0, right.y + 56.0, 56.0, right.h - 56.0 - 70.0);
        self.cv.fill_rrect(m, 14.0, p.secondary_container);
        let level = self.level_db();
        let limit = if fx.gate_auto { self.snap.gate_db } else { fx.gate_db };
        let open = level >= limit;
        let fill = along(level, -80.0, 0.0);
        let fh = (fill * m.h).max(0.0);
        if fh > 1.0 {
            self.cv.fill_rrect(Rect::new(m.x, m.bottom() - fh, m.w, fh), 14.0_f32.min(fh / 2.0), if open || !fx.gate_on { p.primary } else { p.outline });
        }
        let ty = m.bottom() - along(limit, -80.0, 0.0) * m.h;
        if fx.gate_on {
            self.cv.fill_rrect(Rect::new(m.x - 10.0, ty - 1.5, m.w + 20.0, 3.0), 1.5, p.on_surface);
            self.text(&format!("{} dB", limit.round()), m.right() + 14.0, ty, 12.0, Weight::Semi, p.on_surface, Align::Left);
        }
        for db in [0.0f32, -20.0, -40.0, -60.0, -80.0] {
            let y = m.bottom() - along(db, -80.0, 0.0) * m.h;
            self.text(&format!("{db}"), m.x - 8.0, y, 11.0, Weight::Regular, p.on_surface_variant, Align::Right);
        }
        if fx.gate_on {
            self.text(if open { self.s.gate_open } else { self.s.gate_closed }, right.cx(), right.bottom() - 32.0, 14.0, Weight::Semi, if open { p.primary } else { p.on_surface_variant }, Align::Center);
        }
    }

    // ----- the compressor ----------------------------------------------------------------------

    fn comp_tab(&mut self, panel: Rect, fx: &Fx) {
        let p = self.pal;
        let left_w = ((panel.w - GAP) * 0.58).round();
        let left = Rect::new(panel.x, panel.y, left_w, panel.h);
        let right = Rect::new(left.right() + GAP, panel.y, panel.w - left_w - GAP, panel.h);
        self.card(left);
        self.card(right);
        let pad = 18.0;
        let w = left.w - 2.0 * pad;
        let mut y = left.y + pad;
        if let Some(v) = self.toggle_tile("fx-comp-adv", Rect::new(left.x + pad, y, w, 44.0), self.s.fx_comp, TileIcon::Compress, fx.comp_on, true) {
            push(self, FxSet::CompOn(v));
        }
        y += 44.0 + 8.0;
        let row = |y: f32| Rect::new(left.x + pad, y, w, 50.0);
        let before = self.cv.alpha();
        if !fx.comp_on {
            self.cv.set_alpha(before * 0.55);
        }
        if let Some(v) = self.param("comp-threshold", row(y), self.s.comp_threshold, fx.comp_threshold_db, -50.0, -3.0, false, |v| format!("{} dB", v.round()), true) {
            push(self, FxSet::CompThreshold(v));
        }
        y += 50.0;
        if let Some(v) = self.param("comp-ratio", row(y), self.s.comp_ratio, fx.comp_ratio, 1.0, 20.0, true, |v| format!("{}:1", format!("{v:.1}").replace('.', ",")), true) {
            push(self, FxSet::CompRatio(v));
        }
        y += 50.0;
        if let Some(v) = self.param("comp-attack", row(y), self.s.gate_attack, fx.comp_attack_ms, 0.5, 100.0, true, ms_text, true) {
            push(self, FxSet::CompAttack(v));
        }
        y += 50.0;
        if let Some(v) = self.param("comp-release", row(y), self.s.gate_release, fx.comp_release_ms, 10.0, 1000.0, true, ms_text, true) {
            push(self, FxSet::CompRelease(v));
        }
        y += 50.0;
        // The lift after compressing: worked out, or chosen.
        let auto_row = Rect::new(left.x + pad, y, w, 36.0);
        let manual = fx.comp_makeup_db.is_some();
        if let Some(v) = self.switch_row("comp-makeup-auto", auto_row, self.s.comp_makeup_auto, !manual, fx.comp_on) {
            push(self, FxSet::CompMakeup(if v { None } else { Some(fx.makeup_db().round()) }));
        }
        y += 38.0;
        if let Some(v) = self.param("comp-makeup", row(y), self.s.comp_makeup, fx.makeup_db(), 0.0, 24.0, false, |v| format!("+{} dB", v.round()), manual) {
            push(self, FxSet::CompMakeup(Some(v)));
        }
        self.cv.set_alpha(before);

        // --- what the compressor does: the level that comes out for each level that goes in
        let g = Rect::new(right.x + 44.0, right.y + 24.0, right.w - 44.0 - 24.0, right.h - 24.0 - 44.0);
        self.cv.fill_rrect(g, 12.0, with_alpha(p.secondary_container, 120));
        let to_x = |db: f32| g.x + along(db, -60.0, 0.0) * g.w;
        let to_y = |db: f32| g.bottom() - along(db, -60.0, 0.0) * g.h;
        for db in [-60.0f32, -40.0, -20.0, 0.0] {
            self.text(&format!("{db}"), to_x(db), g.bottom() + 14.0, 11.0, Weight::Regular, p.on_surface_variant, Align::Center);
            self.text(&format!("{db}"), g.x - 8.0, to_y(db), 11.0, Weight::Regular, p.on_surface_variant, Align::Right);
        }
        self.cv.line(to_x(-60.0), to_y(-60.0), to_x(0.0), to_y(0.0), 1.2, with_alpha(p.outline, 130));
        let makeup = if fx.comp_on { fx.makeup_db() } else { 0.0 };
        let (thr, ratio) = (fx.comp_threshold_db, fx.comp_ratio.max(1.0));
        let out_of = |x: f32| if !fx.comp_on { x } else if x <= thr { x + makeup } else { thr + (x - thr) / ratio + makeup };
        let pts: Vec<(f32, f32)> = (0..=60).map(|k| {
            let x = -60.0 + k as f32;
            (to_x(x), to_y(out_of(x).clamp(-60.0, 0.0)))
        }).collect();
        self.cv.stroke_poly(&pts, 2.6, p.primary);
        // The level of the sound now, on the curve.
        let lv = self.level_db().clamp(-60.0, 0.0);
        self.cv.fill_circle(to_x(lv), to_y(out_of(lv).clamp(-60.0, 0.0)), 5.0, p.on_surface);
    }

    // ----- the suppressor ----------------------------------------------------------------------

    fn suppressor_tab(&mut self, panel: Rect, fx: &Fx) {
        let p = self.pal;
        self.card(panel);
        let pad = 26.0;
        self.text(self.s.fx_strength, panel.x + pad, panel.y + 34.0, 16.0, Weight::Semi, p.on_surface, Align::Left);
        let lines = self.cv.wrap(self.s.supp_hint, panel.w - 2.0 * pad, 13.5, Weight::Regular);
        for (k, line) in lines.iter().enumerate() {
            self.text(line, panel.x + pad, panel.y + 66.0 + 20.0 * k as f32, 13.5, Weight::Regular, p.on_surface_variant, Align::Left);
        }
        let y = panel.y + 66.0 + 20.0 * lines.len() as f32 + 24.0;
        let sl = Rect::new(panel.x + pad, y, panel.w - 2.0 * pad - 80.0, 28.0);
        if let Some(v) = self.slider("fx-strength-adv", sl, fx.strength, 1.0, true) {
            push(self, FxSet::Strength(v));
        }
        let shown = self.held(id("fx-strength-adv"), fx.strength);
        self.text(&format!("{}%", (shown * 100.0).round()), panel.right() - pad, sl.cy(), 15.0, Weight::Semi, p.primary, Align::Right);
    }
}

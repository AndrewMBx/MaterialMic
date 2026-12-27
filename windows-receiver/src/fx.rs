//! The audio treatment done on the PC after the noise suppressor: a rumble filter, a parametric
//! equalizer (up to eight bands), a noise gate (with an automatic mode that follows the noise of the
//! room) and a compressor. Everything is off by default, and with everything off the sound passes
//! through untouched.

use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// The most bands the equalizer can have.
pub const MAX_BANDS: usize = 8;
/// The most a band lifts or cuts (dB).
pub const EQ_RANGE: f32 = 18.0;
/// The centers of the five bands the simple equalizer starts with.
pub const EQ_HZ: [f32; 5] = [100.0, 320.0, 1000.0, 3200.0, 9000.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BandKind {
    Bell,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
    Notch,
}

impl BandKind {
    pub const ALL: [BandKind; 6] = [BandKind::Bell, BandKind::LowShelf, BandKind::HighShelf, BandKind::HighPass, BandKind::LowPass, BandKind::Notch];

    /// Whether the band's height (gain) means something for this kind.
    pub fn has_gain(self) -> bool {
        matches!(self, BandKind::Bell | BandKind::LowShelf | BandKind::HighShelf)
    }
}

/// One band of the equalizer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Band {
    pub kind: BandKind,
    pub hz: f32,
    /// dB; ignored by the filters that only cut (high pass, low pass, notch).
    pub gain: f32,
    /// How narrow it is: higher is narrower.
    pub q: f32,
    pub on: bool,
}

impl Default for Band {
    fn default() -> Self {
        Self { kind: BandKind::Bell, hz: 1000.0, gain: 0.0, q: 1.0, on: true }
    }
}

impl Band {
    pub fn new(kind: BandKind, hz: f32, gain: f32) -> Self {
        Self { kind, hz, gain, q: if matches!(kind, BandKind::HighPass | BandKind::LowPass) { 0.707 } else { 1.0 }, on: true }
    }

    pub(crate) fn clamped(mut self) -> Self {
        self.hz = self.hz.clamp(20.0, 20_000.0);
        self.gain = self.gain.clamp(-EQ_RANGE, EQ_RANGE);
        self.q = self.q.clamp(0.1, 10.0);
        self
    }

    /// The simple equalizer's five bands: a shelf at each end and three bells.
    pub fn standard() -> Vec<Band> {
        vec![
            Band::new(BandKind::LowShelf, EQ_HZ[0], 0.0),
            Band::new(BandKind::Bell, EQ_HZ[1], 0.0),
            Band::new(BandKind::Bell, EQ_HZ[2], 0.0),
            Band::new(BandKind::Bell, EQ_HZ[3], 0.0),
            Band::new(BandKind::HighShelf, EQ_HZ[4], 0.0),
        ]
    }
}

/// The three parts of the advanced treatment that have ready-made and saved settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Part {
    Eq,
    Gate,
    Comp,
    /// The whole treatment: the rumble filter, the equalizer, the gate and the compressor.
    All,
}

/// An equalizer setting: the bands.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqSet {
    pub bands: Vec<Band>,
}

/// A gate setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GateSet {
    pub auto: bool,
    pub db: f32,
    pub margin: f32,
    pub attack: f32,
    pub hold: f32,
    pub release: f32,
    pub range: f32,
}

/// A compressor setting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompSet {
    pub threshold: f32,
    pub ratio: f32,
    pub attack: f32,
    pub release: f32,
    pub makeup: Option<f32>,
}

/// The whole treatment as one setting: the rumble filter, the equalizer, the gate, the compressor, how much
/// of the suppressor's work is kept and the strong engine (only the page's mode is left out).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AllSet {
    /// How much of the suppressor's work is kept. Settings saved before this was kept have none (`None`:
    /// loading them leaves the strength as it is).
    #[serde(default)]
    pub strength: Option<f32>,
    /// Whether the strong engine does the cleaning. Settings saved before this was kept, or by the light version
    /// (which does not have it), have none: loading them leaves the engine as it is.
    #[serde(default)]
    pub deep: Option<bool>,
    pub high_pass: bool,
    pub high_pass_hz: f32,
    pub eq_on: bool,
    pub eq: EqSet,
    pub gate_on: bool,
    pub gate: GateSet,
    pub comp_on: bool,
    pub comp: CompSet,
}

impl AllSet {
    /// The same setting (one saved before the strength was kept has none, so that is not compared; the strong
    /// engine is not compared either where this version does not have it).
    pub fn same_as(&self, now: &AllSet) -> bool {
        let mut saved = self.clone();
        if saved.strength.is_none() {
            saved.strength = now.strength;
        }
        if saved.deep.is_none() || !cfg!(feature = "deep") {
            saved.deep = now.deep;
        }
        saved == *now
    }
}

/// A setting the person saved, with its name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Named<T> {
    pub name: String,
    pub set: T,
}

/// How many settings of each part can be saved, and how long a name can be.
pub const MAX_SAVED: usize = 8;
pub const MAX_NAME: usize = 32;

/// The settings the person saved (they stay when everything else is set back).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub eq: Vec<Named<EqSet>>,
    pub gate: Vec<Named<GateSet>>,
    pub comp: Vec<Named<CompSet>>,
    pub all: Vec<Named<AllSet>>,
}

impl Saved {
    /// Gives a saved setting another name (at most `MAX_NAME` letters; an empty name changes nothing).
    pub fn rename(&mut self, part: Part, i: usize, name: &str) {
        let name: String = name.trim().chars().take(MAX_NAME).collect();
        if name.is_empty() {
            return;
        }
        match part {
            Part::Eq => self.eq.get_mut(i).map(|n| n.name = name),
            Part::Gate => self.gate.get_mut(i).map(|n| n.name = name),
            Part::Comp => self.comp.get_mut(i).map(|n| n.name = name),
            Part::All => self.all.get_mut(i).map(|n| n.name = name),
        };
    }

    pub fn is_empty(&self) -> bool {
        self.eq.is_empty() && self.gate.is_empty() && self.comp.is_empty() && self.all.is_empty()
    }

    pub fn count(&self, part: Part) -> usize {
        match part {
            Part::Eq => self.eq.len(),
            Part::Gate => self.gate.len(),
            Part::Comp => self.comp.len(),
            Part::All => self.all.len(),
        }
    }

    pub fn names(&self, part: Part) -> Vec<String> {
        match part {
            Part::Eq => self.eq.iter().map(|n| n.name.clone()).collect(),
            Part::Gate => self.gate.iter().map(|n| n.name.clone()).collect(),
            Part::Comp => self.comp.iter().map(|n| n.name.clone()).collect(),
            Part::All => self.all.iter().map(|n| n.name.clone()).collect(),
        }
    }
}

/// Which setting a part has now: one of the ready-made ones, or one the person saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Ready(usize),
    Saved(usize),
}

/// What the person chose in the audio tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fx {
    /// The page shows every control (true) or only the simple ones.
    pub advanced: bool,
    /// The treatment as a whole: off, the sound goes through as it is and the settings are kept.
    pub enabled: bool,
    /// How much of the suppressor's work is kept (1: all of it, 0: the sound as it came).
    pub strength: f32,
    /// Experimental: DeepFilterNet3 does the cleaning instead of RNNoise (heavier on the processor).
    pub deep: bool,
    pub high_pass: bool,
    /// Where the rumble filter starts (Hz).
    pub high_pass_hz: f32,
    pub eq_on: bool,
    pub bands: Vec<Band>,
    pub gate_on: bool,
    /// Below this level (dB, 0 is the loudest there can be) the sound is brought down.
    pub gate_db: f32,
    /// The level follows the noise of the room instead: `gate_margin_db` above it.
    pub gate_auto: bool,
    pub gate_margin_db: f32,
    pub gate_attack_ms: f32,
    pub gate_hold_ms: f32,
    pub gate_release_ms: f32,
    /// How far down the gate brings the sound (dB, negative).
    pub gate_range_db: f32,
    pub comp_on: bool,
    pub comp_threshold_db: f32,
    pub comp_ratio: f32,
    pub comp_attack_ms: f32,
    pub comp_release_ms: f32,
    /// The loudness lifted back after compressing; `None` picks what keeps the voice as loud.
    pub comp_makeup_db: Option<f32>,
    /// The settings the person saved for the equalizer, the gate and the compressor.
    pub saved: Saved,
}

impl Default for Fx {
    fn default() -> Self {
        let mut fx = Self {
            advanced: false,
            enabled: true,
            strength: 1.0,
            deep: false,
            high_pass: false,
            high_pass_hz: 90.0,
            eq_on: false,
            bands: Band::standard(),
            gate_on: false,
            gate_db: -50.0,
            gate_auto: false,
            gate_margin_db: 9.0,
            gate_attack_ms: 4.0,
            gate_hold_ms: 250.0,
            gate_release_ms: 150.0,
            gate_range_db: -30.0,
            comp_on: false,
            comp_threshold_db: -18.0,
            comp_ratio: 3.0,
            comp_attack_ms: 8.0,
            comp_release_ms: 180.0,
            comp_makeup_db: None,
            saved: Saved::default(),
        };
        fx.set_comp_amount(0.4);
        fx
    }
}

/// One change the window asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FxSet {
    Advanced(bool),
    /// The whole treatment on or off. Turning it on with nothing set picks the first ready-made one.
    Enabled(bool),
    Strength(f32),
    /// Strong isolation (DeepFilterNet3) on or off.
    Deep(bool),
    HighPass(bool),
    HighPassHz(f32),
    EqOn(bool),
    /// A simple band slider: the gain of band `i` of the standard layout.
    Eq(usize, f32),
    EqFlat,
    /// Back to the five standard bands (flat).
    EqStandard,
    Band(usize, Band),
    AddBand(Band),
    RemoveBand(usize),
    GateOn(bool),
    GateDb(f32),
    GateAuto(bool),
    GateMargin(f32),
    GateAttack(f32),
    GateHold(f32),
    GateRelease(f32),
    GateRange(f32),
    CompOn(bool),
    /// The simple slider: sets the threshold, ratio and makeup together.
    CompAmount(f32),
    CompThreshold(f32),
    CompRatio(f32),
    CompAttack(f32),
    CompRelease(f32),
    CompMakeup(Option<f32>),
    Preset(u8),
    /// A ready-made setting of one part (the equalizer, the gate or the compressor).
    Ready(Part, usize),
    /// A setting the person saved.
    Load(Part, usize),
    /// Keeps what a part has now. It gets a number as its name ("1", "2", ...): the window writes
    /// "My setting 1" in the language it is in, and asks for a name of the person's own.
    Save(Part),
    /// Puts what a part has now into a setting that was saved (it keeps its name).
    Update(Part, usize),
    Delete(Part, usize),
    /// Nothing set (the suppressor's strength and the page's mode stay): a ready-made setting taken back.
    Clear,
    Reset,
}

/// The ready-made equalizer settings (their names are in the strings, in the same order).
pub fn eq_presets() -> Vec<EqSet> {
    let b = |kind, hz, gain| Band::new(kind, hz, gain);
    let q = |kind, hz, gain, q| Band { q, ..Band::new(kind, hz, gain) };
    use BandKind::*;
    vec![
        // Flat
        EqSet { bands: Band::standard() },
        // Clear voice: no rumble, less mud, a little presence and air.
        EqSet { bands: vec![b(HighPass, 80.0, 0.0), q(Bell, 250.0, -2.5, 1.0), q(Bell, 3000.0, 3.0, 0.9), b(HighShelf, 9000.0, 2.0)] },
        // More presence: for a dull or distant sound.
        EqSet { bands: vec![b(HighPass, 70.0, 0.0), q(Bell, 400.0, -3.0, 1.2), q(Bell, 2500.0, 4.0, 0.8), b(HighShelf, 8000.0, 3.0)] },
        // Call: only what a conversation needs.
        EqSet { bands: vec![b(HighPass, 150.0, 0.0), q(Bell, 2000.0, 3.0, 0.9), b(HighShelf, 6000.0, -3.0)] },
    ]
}

/// The ready-made gate settings: soft, normal and strong.
pub fn gate_presets() -> Vec<GateSet> {
    let g = |margin, attack, hold, release, range| GateSet { auto: true, db: -50.0, margin, attack, hold, release, range };
    vec![g(6.0, 6.0, 300.0, 250.0, -12.0), g(9.0, 4.0, 250.0, 150.0, -30.0), g(12.0, 3.0, 180.0, 120.0, -50.0)]
}

/// The ready-made compressor settings: light, voice and strong.
pub fn comp_presets() -> Vec<CompSet> {
    let c = |threshold, ratio, attack, release| CompSet { threshold, ratio, attack, release, makeup: None };
    vec![c(-22.0, 2.0, 15.0, 200.0), c(-24.0, 3.0, 10.0, 150.0), c(-30.0, 6.0, 5.0, 90.0)]
}

/// The ready-made settings: (name in Portuguese, name in English).
pub const PRESETS: [(&str, &str); 4] = [("Voz clara", "Clear voice"), ("Podcast", "Podcast"), ("Chamada", "Call"), ("Ambiente barulhento", "Noisy room")];

impl Fx {
    /// True when nothing here changes the sound.
    pub fn is_neutral(&self) -> bool {
        !self.high_pass && !(self.eq_on && self.bands.iter().any(|b| b.on)) && !self.gate_on && !self.comp_on
    }

    /// True when the treatment is on and something in it changes the sound.
    pub fn active(&self) -> bool {
        self.enabled && !self.is_neutral()
    }

    /// True when the bands are the five the simple equalizer shows.
    pub fn is_standard_layout(&self) -> bool {
        let std = Band::standard();
        self.bands.len() == std.len() && self.bands.iter().zip(&std).all(|(a, b)| a.kind == b.kind && (a.hz - b.hz).abs() < 0.5 && a.on)
    }

    /// How strongly the compressor works, 0 to 1, as the simple slider shows it.
    pub fn comp_amount(&self) -> f32 {
        ((self.comp_ratio - 1.5) / 4.5).clamp(0.0, 1.0)
    }

    pub fn set_comp_amount(&mut self, amount: f32) {
        let a = amount.clamp(0.0, 1.0);
        self.comp_threshold_db = -14.0 - 10.0 * a;
        self.comp_ratio = 1.5 + 4.5 * a;
        self.comp_makeup_db = None;
    }

    /// The lift after compressing, from the setting or worked out to keep the voice as loud.
    pub fn makeup_db(&self) -> f32 {
        self.comp_makeup_db.unwrap_or_else(|| (self.comp_threshold_db.abs() * (1.0 - 1.0 / self.comp_ratio.max(1.0))) * 0.6)
    }

    /// A tidy value for each field (what a settings file could hold may be anything).
    pub fn clamped(mut self) -> Self {
        self.strength = self.strength.clamp(0.0, 1.0);
        self.high_pass_hz = self.high_pass_hz.clamp(40.0, 300.0);
        self.bands = self.bands.iter().map(|b| b.clamped()).take(MAX_BANDS).collect();
        self.gate_db = self.gate_db.clamp(-80.0, -10.0);
        self.gate_margin_db = self.gate_margin_db.clamp(3.0, 24.0);
        self.gate_attack_ms = self.gate_attack_ms.clamp(0.5, 50.0);
        self.gate_hold_ms = self.gate_hold_ms.clamp(0.0, 1000.0);
        self.gate_release_ms = self.gate_release_ms.clamp(10.0, 1000.0);
        self.gate_range_db = self.gate_range_db.clamp(-80.0, -6.0);
        self.comp_threshold_db = self.comp_threshold_db.clamp(-50.0, -3.0);
        self.comp_ratio = self.comp_ratio.clamp(1.0, 20.0);
        self.comp_attack_ms = self.comp_attack_ms.clamp(0.5, 100.0);
        self.comp_release_ms = self.comp_release_ms.clamp(10.0, 1000.0);
        self.comp_makeup_db = self.comp_makeup_db.map(|v| v.clamp(0.0, 24.0));
        self.saved.eq.truncate(MAX_SAVED);
        self.saved.gate.truncate(MAX_SAVED);
        self.saved.comp.truncate(MAX_SAVED);
        for n in &mut self.saved.eq {
            n.set.bands = n.set.bands.iter().map(|b| b.clamped()).take(MAX_BANDS).collect();
        }
        self.saved.all.truncate(MAX_SAVED);
        for n in &mut self.saved.all {
            n.set.high_pass_hz = n.set.high_pass_hz.clamp(40.0, 300.0);
            n.set.eq.bands = n.set.eq.bands.iter().map(|b| b.clamped()).take(MAX_BANDS).collect();
            n.set.gate.db = n.set.gate.db.clamp(-80.0, -10.0);
            n.set.gate.margin = n.set.gate.margin.clamp(3.0, 24.0);
            n.set.gate.attack = n.set.gate.attack.clamp(0.5, 50.0);
            n.set.gate.hold = n.set.gate.hold.clamp(0.0, 1000.0);
            n.set.gate.release = n.set.gate.release.clamp(10.0, 1000.0);
            n.set.gate.range = n.set.gate.range.clamp(-80.0, -6.0);
            n.set.comp.threshold = n.set.comp.threshold.clamp(-50.0, -3.0);
            n.set.comp.ratio = n.set.comp.ratio.clamp(1.0, 20.0);
            n.set.comp.attack = n.set.comp.attack.clamp(0.5, 100.0);
            n.set.comp.release = n.set.comp.release.clamp(10.0, 1000.0);
            n.set.comp.makeup = n.set.comp.makeup.map(|v| v.clamp(0.0, 24.0));
        }
        for n in &mut self.saved.gate {
            n.set.db = n.set.db.clamp(-80.0, -10.0);
            n.set.margin = n.set.margin.clamp(3.0, 24.0);
            n.set.attack = n.set.attack.clamp(0.5, 50.0);
            n.set.hold = n.set.hold.clamp(0.0, 1000.0);
            n.set.release = n.set.release.clamp(10.0, 1000.0);
            n.set.range = n.set.range.clamp(-80.0, -6.0);
        }
        for n in &mut self.saved.comp {
            n.set.threshold = n.set.threshold.clamp(-50.0, -3.0);
            n.set.ratio = n.set.ratio.clamp(1.0, 20.0);
            n.set.attack = n.set.attack.clamp(0.5, 100.0);
            n.set.release = n.set.release.clamp(10.0, 1000.0);
            n.set.makeup = n.set.makeup.map(|v| v.clamp(0.0, 24.0));
        }
        self
    }

    pub fn apply(&mut self, change: FxSet) {
        // Changing any setting is asking for the treatment, so it comes on with it.
        if !matches!(change, FxSet::Advanced(_) | FxSet::Enabled(_) | FxSet::Reset | FxSet::Save(..) | FxSet::Delete(..)) {
            self.enabled = true;
        }
        match change {
            FxSet::Advanced(v) => self.advanced = v,
            FxSet::Enabled(v) => {
                self.enabled = v;
                if v && self.is_neutral() {
                    self.preset(0);
                }
            }
            FxSet::Strength(v) => self.strength = v,
            FxSet::Deep(v) => self.deep = v,
            FxSet::HighPass(v) => self.high_pass = v,
            FxSet::HighPassHz(v) => self.high_pass_hz = v,
            FxSet::EqOn(v) => self.eq_on = v,
            FxSet::Eq(band, v) => {
                if self.is_standard_layout() {
                    if let Some(b) = self.bands.get_mut(band) {
                        b.gain = v;
                    }
                    self.eq_on = true;
                }
            }
            FxSet::EqFlat => {
                for b in &mut self.bands {
                    b.gain = 0.0;
                }
            }
            FxSet::EqStandard => self.bands = Band::standard(),
            FxSet::Band(i, band) => {
                if let Some(b) = self.bands.get_mut(i) {
                    *b = band;
                    self.eq_on = true;
                }
            }
            FxSet::AddBand(band) => {
                if self.bands.len() < MAX_BANDS {
                    self.bands.push(band);
                    self.eq_on = true;
                }
            }
            FxSet::RemoveBand(i) => {
                if i < self.bands.len() {
                    self.bands.remove(i);
                }
            }
            FxSet::GateOn(v) => self.gate_on = v,
            FxSet::GateDb(v) => self.gate_db = v,
            FxSet::GateAuto(v) => self.gate_auto = v,
            FxSet::GateMargin(v) => self.gate_margin_db = v,
            FxSet::GateAttack(v) => self.gate_attack_ms = v,
            FxSet::GateHold(v) => self.gate_hold_ms = v,
            FxSet::GateRelease(v) => self.gate_release_ms = v,
            FxSet::GateRange(v) => self.gate_range_db = v,
            FxSet::CompOn(v) => self.comp_on = v,
            FxSet::CompAmount(v) => self.set_comp_amount(v),
            FxSet::CompThreshold(v) => self.comp_threshold_db = v,
            FxSet::CompRatio(v) => self.comp_ratio = v,
            FxSet::CompAttack(v) => self.comp_attack_ms = v,
            FxSet::CompRelease(v) => self.comp_release_ms = v,
            FxSet::CompMakeup(v) => self.comp_makeup_db = v,
            FxSet::Preset(i) => self.preset(i),
            FxSet::Ready(part, i) => match part {
                Part::Eq => {
                    if let Some(s) = eq_presets().get(i) {
                        self.apply_eq(s);
                    }
                }
                Part::Gate => {
                    if let Some(s) = gate_presets().get(i) {
                        self.apply_gate(s);
                    }
                }
                Part::Comp => {
                    if let Some(s) = comp_presets().get(i) {
                        self.apply_comp(s);
                    }
                }
                Part::All => {
                    if i < PRESETS.len() {
                        self.preset(i as u8);
                    }
                }
            },
            FxSet::Load(part, i) => {
                match part {
                    Part::Eq => {
                        if let Some(n) = self.saved.eq.get(i).cloned() {
                            self.apply_eq(&n.set);
                        }
                    }
                    Part::Gate => {
                        if let Some(n) = self.saved.gate.get(i).cloned() {
                            self.apply_gate(&n.set);
                        }
                    }
                    Part::Comp => {
                        if let Some(n) = self.saved.comp.get(i).cloned() {
                            self.apply_comp(&n.set);
                        }
                    }
                    Part::All => {
                        if let Some(n) = self.saved.all.get(i).cloned() {
                            self.apply_all(&n.set);
                        }
                    }
                }
                // What a settings file holds may be anything.
                *self = std::mem::take(self).clamped();
            }
            FxSet::Save(part) => {
                let name = (self.saved.names(part).iter().filter_map(|n| n.parse::<u32>().ok()).max().unwrap_or(0) + 1).to_string();
                if self.saved.count(part) < MAX_SAVED {
                    match part {
                        Part::Eq => self.saved.eq.push(Named { name, set: self.eq_set() }),
                        Part::Gate => self.saved.gate.push(Named { name, set: self.gate_set() }),
                        Part::Comp => self.saved.comp.push(Named { name, set: self.comp_set() }),
                        Part::All => self.saved.all.push(Named { name, set: self.all_set() }),
                    }
                }
            }
            FxSet::Update(part, i) => match part {
                Part::Eq if i < self.saved.eq.len() => self.saved.eq[i].set = self.eq_set(),
                Part::Gate if i < self.saved.gate.len() => self.saved.gate[i].set = self.gate_set(),
                Part::Comp if i < self.saved.comp.len() => self.saved.comp[i].set = self.comp_set(),
                Part::All if i < self.saved.all.len() => self.saved.all[i].set = self.all_set(),
                _ => {}
            },
            FxSet::Delete(part, i) => match part {
                Part::Eq if i < self.saved.eq.len() => {
                    self.saved.eq.remove(i);
                }
                Part::Gate if i < self.saved.gate.len() => {
                    self.saved.gate.remove(i);
                }
                Part::Comp if i < self.saved.comp.len() => {
                    self.saved.comp.remove(i);
                }
                Part::All if i < self.saved.all.len() => {
                    self.saved.all.remove(i);
                }
                _ => {}
            },
            FxSet::Clear => {
                let (advanced, strength, deep, saved) = (self.advanced, self.strength, self.deep, std::mem::take(&mut self.saved));
                *self = Fx::default();
                self.advanced = advanced;
                self.strength = strength;
                self.deep = deep;
                self.saved = saved;
            }
            FxSet::Reset => {
                let (advanced, saved) = (self.advanced, std::mem::take(&mut self.saved));
                *self = Fx::default();
                self.advanced = advanced;
                self.saved = saved;
            }
        }
    }

    pub fn eq_set(&self) -> EqSet {
        EqSet { bands: self.bands.clone() }
    }

    pub fn gate_set(&self) -> GateSet {
        GateSet { auto: self.gate_auto, db: self.gate_db, margin: self.gate_margin_db, attack: self.gate_attack_ms, hold: self.gate_hold_ms, release: self.gate_release_ms, range: self.gate_range_db }
    }

    pub fn comp_set(&self) -> CompSet {
        CompSet { threshold: self.comp_threshold_db, ratio: self.comp_ratio, attack: self.comp_attack_ms, release: self.comp_release_ms, makeup: self.comp_makeup_db }
    }

    pub fn all_set(&self) -> AllSet {
        AllSet {
            strength: Some(self.strength),
            deep: if cfg!(feature = "deep") { Some(self.deep) } else { None },
            high_pass: self.high_pass,
            high_pass_hz: self.high_pass_hz,
            eq_on: self.eq_on,
            eq: self.eq_set(),
            gate_on: self.gate_on,
            gate: self.gate_set(),
            comp_on: self.comp_on,
            comp: self.comp_set(),
        }
    }

    fn apply_all(&mut self, s: &AllSet) {
        if let Some(v) = s.strength {
            self.strength = v;
        }
        // The light version has no strong engine: a setting saved with it keeps the engine as it is here.
        if let (Some(v), true) = (s.deep, cfg!(feature = "deep")) {
            self.deep = v;
        }
        self.high_pass = s.high_pass;
        self.high_pass_hz = s.high_pass_hz;
        self.apply_eq(&s.eq);
        self.eq_on = s.eq_on;
        self.apply_gate(&s.gate);
        self.gate_on = s.gate_on;
        self.apply_comp(&s.comp);
        self.comp_on = s.comp_on;
    }

    fn apply_eq(&mut self, s: &EqSet) {
        self.bands = s.bands.iter().copied().take(MAX_BANDS).collect();
        self.eq_on = true;
    }

    fn apply_gate(&mut self, s: &GateSet) {
        self.gate_auto = s.auto;
        self.gate_db = s.db;
        self.gate_margin_db = s.margin;
        self.gate_attack_ms = s.attack;
        self.gate_hold_ms = s.hold;
        self.gate_release_ms = s.release;
        self.gate_range_db = s.range;
        self.gate_on = true;
    }

    fn apply_comp(&mut self, s: &CompSet) {
        self.comp_threshold_db = s.threshold;
        self.comp_ratio = s.ratio;
        self.comp_attack_ms = s.attack;
        self.comp_release_ms = s.release;
        self.comp_makeup_db = s.makeup;
        self.comp_on = true;
    }

    /// Which setting of `part` is in use now (only while that part is on).
    pub fn current(&self, part: Part) -> Option<Which> {
        match part {
            Part::Eq if self.eq_on => {
                let now = self.eq_set();
                eq_presets().iter().position(|s| *s == now).map(Which::Ready).or_else(|| self.saved.eq.iter().position(|n| n.set == now).map(Which::Saved))
            }
            Part::Gate if self.gate_on => {
                let now = self.gate_set();
                gate_presets().iter().position(|s| *s == now).map(Which::Ready).or_else(|| self.saved.gate.iter().position(|n| n.set == now).map(Which::Saved))
            }
            Part::Comp if self.comp_on => {
                let now = self.comp_set();
                comp_presets().iter().position(|s| *s == now).map(Which::Ready).or_else(|| self.saved.comp.iter().position(|n| n.set == now).map(Which::Saved))
            }
            Part::All => {
                let now = self.all_set();
                let ready = (0..PRESETS.len()).position(|i| {
                    // A ready-made one leaves the strength and the engine alone, so the same ones are given to it here.
                    let mut f = Fx { strength: self.strength, deep: self.deep, ..Fx::default() };
                    f.preset(i as u8);
                    f.all_set() == now
                });
                ready.map(Which::Ready).or_else(|| self.saved.all.iter().position(|n| n.set.same_as(&now)).map(Which::Saved))
            }
            _ => None,
        }
    }

    /// Ready-made settings for a few common situations (the suppressor's strength is left alone).
    fn preset(&mut self, i: u8) {
        let (advanced, strength, deep, saved) = (self.advanced, self.strength, self.deep, std::mem::take(&mut self.saved));
        *self = Fx::default();
        self.advanced = advanced;
        self.strength = strength;
        self.deep = deep;
        self.saved = saved;
        let gains: [f32; 5] = match i {
            0 => [-3.0, -2.0, 0.0, 3.0, 2.0],
            1 => [2.0, -2.0, 0.0, 2.5, 1.5],
            2 => [-4.0, -1.0, 0.0, 2.0, -3.0],
            _ => [-5.0, -2.0, 0.0, 2.0, -2.0],
        };
        for (b, g) in self.bands.iter_mut().zip(gains) {
            b.gain = g;
        }
        self.eq_on = true;
        self.high_pass = true;
        self.high_pass_hz = match i {
            0 => 80.0,
            1 => 70.0,
            2 => 110.0,
            _ => 120.0,
        };
        self.comp_on = true;
        self.set_comp_amount(match i {
            0 => 0.35,
            1 => 0.6,
            _ => 0.5,
        });
        if i >= 2 {
            self.gate_on = true;
            self.gate_auto = true;
            self.gate_margin_db = if i == 2 { 9.0 } else { 12.0 };
        }
    }
}

// ----- undo and redo --------------------------------------------------------------------------

/// What the treatment was before each change, so the changes can be taken back (Ctrl+Z) and put
/// back (Ctrl+Shift+Z). Many small changes of one control in a row (a dragged slider) are one step.
#[derive(Default)]
pub struct History {
    undo: Vec<Fx>,
    redo: Vec<Fx>,
    /// The control the last change was about and when: the same one again soon after is the same step.
    last: Option<((std::mem::Discriminant<FxSet>, usize), std::time::Instant)>,
}

const HISTORY_KEEP: usize = 100;
const SAME_STEP: std::time::Duration = std::time::Duration::from_millis(700);

impl History {
    /// Applies `change` to `fx` and remembers what it was.
    pub fn apply(&mut self, fx: &mut Fx, change: FxSet) {
        self.apply_at(fx, change, std::time::Instant::now());
    }

    pub fn apply_at(&mut self, fx: &mut Fx, change: FxSet, now: std::time::Instant) {
        // The page's mode and the kept settings are not part of the treatment's history.
        if matches!(change, FxSet::Advanced(_) | FxSet::Save(_) | FxSet::Delete(..)) {
            fx.apply(change);
            return;
        }
        let index = match change {
            FxSet::Eq(i, _) | FxSet::Band(i, _) | FxSet::RemoveBand(i) => i,
            _ => 0,
        };
        let key = (std::mem::discriminant(&change), index);
        let before = fx.clone();
        fx.apply(change);
        if *fx != before {
            self.record(before, Some(key), now);
        }
    }

    /// Changes `fx` by hand (not one of the actions) and remembers what it was.
    pub fn edit(&mut self, fx: &mut Fx, change: impl FnOnce(&mut Fx)) {
        let before = fx.clone();
        change(fx);
        if *fx != before {
            self.record(before, None, std::time::Instant::now());
        }
    }

    fn record(&mut self, before: Fx, key: Option<(std::mem::Discriminant<FxSet>, usize)>, now: std::time::Instant) {
        let continuing = match (key, self.last) {
            (Some(k), Some((last, at))) => k == last && now.saturating_duration_since(at) < SAME_STEP,
            _ => false,
        };
        self.last = key.map(|k| (k, now));
        if !continuing {
            self.undo.push(before);
            if self.undo.len() > HISTORY_KEEP {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
    }

    fn restore(fx: &mut Fx, from: Fx) -> Fx {
        let now = fx.clone();
        let (saved, advanced) = (std::mem::take(&mut fx.saved), fx.advanced);
        *fx = from;
        fx.saved = saved;
        fx.advanced = advanced;
        now
    }

    /// Takes the last change back. False when there is nothing to take back.
    pub fn undo(&mut self, fx: &mut Fx) -> bool {
        let Some(prev) = self.undo.pop() else { return false };
        let now = Self::restore(fx, prev);
        self.redo.push(now);
        self.last = None;
        true
    }

    /// Puts back what was taken back.
    pub fn redo(&mut self, fx: &mut Fx) -> bool {
        let Some(next) = self.redo.pop() else { return false };
        let now = Self::restore(fx, next);
        self.undo.push(now);
        self.last = None;
        true
    }
}

// ----- the filters ----------------------------------------------------------------------------

/// One second-order filter (the "audio EQ cookbook" ones).
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    fn high_pass(&mut self, hz: f32, q: f32, rate: f32) {
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        self.set((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }

    fn low_pass(&mut self, hz: f32, q: f32, rate: f32) {
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        self.set((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }

    fn notch(&mut self, hz: f32, q: f32, rate: f32) {
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        self.set(1.0, -2.0 * c, 1.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }

    fn peaking(&mut self, hz: f32, db: f32, q: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        self.set(1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a);
    }

    fn low_shelf(&mut self, hz: f32, db: f32, q: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let k = 2.0 * a.sqrt() * alpha;
        self.set(
            a * ((a + 1.0) - (a - 1.0) * c + k),
            2.0 * a * ((a - 1.0) - (a + 1.0) * c),
            a * ((a + 1.0) - (a - 1.0) * c - k),
            (a + 1.0) + (a - 1.0) * c + k,
            -2.0 * ((a - 1.0) + (a + 1.0) * c),
            (a + 1.0) + (a - 1.0) * c - k,
        );
    }

    fn high_shelf(&mut self, hz: f32, db: f32, q: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        let k = 2.0 * a.sqrt() * alpha;
        self.set(
            a * ((a + 1.0) + (a - 1.0) * c + k),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - k),
            (a + 1.0) - (a - 1.0) * c + k,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - k,
        );
    }

    /// Sets the coefficients for a band (the memory of the filter is kept).
    fn band(&mut self, b: &Band, rate: f32) {
        let hz = b.hz.min(rate * 0.45);
        match b.kind {
            BandKind::Bell => self.peaking(hz, b.gain, b.q, rate),
            // Shelves use the band's q as their slope: 0.707 is a gentle, even one.
            BandKind::LowShelf => self.low_shelf(hz, b.gain, b.q.max(0.3), rate),
            BandKind::HighShelf => self.high_shelf(hz, b.gain, b.q.max(0.3), rate),
            BandKind::HighPass => self.high_pass(hz, b.q, rate),
            BandKind::LowPass => self.low_pass(hz, b.q, rate),
            BandKind::Notch => self.notch(hz, b.q, rate),
        }
    }

    /// How much the filter lets through at `hz`, as a ratio.
    fn magnitude(&self, hz: f32, rate: f32) -> f32 {
        let w = 2.0 * PI * hz / rate;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let (nr, ni) = (self.b0 + self.b1 * c1 + self.b2 * c2, -(self.b1 * s1 + self.b2 * s2));
        let (dr, di) = (1.0 + self.a1 * c1 + self.a2 * c2, -(self.a1 * s1 + self.a2 * s2));
        ((nr * nr + ni * ni) / (dr * dr + di * di).max(1e-12)).sqrt()
    }

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

const RATE: f32 = 48_000.0;

/// How the equalizer (rumble filter included) changes the sound at `hz`, in dB. For the curve the
/// window draws.
pub fn curve_db(fx: &Fx, hz: f32) -> f32 {
    let mut db = 0.0;
    let mut f = Biquad::default();
    if fx.high_pass {
        f.high_pass(fx.high_pass_hz, 0.7071, RATE);
        db += 20.0 * f.magnitude(hz, RATE).max(1e-6).log10();
    }
    if fx.eq_on {
        for b in fx.bands.iter().filter(|b| b.on) {
            f.band(b, RATE);
            db += 20.0 * f.magnitude(hz, RATE).max(1e-6).log10();
        }
    }
    db
}

/// How one band alone changes the sound at `hz`, in dB.
pub fn band_db(b: &Band, hz: f32) -> f32 {
    let mut f = Biquad::default();
    f.band(b, RATE);
    20.0 * f.magnitude(hz, RATE).max(1e-6).log10()
}

fn time_k(ms: f32) -> f32 {
    1.0 - (-1.0 / (ms.max(0.1) * 0.001 * RATE)).exp()
}

/// The whole chain, with the memory it needs between packets.
pub struct Chain {
    set: Fx,
    hp: [Biquad; 2],
    /// For each band, a filter for each of the two channels.
    eq: Vec<[Biquad; 2]>,
    /// The gate: how loud it is now (an envelope), the gain it applies, and how long it stays open.
    gate_env: f32,
    gate_gain: f32,
    gate_hold: f32,
    /// The level of the room's noise the automatic gate has found (linear), and the level it uses now (dB).
    noise_floor: f32,
    gate_now_db: f32,
    /// The compressor's envelope and gain (dB).
    comp_env: f32,
    comp_gain_db: f32,
}

impl Default for Chain {
    fn default() -> Self {
        let mut c = Self {
            set: Fx::default(),
            hp: [Biquad::default(); 2],
            eq: Vec::new(),
            gate_env: 0.0,
            gate_gain: 1.0,
            gate_hold: 0.0,
            noise_floor: 0.01,
            gate_now_db: -50.0,
            comp_env: 0.0,
            comp_gain_db: 0.0,
        };
        c.configure(&Fx::default());
        c
    }
}

impl Chain {
    /// Takes new settings (call it when they change, not for every packet). The filters keep what
    /// they remembered, so changing a value while talking does not click.
    pub fn configure(&mut self, fx: &Fx) {
        let fx = fx.clone().clamped();
        for f in &mut self.hp {
            f.high_pass(fx.high_pass_hz, 0.7071, RATE);
        }
        self.eq.resize(fx.bands.len(), [Biquad::default(); 2]);
        for (i, b) in fx.bands.iter().enumerate() {
            for ch in 0..2 {
                self.eq[i][ch].band(b, RATE);
            }
        }
        self.set = fx;
    }

    /// Forgets what came before (after a pause, so old sound does not leak into the new).
    pub fn reset(&mut self) {
        let fx = self.set.clone();
        *self = Self::default();
        self.configure(&fx);
    }

    /// The level (dB) below which the gate is closing the sound now (it follows the room in
    /// automatic mode).
    pub fn gate_db_now(&self) -> f32 {
        self.gate_now_db
    }

    /// Changes interleaved audio in place.
    pub fn process(&mut self, samples: &mut [f32], channels: usize) {
        let channels = channels.clamp(1, 2);
        if !self.set.active() {
            return;
        }
        let use_hp = self.set.high_pass;
        let use_eq = self.set.eq_on;
        if use_hp || use_eq {
            let on: Vec<bool> = self.set.bands.iter().map(|b| b.on && !(b.kind.has_gain() && b.gain.abs() < 0.05)).collect();
            for frame in samples.chunks_mut(channels) {
                for (ch, x) in frame.iter_mut().enumerate() {
                    if use_hp {
                        *x = self.hp[ch].run(*x);
                    }
                    if use_eq {
                        for (i, band) in self.eq.iter_mut().enumerate() {
                            if on[i] {
                                *x = band[ch].run(*x);
                            }
                        }
                    }
                }
            }
        }
        if self.set.gate_on {
            self.gate(samples, channels);
        }
        if self.set.comp_on {
            self.compress(samples, channels);
        }
    }

    /// Brings the sound down when it is quieter than the chosen level. It opens quickly (so the
    /// start of a word is kept), stays open a little after the voice, and closes softly.
    fn gate(&mut self, samples: &mut [f32], channels: usize) {
        let s = self.set.clone();
        let (attack, release, env_up, env_down) = (time_k(s.gate_attack_ms), time_k(s.gate_release_ms), time_k(2.0), time_k(30.0));
        // The room's noise: it drops to a quiet moment at once and climbs back very slowly, so
        // the voice does not raise it.
        let (floor_down, floor_up) = (time_k(80.0), time_k(9000.0));
        let floor = 10f32.powf(s.gate_range_db / 20.0);
        let hold_samples = s.gate_hold_ms * 0.001 * RATE;
        for frame in samples.chunks_mut(channels) {
            let level = frame.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let k = if level > self.gate_env { env_up } else { env_down };
            self.gate_env += (level - self.gate_env) * k;
            if s.gate_auto {
                let k = if self.gate_env < self.noise_floor { floor_down } else { floor_up };
                self.noise_floor += (self.gate_env.max(1e-5) - self.noise_floor) * k;
            }
            let db = if s.gate_auto {
                (20.0 * self.noise_floor.max(1e-5).log10() + s.gate_margin_db).clamp(-70.0, -20.0)
            } else {
                s.gate_db
            };
            self.gate_now_db = db;
            let open_at = 10f32.powf(db / 20.0);
            // A bit lower to close, so it does not flutter at the edge.
            let close_at = open_at * 0.6;
            if self.gate_env >= open_at {
                self.gate_hold = hold_samples.max(1.0);
            } else if self.gate_env >= close_at {
                self.gate_hold = self.gate_hold.max(1.0);
            } else if self.gate_hold > 0.0 {
                self.gate_hold -= 1.0;
            }
            let target = if self.gate_hold > 0.0 { 1.0 } else { floor };
            let k = if target > self.gate_gain { attack } else { release };
            self.gate_gain += (target - self.gate_gain) * k;
            for x in frame.iter_mut() {
                *x *= self.gate_gain;
            }
        }
    }

    /// Evens out the loudness: what is above the threshold is brought down by the ratio, and the
    /// result is lifted by a matching amount so the voice does not get quieter overall.
    fn compress(&mut self, samples: &mut [f32], channels: usize) {
        let s = self.set.clone();
        let (threshold_db, ratio, makeup_db) = (s.comp_threshold_db, s.comp_ratio.max(1.0), s.makeup_db());
        let (attack, release) = (time_k(s.comp_attack_ms), time_k(s.comp_release_ms));
        for frame in samples.chunks_mut(channels) {
            let level = frame.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let k = if level > self.comp_env { attack } else { release };
            self.comp_env += (level - self.comp_env) * k;
            let env_db = 20.0 * self.comp_env.max(1e-5).log10();
            let over = (env_db - threshold_db).max(0.0);
            let wanted = -over * (1.0 - 1.0 / ratio);
            let k = if wanted < self.comp_gain_db { attack } else { release };
            self.comp_gain_db += (wanted - self.comp_gain_db) * k;
            let gain = 10f32.powf((self.comp_gain_db + makeup_db) / 20.0);
            for x in frame.iter_mut() {
                // A soft ceiling so the lift cannot clip.
                let y = *x * gain;
                *x = if y.abs() <= 0.8 { y } else { y.signum() * (0.8 + 0.2 * ((y.abs() - 0.8) / 0.2).tanh()) };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (2.0 * PI * hz * i as f32 / RATE).sin()).collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn run(fx: Fx, mut input: Vec<f32>) -> Vec<f32> {
        let mut chain = Chain::default();
        chain.configure(&fx);
        chain.process(&mut input, 1);
        input
    }

    fn with_band(b: Band) -> Fx {
        Fx { eq_on: true, bands: vec![b], ..Fx::default() }
    }

    #[test]
    fn nothing_on_leaves_the_sound_as_it_is() {
        let input = tone(440.0, 0.3, 4800);
        assert_eq!(run(Fx::default(), input.clone()), input);
    }

    #[test]
    fn the_rumble_filter_removes_low_sound_and_keeps_the_voice() {
        let fx = Fx { high_pass: true, high_pass_hz: 120.0, ..Fx::default() };
        let low = run(fx.clone(), tone(40.0, 0.3, 24000));
        let voice = run(fx, tone(1000.0, 0.3, 24000));
        assert!(rms(&low[12000..]) < 0.3 * 0.7071 * 0.2, "40 Hz is much lower");
        assert!((rms(&voice[12000..]) / (0.3 * 0.7071) - 1.0).abs() < 0.05, "1 kHz stays");
    }

    #[test]
    fn a_bell_lifts_and_cuts_around_its_frequency() {
        let fx = with_band(Band { gain: 9.0, ..Band::default() });
        let at = run(fx.clone(), tone(1000.0, 0.1, 24000));
        let far = run(fx, tone(100.0, 0.1, 24000));
        let gain_db = 20.0 * (rms(&at[12000..]) / (0.1 * 0.7071)).log10();
        assert!((gain_db - 9.0).abs() < 0.6, "about +9 dB at the center, got {gain_db}");
        assert!((rms(&far[12000..]) / (0.1 * 0.7071) - 1.0).abs() < 0.1, "little far away");
    }

    #[test]
    fn every_kind_of_band_does_what_its_curve_says() {
        for kind in BandKind::ALL {
            let b = Band::new(kind, 1000.0, 8.0);
            for hz in [100.0f32, 1000.0, 8000.0] {
                let fx = with_band(b);
                let out = run(fx, tone(hz, 0.1, 24000));
                let measured = 20.0 * (rms(&out[12000..]) / (0.1 * 0.7071)).log10();
                // Deep cuts cannot be measured below the noise of the arithmetic.
                let (m, c) = (measured.max(-45.0), band_db(&b, hz).max(-45.0));
                assert!((m - c).abs() < 0.8, "{kind:?} at {hz}: measured {measured}, curve {}", band_db(&b, hz));
            }
        }
    }

    #[test]
    fn the_shelves_and_filters_go_the_right_way() {
        let low = Band::new(BandKind::LowShelf, 200.0, 6.0);
        assert!(band_db(&low, 40.0) > 5.0 && band_db(&low, 5000.0).abs() < 0.5);
        let high = Band::new(BandKind::HighShelf, 4000.0, 6.0);
        assert!(band_db(&high, 12000.0) > 5.0 && band_db(&high, 200.0).abs() < 0.5);
        let lp = Band::new(BandKind::LowPass, 2000.0, 0.0);
        assert!(band_db(&lp, 10000.0) < -20.0 && band_db(&lp, 200.0).abs() < 0.5);
        let notch = Band::new(BandKind::Notch, 1000.0, 0.0);
        assert!(band_db(&notch, 1000.0) < -30.0 && band_db(&notch, 100.0).abs() < 0.5);
    }

    #[test]
    fn the_curve_adds_up_the_bands_and_the_rumble_filter() {
        let fx = Fx { high_pass: true, high_pass_hz: 100.0, eq_on: true, bands: vec![Band { gain: 6.0, ..Band::default() }, Band { gain: 3.0, ..Band::default() }], ..Fx::default() };
        assert!((curve_db(&fx, 1000.0) - 9.0).abs() < 0.3);
        assert!(curve_db(&fx, 30.0) < -15.0);
    }

    #[test]
    fn the_gate_brings_down_what_is_under_the_level_and_lets_the_voice_through() {
        let fx = Fx { gate_on: true, gate_db: -40.0, ..Fx::default() };
        let quiet = run(fx.clone(), tone(300.0, 0.003, 48000)); // about -50 dB
        let loud = run(fx, tone(300.0, 0.2, 48000));
        assert!(rms(&quiet[24000..]) < 0.003 * 0.7071 * 0.1, "the quiet sound is cut down");
        assert!(rms(&loud[24000..]) > 0.2 * 0.7071 * 0.95, "the loud sound passes");
    }

    #[test]
    fn the_gate_keeps_the_end_of_a_word_and_its_times_can_be_changed() {
        let fx = Fx { gate_on: true, gate_db: -40.0, ..Fx::default() };
        let mut input = tone(300.0, 0.2, 4800);
        input.extend(tone(300.0, 0.003, 24000)); // 500 ms of tail right after
        let kept = run(fx.clone(), input.clone());
        assert!(rms(&kept[4800..7200]) > 0.003 * 0.7071 * 0.8, "the first 50 ms after a word are kept");
        let quick = run(Fx { gate_hold_ms: 0.0, gate_release_ms: 10.0, ..fx }, input);
        // 200 to 250 ms after the word: the long hold is still open, the short one has closed.
        assert!(rms(&quick[14400..16800]) < rms(&kept[14400..16800]) * 0.5, "a short hold closes sooner");
    }

    #[test]
    fn the_automatic_gate_follows_the_noise_of_the_room() {
        // A steady hiss at about -46 dB, then a voice at -14 dB: the gate learns the hiss and
        // brings it down, and the voice passes.
        let fx = Fx { gate_on: true, gate_auto: true, gate_margin_db: 9.0, ..Fx::default() };
        let mut chain = Chain::default();
        chain.configure(&fx);
        let mut hiss = tone(1700.0, 0.007, 96000);
        chain.process(&mut hiss, 1);
        assert!(rms(&hiss[72000..]) < 0.007 * 0.7071 * 0.2, "the hiss is down: {}", rms(&hiss[72000..]));
        let now = chain.gate_db_now();
        assert!((-50.0..-30.0).contains(&now), "the level found: {now}");
        let mut voice = tone(300.0, 0.2, 24000);
        chain.process(&mut voice, 1);
        assert!(rms(&voice[12000..]) > 0.2 * 0.7071 * 0.9, "the voice opens the gate");
    }

    #[test]
    fn the_compressor_brings_loud_closer_to_quiet() {
        let mut fx = Fx { comp_on: true, ..Fx::default() };
        fx.set_comp_amount(0.8);
        let quiet = run(fx.clone(), tone(300.0, 0.05, 48000));
        let loud = run(fx, tone(300.0, 0.6, 48000));
        let before = 0.6 / 0.05;
        let after = rms(&loud[24000..]) / rms(&quiet[24000..]);
        assert!(after < before * 0.7, "the gap shrinks from {before} to {after}");
        assert!(loud.iter().all(|v| v.abs() <= 1.0), "never past full scale");
    }

    #[test]
    fn the_compressor_follows_its_own_threshold_and_ratio() {
        let soft = Fx { comp_on: true, comp_threshold_db: -20.0, comp_ratio: 2.0, comp_makeup_db: Some(0.0), ..Fx::default() };
        let hard = Fx { comp_ratio: 12.0, ..soft.clone() };
        let a = run(soft, tone(300.0, 0.6, 48000));
        let b = run(hard, tone(300.0, 0.6, 48000));
        assert!(rms(&b[24000..]) < rms(&a[24000..]) * 0.8, "a higher ratio brings the loud part further down");
    }

    #[test]
    fn bands_can_be_added_changed_and_removed_and_the_simple_layout_is_known() {
        let mut fx = Fx::default();
        assert!(fx.is_standard_layout());
        fx.apply(FxSet::Eq(2, 4.0));
        assert!(fx.eq_on && fx.bands[2].gain == 4.0);
        fx.apply(FxSet::AddBand(Band::new(BandKind::Notch, 50.0, 0.0)));
        assert_eq!(fx.bands.len(), 6);
        assert!(!fx.is_standard_layout());
        fx.apply(FxSet::Eq(0, 5.0));
        assert_eq!(fx.bands[0].gain, 0.0, "the simple sliders do nothing once the bands are not the standard ones");
        fx.apply(FxSet::RemoveBand(5));
        assert!(fx.is_standard_layout());
        for _ in 0..10 {
            fx.apply(FxSet::AddBand(Band::default()));
        }
        assert_eq!(fx.bands.len(), MAX_BANDS);
    }

    #[test]
    fn the_whole_treatment_turns_on_and_off_and_keeps_its_settings() {
        let mut fx = Fx::default();
        assert!(!fx.active(), "nothing is set, so nothing is done");
        fx.apply(FxSet::Enabled(true));
        assert!(fx.active(), "turning it on with nothing set picks a ready-made one");
        let kept = fx.clone();
        fx.apply(FxSet::Enabled(false));
        assert!(!fx.active() && fx.comp_on && fx.eq_on, "off keeps the settings");
        fx.apply(FxSet::Enabled(true));
        assert_eq!(fx, kept, "and on brings them back as they were");
        fx.apply(FxSet::Enabled(false));
        fx.apply(FxSet::GateOn(true));
        assert!(fx.enabled, "changing a setting while it is off turns it on");
        fx.apply(FxSet::Preset(1));
        fx.apply(FxSet::Strength(0.5));
        fx.apply(FxSet::Clear);
        assert!(!fx.active() && fx.strength == 0.5, "a ready-made setting can be taken back");
        // Off, the chain leaves the sound alone.
        let mut off = Fx::default();
        off.apply(FxSet::Preset(3));
        off.apply(FxSet::Enabled(false));
        let mut chain = Chain::default();
        chain.configure(&off);
        let mut x: Vec<f32> = (0..960).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        let before = x.clone();
        chain.process(&mut x, 1);
        assert_eq!(x, before);
    }

    #[test]
    fn presets_turn_things_on_and_keep_the_chosen_strength() {
        let mut fx = Fx { strength: 0.6, advanced: true, ..Fx::default() };
        fx.apply(FxSet::Preset(3));
        assert!(fx.gate_on && fx.gate_auto && fx.comp_on && fx.high_pass && fx.eq_on);
        assert_eq!((fx.strength, fx.advanced), (0.6, true));
        fx.apply(FxSet::Reset);
        assert!(fx.is_neutral() && fx.advanced);
    }

    #[test]
    fn odd_settings_are_brought_into_range() {
        let mut fx = Fx { gate_db: 5.0, strength: 3.0, comp_ratio: 99.0, ..Fx::default() };
        fx.bands[0].gain = 90.0;
        let fx = fx.clamped();
        assert_eq!((fx.bands[0].gain, fx.gate_db, fx.strength, fx.comp_ratio), (EQ_RANGE, -10.0, 1.0, 20.0));
    }

    #[test]
    fn old_settings_without_the_new_fields_still_load() {
        let fx: Fx = serde_json::from_str(r#"{"strength":0.5,"high_pass":true,"eq":[1,2,3,4,5]}"#).unwrap();
        assert!(fx.high_pass && fx.strength == 0.5 && fx.is_standard_layout());
    }

    #[test]
    fn ready_made_and_saved_settings_apply_save_and_keep() {
        let mut fx = Fx::default();
        for i in 0..eq_presets().len() {
            fx.apply(FxSet::Ready(Part::Eq, i));
            assert_eq!(fx.current(Part::Eq), Some(Which::Ready(i)));
        }
        assert!(fx.eq_on);
        fx.apply(FxSet::Ready(Part::Gate, 2));
        assert!(fx.gate_on && fx.gate_auto && fx.gate_range_db == -50.0);
        assert_eq!(fx.current(Part::Gate), Some(Which::Ready(2)));
        fx.apply(FxSet::Ready(Part::Comp, 2));
        assert!(fx.comp_on && fx.comp_ratio == 6.0 && fx.current(Part::Comp) == Some(Which::Ready(2)));
        // A change makes it "custom"; saving keeps it, and loading brings it back.
        fx.apply(FxSet::GateHold(777.0));
        assert_eq!(fx.current(Part::Gate), None);
        fx.apply(FxSet::Save(Part::Gate));
        assert_eq!(fx.saved.gate.len(), 1);
        assert_eq!(fx.saved.gate[0].name, "1");
        assert_eq!(fx.current(Part::Gate), Some(Which::Saved(0)));
        fx.apply(FxSet::Ready(Part::Gate, 0));
        assert_eq!(fx.current(Part::Gate), Some(Which::Ready(0)));
        fx.apply(FxSet::Load(Part::Gate, 0));
        assert_eq!(fx.gate_hold_ms, 777.0);
        // Saved settings survive everything being set back, and travel in the settings file.
        fx.apply(FxSet::Reset);
        assert!(fx.is_neutral() && fx.saved.gate.len() == 1);
        let again: Fx = serde_json::from_str(&serde_json::to_string(&fx).unwrap()).unwrap();
        assert_eq!(again.saved, fx.saved);
        // Only so many can be kept; deleting frees a place.
        for n in 0..MAX_SAVED + 3 {
            fx.apply(FxSet::Save(Part::Eq));
            let _ = n;
        }
        assert_eq!(fx.saved.eq.len(), MAX_SAVED);
        assert_eq!(fx.saved.eq[MAX_SAVED - 1].name, MAX_SAVED.to_string());
        fx.apply(FxSet::Delete(Part::Eq, 0));
        assert_eq!(fx.saved.eq.len(), MAX_SAVED - 1);
        fx.apply(FxSet::Save(Part::Eq));
        assert_eq!(fx.saved.eq.last().unwrap().name, (MAX_SAVED + 1).to_string(), "names are not reused");
        // Saving or deleting does not turn the treatment on.
        let mut off = Fx { enabled: false, ..Fx::default() };
        off.apply(FxSet::Save(Part::Comp));
        off.apply(FxSet::Delete(Part::Comp, 0));
        assert!(!off.enabled);
    }

    #[test]
    fn every_ready_made_setting_is_inside_the_limits_and_none_is_a_copy_of_another() {
        for part in [eq_presets().len(), gate_presets().len(), comp_presets().len()] {
            assert!(part >= 3);
        }
        let fx = Fx::default();
        for set in eq_presets() {
            assert!(set.bands.len() <= MAX_BANDS);
            let mut f = Fx { bands: set.bands.clone(), ..fx.clone() };
            f = f.clamped();
            assert_eq!(f.bands, set.bands, "a ready-made band was out of range");
        }
        for set in gate_presets() {
            let f = Fx { gate_margin_db: set.margin, gate_attack_ms: set.attack, gate_hold_ms: set.hold, gate_release_ms: set.release, gate_range_db: set.range, ..fx.clone() }.clamped();
            assert_eq!((f.gate_margin_db, f.gate_attack_ms, f.gate_hold_ms, f.gate_release_ms, f.gate_range_db), (set.margin, set.attack, set.hold, set.release, set.range));
        }
        for set in comp_presets() {
            let f = Fx { comp_threshold_db: set.threshold, comp_ratio: set.ratio, comp_attack_ms: set.attack, comp_release_ms: set.release, ..fx.clone() }.clamped();
            assert_eq!((f.comp_threshold_db, f.comp_ratio, f.comp_attack_ms, f.comp_release_ms), (set.threshold, set.ratio, set.attack, set.release));
        }
        let (e, g, c) = (eq_presets(), gate_presets(), comp_presets());
        assert!((0..e.len()).all(|i| (0..i).all(|j| e[i] != e[j])));
        assert!((0..g.len()).all(|i| (0..i).all(|j| g[i] != g[j])));
        assert!((0..c.len()).all(|i| (0..i).all(|j| c[i] != c[j])));
    }

    #[test]
    fn changes_can_be_taken_back_and_put_back_and_a_drag_is_one_step() {
        use std::time::{Duration, Instant};
        let (mut fx, mut h) = (Fx::default(), History::default());
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        assert!(!h.undo(&mut fx), "nothing to take back yet");
        // A slider dragged: many changes close together are one step.
        for k in 0..20 {
            h.apply_at(&mut fx, FxSet::GateDb(-60.0 + k as f32), ms(k * 30));
        }
        assert_eq!(fx.gate_db, -41.0);
        // Another control is its own step.
        h.apply_at(&mut fx, FxSet::GateHold(500.0), ms(700));
        h.apply_at(&mut fx, FxSet::Ready(Part::Comp, 1), ms(3000));
        assert!(fx.comp_on);
        assert!(h.undo(&mut fx));
        assert!(!fx.comp_on, "the ready-made compressor is gone");
        assert_eq!(fx.gate_hold_ms, 500.0);
        assert!(h.undo(&mut fx));
        assert_eq!(fx.gate_hold_ms, Fx::default().gate_hold_ms);
        assert_eq!(fx.gate_db, -41.0, "the drag is still there");
        assert!(h.undo(&mut fx));
        assert_eq!(fx.gate_db, Fx::default().gate_db, "the whole drag went at once");
        assert!(!h.undo(&mut fx));
        // And forward again.
        assert!(h.redo(&mut fx) && h.redo(&mut fx) && h.redo(&mut fx));
        assert!(fx.comp_on && fx.gate_db == -41.0 && fx.gate_hold_ms == 500.0);
        assert!(!h.redo(&mut fx));
        // A new change after going back drops what could have been put back.
        h.undo(&mut fx);
        h.apply_at(&mut fx, FxSet::GateRange(-20.0), ms(9000));
        assert!(!h.redo(&mut fx));
        // Bands: each one is its own step, and the page's mode and the saved settings stay as they are.
        let mut fx = Fx::default();
        let mut h = History::default();
        h.apply_at(&mut fx, FxSet::AddBand(Band::new(BandKind::Bell, 2000.0, 3.0)), ms(0));
        h.apply_at(&mut fx, FxSet::Band(5, Band::new(BandKind::Bell, 2500.0, 3.0)), ms(2000));
        fx.apply(FxSet::Advanced(true));
        h.apply_at(&mut fx, FxSet::Save(Part::Eq), ms(3000));
        assert!(h.undo(&mut fx));
        assert_eq!(fx.bands[5].hz, 2000.0);
        assert!(fx.advanced && fx.saved.eq.len() == 1);
        assert!(h.undo(&mut fx));
        assert_eq!(fx.bands.len(), 5);
        // A change that changes nothing is not a step.
        let mut h = History::default();
        let same = fx.gate_db;
        h.apply_at(&mut fx, FxSet::GateDb(same), ms(0));
        assert!(!h.undo(&mut fx));
    }

    #[test]
    fn strong_isolation_is_off_by_default_and_stays_through_ready_made_settings() {
        let old: Fx = serde_json::from_str(r#"{"strength":0.5}"#).unwrap();
        assert!(!old.deep, "settings from before have it off");
        let mut fx = Fx::default();
        assert!(!fx.deep);
        fx.apply(FxSet::Deep(true));
        assert!(fx.deep && fx.enabled);
        fx.apply(FxSet::Ready(Part::All, 1));
        assert!(fx.deep, "a ready-made setting leaves the engine as it was");
        fx.apply(FxSet::Clear);
        assert!(fx.deep);
        let json = serde_json::to_string(&fx).unwrap();
        assert!(serde_json::from_str::<Fx>(&json).unwrap().deep);
    }

    #[test]
    fn a_saved_setting_keeps_the_strong_engine_where_there_is_one() {
        let mut fx = Fx::default();
        fx.apply(FxSet::Deep(true));
        fx.apply(FxSet::Save(Part::All));
        let saved = fx.saved.all[0].set.clone();
        assert_eq!(saved.deep.is_some(), cfg!(feature = "deep"));
        // The light version does not have the engine: a setting that came with it still matches there.
        let mut other = saved.clone();
        other.deep = Some(!saved.deep.unwrap_or(false));
        assert_eq!(other.same_as(&fx.all_set()), !cfg!(feature = "deep"));
        // One saved without it (before, or by the light version) leaves the engine as it is.
        let mut without = saved.clone();
        without.deep = None;
        fx.deep = false;
        fx.apply_all(&without);
        assert!(!fx.deep);
        if cfg!(feature = "deep") {
            fx.apply_all(&saved);
            assert!(fx.deep, "saved with the engine on");
        }
        assert!(without.same_as(&fx.all_set()));
    }

    #[test]
    fn a_saved_setting_can_be_renamed() {
        let mut fx = Fx::default();
        fx.apply(FxSet::Save(Part::All));
        fx.apply(FxSet::Save(Part::Comp));
        fx.saved.rename(Part::All, 0, "  Live  ");
        assert_eq!(fx.saved.all[0].name, "Live");
        fx.saved.rename(Part::All, 0, "   ");
        assert_eq!(fx.saved.all[0].name, "Live", "an empty name changes nothing");
        fx.saved.rename(Part::All, 0, &"x".repeat(60));
        assert_eq!(fx.saved.all[0].name.chars().count(), MAX_NAME);
        fx.saved.rename(Part::Eq, 7, "none");
        assert_eq!(fx.saved.comp[0].name, "1", "another part is not touched");
        // The setting itself is the same after the rename, and the next saved one is numbered on.
        assert_eq!(fx.current(Part::All), Some(Which::Saved(0)));
    }

    #[test]
    fn the_whole_treatment_keeps_the_compressor() {
        let mut fx = Fx { advanced: true, ..Fx::default() };
        fx.apply(FxSet::CompOn(true));
        fx.apply(FxSet::CompThreshold(-30.0));
        fx.apply(FxSet::CompRatio(8.0));
        fx.apply(FxSet::CompAttack(20.0));
        fx.apply(FxSet::CompRelease(300.0));
        fx.apply(FxSet::CompMakeup(Some(6.0)));
        let mine = fx.comp_set();
        fx.apply(FxSet::Save(Part::All));
        assert_eq!(fx.saved.all[0].set.comp, mine);
        assert!(fx.saved.all[0].set.comp_on);
        // Through the settings file and back.
        let json = serde_json::to_string(&fx).unwrap();
        let mut back: Fx = serde_json::from_str(&json).unwrap();
        assert_eq!(back.saved.all[0].set.comp, mine);
        // Change the compressor, then load the saved whole setting: the compressor is back.
        back.apply(FxSet::CompOn(false));
        back.apply(FxSet::CompAmount(0.9));
        back.apply(FxSet::Load(Part::All, 0));
        assert!(back.comp_on);
        assert_eq!(back.comp_set(), mine);
        // And through a ready-made one and back.
        back.apply(FxSet::Ready(Part::All, 1));
        back.apply(FxSet::Load(Part::All, 0));
        assert_eq!(back.comp_set(), mine);
        assert_eq!(back.current(Part::All), Some(Which::Saved(0)));
    }

    #[test]
    fn the_whole_treatment_has_ready_made_and_saved_settings_too() {
        let mut fx = Fx { strength: 0.4, advanced: true, ..Fx::default() };
        for i in 0..PRESETS.len() {
            fx.apply(FxSet::Ready(Part::All, i));
            assert_eq!(fx.current(Part::All), Some(Which::Ready(i)));
            assert_eq!((fx.strength, fx.advanced), (0.4, true));
        }
        // Change one thing: it is no longer the ready-made one; save it, and it is the saved one.
        fx.apply(FxSet::GateRange(-33.0));
        assert_eq!(fx.current(Part::All), None);
        fx.apply(FxSet::Save(Part::All));
        assert_eq!(fx.current(Part::All), Some(Which::Saved(0)));
        fx.apply(FxSet::Ready(Part::All, 0));
        fx.apply(FxSet::Load(Part::All, 0));
        assert_eq!(fx.gate_range_db, -33.0);
        // Everything goes back to the default but what was saved.
        fx.apply(FxSet::Reset);
        assert!(fx.is_neutral() && fx.saved.all.len() == 1);
        fx.apply(FxSet::Delete(Part::All, 0));
        assert!(fx.saved.all.is_empty());
    }

    #[test]
    fn a_saved_setting_can_be_updated_and_keeps_its_name() {
        let mut fx = Fx::default();
        fx.apply(FxSet::GateOn(true));
        fx.apply(FxSet::GateDb(-40.0));
        fx.apply(FxSet::Save(Part::Gate));
        fx.saved.rename(Part::Gate, 0, "Podcast");
        fx.apply(FxSet::GateDb(-30.0));
        fx.apply(FxSet::Update(Part::Gate, 0));
        assert_eq!(fx.saved.gate[0].name, "Podcast");
        assert_eq!(fx.saved.gate[0].set.db, -30.0);
        assert_eq!(fx.saved.gate.len(), 1);
        // A place that is not there changes nothing.
        fx.apply(FxSet::Update(Part::Gate, 5));
        assert_eq!(fx.saved.gate.len(), 1);
    }

    #[test]
    fn the_whole_setting_keeps_the_strength_and_old_ones_without_it_still_load() {
        let mut fx = Fx { strength: 0.4, ..Fx::default() };
        fx.apply(FxSet::HighPass(true));
        fx.apply(FxSet::Save(Part::All));
        assert_eq!(fx.saved.all[0].set.strength, Some(0.4));
        fx.apply(FxSet::Strength(1.0));
        fx.apply(FxSet::Load(Part::All, 0));
        assert_eq!(fx.strength, 0.4);
        // Saved by an older version: no strength in the file, and loading leaves the strength alone.
        let mut json = serde_json::to_value(&fx.saved.all[0].set).unwrap();
        json.as_object_mut().unwrap().remove("strength");
        let old: AllSet = serde_json::from_value(json).unwrap();
        assert_eq!(old.strength, None);
        fx.saved.all[0].set = old;
        fx.apply(FxSet::Strength(0.9));
        assert!(fx.saved.all[0].set.same_as(&fx.all_set()), "an old setting still counts as the one in use");
        fx.apply(FxSet::Load(Part::All, 0));
        assert_eq!(fx.strength, 0.9);
    }

    #[test]
    fn a_name_can_be_longer_and_free() {
        let mut saved = Saved::default();
        saved.all.push(Named { name: "1".into(), set: Fx::default().all_set() });
        saved.rename(Part::All, 0, "  Voz de podcast (noite) ☾  ");
        assert_eq!(saved.all[0].name, "Voz de podcast (noite) ☾");
        saved.rename(Part::All, 0, &"x".repeat(80));
        assert_eq!(saved.all[0].name.chars().count(), MAX_NAME);
    }
}

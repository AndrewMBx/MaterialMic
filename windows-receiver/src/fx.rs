//! The audio treatment done on the PC after the noise suppressor: a filter for rumble, a five band
//! equalizer, a gate with a level the person sets, and a compressor. Everything is off by default,
//! and with everything off the sound passes through untouched.

use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// The centers of the equalizer's bands (Hz): low shelf, three bells, high shelf.
pub const EQ_HZ: [f32; 5] = [100.0, 320.0, 1000.0, 3200.0, 9000.0];
/// The most a band lifts or cuts (dB).
pub const EQ_RANGE: f32 = 12.0;

/// What the person chose in the audio tab.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fx {
    /// How much of the suppressor's work is kept (1: all of it, 0: the sound as it came).
    pub strength: f32,
    pub high_pass: bool,
    /// Where the rumble filter starts (Hz).
    pub high_pass_hz: f32,
    pub eq_on: bool,
    pub eq: [f32; 5],
    pub gate_on: bool,
    /// Below this level (dB, 0 is the loudest there can be) the sound is brought down.
    pub gate_db: f32,
    pub comp_on: bool,
    /// 0 to 1: how much the loud parts are brought down and the quiet ones lifted.
    pub comp_amount: f32,
}

impl Default for Fx {
    fn default() -> Self {
        Self {
            strength: 1.0,
            high_pass: false,
            high_pass_hz: 90.0,
            eq_on: false,
            eq: [0.0; 5],
            gate_on: false,
            gate_db: -50.0,
            comp_on: false,
            comp_amount: 0.4,
        }
    }
}

impl Fx {
    /// True when nothing here changes the sound.
    pub fn is_neutral(&self) -> bool {
        !self.high_pass && !self.eq_on && !self.gate_on && !self.comp_on
    }

    /// A tidy value for each field (what a settings file could hold may be anything).
    pub fn clamped(mut self) -> Self {
        self.strength = self.strength.clamp(0.0, 1.0);
        self.high_pass_hz = self.high_pass_hz.clamp(40.0, 300.0);
        for g in &mut self.eq {
            *g = g.clamp(-EQ_RANGE, EQ_RANGE);
        }
        self.gate_db = self.gate_db.clamp(-80.0, -10.0);
        self.comp_amount = self.comp_amount.clamp(0.0, 1.0);
        self
    }
}

/// One change the window asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FxSet {
    Strength(f32),
    HighPass(bool),
    HighPassHz(f32),
    EqOn(bool),
    Eq(usize, f32),
    EqFlat,
    Reset,
    GateOn(bool),
    GateDb(f32),
    CompOn(bool),
    CompAmount(f32),
}

impl Fx {
    pub fn apply(&mut self, change: FxSet) {
        match change {
            FxSet::Strength(v) => self.strength = v,
            FxSet::HighPass(v) => self.high_pass = v,
            FxSet::HighPassHz(v) => self.high_pass_hz = v,
            FxSet::EqOn(v) => self.eq_on = v,
            FxSet::Eq(band, v) => {
                if let Some(g) = self.eq.get_mut(band) {
                    *g = v;
                }
                self.eq_on = true;
            }
            FxSet::EqFlat => self.eq = [0.0; 5],
            FxSet::Reset => *self = Fx::default(),
            FxSet::GateOn(v) => self.gate_on = v,
            FxSet::GateDb(v) => self.gate_db = v,
            FxSet::CompOn(v) => self.comp_on = v,
            FxSet::CompAmount(v) => self.comp_amount = v,
        }
    }
}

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
    fn identity() -> Self {
        Self { b0: 1.0, ..Self::default() }
    }

    fn set(&mut self, b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) {
        self.b0 = b0 / a0;
        self.b1 = b1 / a0;
        self.b2 = b2 / a0;
        self.a1 = a1 / a0;
        self.a2 = a2 / a0;
    }

    fn high_pass(&mut self, hz: f32, rate: f32) {
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * 0.7071);
        self.set((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + alpha, -2.0 * c, 1.0 - alpha);
    }

    fn peaking(&mut self, hz: f32, db: f32, q: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / (2.0 * q);
        self.set(1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a);
    }

    fn low_shelf(&mut self, hz: f32, db: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / 2.0 * 2f32.sqrt();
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

    fn high_shelf(&mut self, hz: f32, db: f32, rate: f32) {
        let a = 10f32.powf(db / 40.0);
        let w = 2.0 * PI * hz / rate;
        let (s, c) = w.sin_cos();
        let alpha = s / 2.0 * 2f32.sqrt();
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

    #[inline]
    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

const RATE: f32 = 48_000.0;

/// The whole chain, with the memory it needs between packets.
pub struct Chain {
    set: Fx,
    /// Rumble filter, then the five bands, for each of the two channels.
    hp: [Biquad; 2],
    eq: [[Biquad; 5]; 2],
    /// The gate: how loud it is now (an envelope), the gain it applies, and how long it stays open.
    gate_env: f32,
    gate_gain: f32,
    gate_hold: f32,
    /// The compressor's envelope and gain (dB).
    comp_env: f32,
    comp_gain_db: f32,
}

impl Default for Chain {
    fn default() -> Self {
        let mut c = Self {
            set: Fx::default(),
            hp: [Biquad::identity(); 2],
            eq: [[Biquad::identity(); 5]; 2],
            gate_env: 0.0,
            gate_gain: 1.0,
            gate_hold: 0.0,
            comp_env: 0.0,
            comp_gain_db: 0.0,
        };
        c.configure(&Fx::default());
        c
    }
}

fn time_k(ms: f32) -> f32 {
    1.0 - (-1.0 / (ms * 0.001 * RATE)).exp()
}

impl Chain {
    /// Takes new settings (call it when they change, not for every packet). The filters keep what
    /// they remembered, so changing a value while talking does not click.
    pub fn configure(&mut self, fx: &Fx) {
        let fx = fx.clone().clamped();
        for f in &mut self.hp {
            f.high_pass(fx.high_pass_hz, RATE);
        }
        for ch in 0..2 {
            for band in 0..5 {
                let f = &mut self.eq[ch][band];
                match band {
                    0 => f.low_shelf(EQ_HZ[0], fx.eq[0], RATE),
                    4 => f.high_shelf(EQ_HZ[4], fx.eq[4], RATE),
                    _ => f.peaking(EQ_HZ[band], fx.eq[band], 1.0, RATE),
                }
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

    /// Changes interleaved audio in place.
    pub fn process(&mut self, samples: &mut [f32], channels: usize) {
        let channels = channels.clamp(1, 2);
        let fx = &self.set;
        if fx.is_neutral() {
            return;
        }
        let (use_hp, use_eq) = (fx.high_pass, fx.eq_on && fx.eq.iter().any(|g| g.abs() > 0.05));
        for frame in samples.chunks_mut(channels) {
            for (ch, x) in frame.iter_mut().enumerate() {
                if use_hp {
                    *x = self.hp[ch].run(*x);
                }
                if use_eq {
                    for band in 0..5 {
                        *x = self.eq[ch][band].run(*x);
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
        let open_at = 10f32.powf(self.set.gate_db / 20.0);
        // A bit lower to close, so it does not flutter at the edge.
        let close_at = open_at * 0.6;
        let (attack, release, env_up, env_down) = (time_k(4.0), time_k(150.0), time_k(2.0), time_k(30.0));
        // How far down it goes: not to silence (that sounds like a hole), about -30 dB.
        let floor = 0.03;
        let hold_samples = 0.25 * RATE;
        for frame in samples.chunks_mut(channels) {
            let level = frame.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let k = if level > self.gate_env { env_up } else { env_down };
            self.gate_env += (level - self.gate_env) * k;
            if self.gate_env >= open_at {
                self.gate_hold = hold_samples;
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
        let amount = self.set.comp_amount;
        let threshold_db = -14.0 - 10.0 * amount;
        let ratio = 1.5 + 4.5 * amount;
        let makeup_db = (threshold_db.abs() * (1.0 - 1.0 / ratio)) * 0.6;
        let (attack, release) = (time_k(8.0), time_k(180.0));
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
    fn a_band_lifts_and_cuts_around_its_frequency() {
        let mut eq = [0.0; 5];
        eq[2] = 9.0;
        let fx = Fx { eq_on: true, eq, ..Fx::default() };
        let at = run(fx.clone(), tone(1000.0, 0.1, 24000));
        let far = run(fx, tone(100.0, 0.1, 24000));
        let gain_db = 20.0 * (rms(&at[12000..]) / (0.1 * 0.7071)).log10();
        assert!((gain_db - 9.0).abs() < 0.6, "about +9 dB at the center, got {gain_db}");
        assert!((rms(&far[12000..]) / (0.1 * 0.7071) - 1.0).abs() < 0.1, "little far away");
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
    fn the_gate_keeps_the_end_of_a_word() {
        let fx = Fx { gate_on: true, gate_db: -40.0, ..Fx::default() };
        let mut input = tone(300.0, 0.2, 4800);
        input.extend(tone(300.0, 0.003, 4800)); // 100 ms of tail right after
        let out = run(fx, input);
        assert!(rms(&out[4800..7200]) > 0.003 * 0.7071 * 0.8, "the first 50 ms after a word are kept");
    }

    #[test]
    fn the_compressor_brings_loud_closer_to_quiet() {
        let fx = Fx { comp_on: true, comp_amount: 0.8, ..Fx::default() };
        let quiet = run(fx.clone(), tone(300.0, 0.05, 48000));
        let loud = run(fx, tone(300.0, 0.6, 48000));
        let before = 0.6 / 0.05;
        let after = rms(&loud[24000..]) / rms(&quiet[24000..]);
        assert!(after < before * 0.7, "the gap shrinks from {before} to {after}");
        assert!(loud.iter().all(|v| v.abs() <= 1.0), "never past full scale");
    }

    #[test]
    fn odd_settings_are_brought_into_range() {
        let fx = Fx { eq: [40.0, -40.0, 0.0, 0.0, 0.0], gate_db: 5.0, strength: 3.0, ..Fx::default() }.clamped();
        assert_eq!((fx.eq[0], fx.eq[1], fx.gate_db, fx.strength), (EQ_RANGE, -EQ_RANGE, -10.0, 1.0));
    }
}

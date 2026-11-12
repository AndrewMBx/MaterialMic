//! A spectrum analyzer for the audio tab (how loud each pitch is), and the long-term average
//! used to adjust the equalizer to a voice.

use std::f32::consts::PI;

/// The size of each analysis, and how many new samples come between two of them.
const N: usize = 2048;
const HOP: usize = 1024;
/// How many bars the display has, from `LOW_HZ` to `HIGH_HZ` on a logarithmic scale.
pub const BINS: usize = 96;
pub const LOW_HZ: f32 = 20.0;
pub const HIGH_HZ: f32 = 20_000.0;
const RATE: f32 = 48_000.0;
/// The quietest level shown (dB); `u8` 0 is this and 255 is 0 dB.
pub const FLOOR_DB: f32 = -100.0;

/// The frequency in the middle of display bar `i`.
pub fn bin_hz(i: usize) -> f32 {
    LOW_HZ * (HIGH_HZ / LOW_HZ).powf(i as f32 / (BINS - 1) as f32)
}

/// A level in dB as one byte for the window, and back.
pub fn db_to_byte(db: f32) -> u8 {
    ((db - FLOOR_DB) / -FLOOR_DB * 255.0).clamp(0.0, 255.0).round() as u8
}

pub fn byte_to_db(b: u8) -> f32 {
    FLOOR_DB + b as f32 / 255.0 * -FLOOR_DB
}

/// A fast Fourier transform of `re`/`im` (the length is a power of two).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / len as f32;
        let (wr, wi) = (ang.cos(), ang.sin());
        for start in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0f32, 0.0f32);
            for k in 0..len / 2 {
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * cr - im[b] * ci, re[b] * ci + im[b] * cr);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
}

pub struct Analyzer {
    ring: Vec<f32>,
    since: usize,
    window: Vec<f32>,
    /// The levels now, in dB, smoothed so the display does not flicker.
    shown: [f32; BINS],
    /// Power (not dB) added up while a voice is being measured, and how many analyses.
    sum: [f64; BINS],
    count: u32,
}

impl Default for Analyzer {
    fn default() -> Self {
        Self {
            ring: Vec::with_capacity(N * 2),
            since: 0,
            window: (0..N).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos()).collect(),
            shown: [FLOOR_DB; BINS],
            sum: [0.0; BINS],
            count: 0,
        }
    }
}

impl Analyzer {
    /// Feeds mono audio. `measure` adds the analyses to the average (while a voice is measured).
    pub fn push(&mut self, mono: &[f32], measure: bool) {
        self.ring.extend_from_slice(mono);
        self.since += mono.len();
        if self.ring.len() > N * 2 {
            let cut = self.ring.len() - N;
            self.ring.drain(..cut);
        }
        while self.since >= HOP && self.ring.len() >= N {
            self.since -= HOP;
            let start = self.ring.len() - N;
            let levels = self.analyse(start);
            for (i, db) in levels.iter().enumerate() {
                // Rises at once, falls slowly: it looks like a meter, not like snow.
                self.shown[i] = if *db > self.shown[i] { *db } else { self.shown[i] * 0.85 + db * 0.15 };
                if measure {
                    self.sum[i] += 10f64.powf(*db as f64 / 10.0);
                }
            }
            if measure {
                self.count += 1;
            }
        }
    }

    fn analyse(&self, start: usize) -> [f32; BINS] {
        let mut re: Vec<f32> = (0..N).map(|i| self.ring[start + i] * self.window[i]).collect();
        let mut im = vec![0.0f32; N];
        fft(&mut re, &mut im);
        let df = RATE / N as f32;
        // 0 dB is a sine as loud as it can be (its peak in a Hann window is amplitude * N / 4).
        let db_at = |k: usize| {
            let m = (re[k] * re[k] + im[k] * im[k]).sqrt() / (N as f32 / 4.0);
            20.0 * m.max(1e-7).log10()
        };
        let mut out = [FLOOR_DB; BINS];
        for (i, slot) in out.iter_mut().enumerate() {
            let (lo, hi) = (bin_hz(i) * (HIGH_HZ / LOW_HZ).powf(-0.5 / (BINS - 1) as f32), bin_hz(i) * (HIGH_HZ / LOW_HZ).powf(0.5 / (BINS - 1) as f32));
            let (k0, k1) = ((lo / df).floor() as usize, (hi / df).ceil() as usize);
            *slot = if k1 > k0 + 1 {
                // Several bins: the loudest of them (so a narrow peak is not averaged away).
                (k0.max(1)..=k1.min(N / 2 - 1)).map(db_at).fold(FLOOR_DB, f32::max)
            } else {
                // Less than a bin: between its two neighbours.
                let pos = bin_hz(i) / df;
                let (a, b) = (pos.floor() as usize, (pos.floor() as usize + 1).min(N / 2 - 1));
                let t = pos - pos.floor();
                db_at(a.max(1)) * (1.0 - t) + db_at(b) * t
            };
        }
        out
    }

    /// The bars for the window: one byte each.
    pub fn bytes(&self) -> Vec<u8> {
        self.shown.iter().map(|db| db_to_byte(*db)).collect()
    }

    /// The average level (dB) of each bar over what was measured, if anything was.
    pub fn average_db(&self) -> Option<[f32; BINS]> {
        if self.count == 0 {
            return None;
        }
        let mut out = [FLOOR_DB; BINS];
        for (o, s) in out.iter_mut().zip(self.sum) {
            *o = 10.0 * (s / self.count as f64).max(1e-12).log10() as f32;
        }
        Some(out)
    }

    pub fn clear_average(&mut self) {
        self.sum = [0.0; BINS];
        self.count = 0;
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// How a voice is wanted to sound, in dB relative to its level at 1 kHz, at the equalizer's five
/// standard bands: a little less rumble, clear and present, and not too bright.
const TARGET: [f32; 5] = [-6.0, -1.0, 0.0, -5.0, -14.0];

/// The gains for the five standard equalizer bands that bring the measured voice (an average
/// spectrum) toward the target: it is a starting point, not a verdict (the person can change it or
/// take it back with Ctrl+Z).
pub fn voice_gains(avg: &[f32; BINS], hz: [f32; 5]) -> [f32; 5] {
    // The level around each band: the average of the bars within a bit more than half an octave.
    let around = |center: f32| {
        let (mut sum, mut n) = (0.0f64, 0);
        for (i, db) in avg.iter().enumerate() {
            let r = bin_hz(i) / center;
            if r > 0.7 && r < 1.42 {
                sum += 10f64.powf(*db as f64 / 10.0);
                n += 1;
            }
        }
        10.0 * (sum / n.max(1) as f64).max(1e-12).log10() as f32
    };
    let reference = around(1000.0);
    let mut out = [0.0; 5];
    for i in 0..5 {
        let relative = around(hz[i]) - reference;
        out[i] = ((TARGET[i] - relative) * 0.9).clamp(-9.0, 9.0);
    }
    out[2] = 0.0;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amp: f32, n: usize) -> Vec<f32> {
        (0..n).map(|i| amp * (2.0 * PI * hz * i as f32 / RATE).sin()).collect()
    }

    #[test]
    fn a_tone_shows_up_at_its_pitch_and_level() {
        let mut a = Analyzer::default();
        a.push(&tone(1000.0, 0.5, 8192), false);
        let bytes = a.bytes();
        let (peak, _) = bytes.iter().enumerate().max_by_key(|(_, b)| **b).unwrap();
        let hz = bin_hz(peak);
        assert!((hz / 1000.0 - 1.0).abs() < 0.1, "the peak is at {hz} Hz");
        // 0.5 is -6 dB.
        assert!((byte_to_db(bytes[peak]) + 6.0).abs() < 1.5, "level {}", byte_to_db(bytes[peak]));
    }

    #[test]
    fn the_fast_transform_finds_a_known_pitch() {
        let n = 1024;
        let mut re: Vec<f32> = (0..n).map(|i| (2.0 * PI * 8.0 * i as f32 / n as f32).sin()).collect();
        let mut im = vec![0.0; n];
        fft(&mut re, &mut im);
        let (k, _) = (0..n / 2).map(|k| (k, re[k] * re[k] + im[k] * im[k])).fold((0, 0.0), |a, b| if b.1 > a.1 { b } else { a });
        assert_eq!(k, 8);
    }

    #[test]
    fn a_voice_with_too_much_bass_and_too_little_treble_is_pulled_back() {
        // A spectrum that is +10 dB at 100 Hz and -10 dB at 3.2 kHz compared with the target.
        let mut avg = [-60.0f32; BINS];
        for (i, v) in avg.iter_mut().enumerate() {
            let hz = bin_hz(i);
            let target = [(100.0, -6.0 + 10.0), (320.0, -1.0), (1000.0, 0.0), (3200.0, -5.0 - 10.0), (9000.0, -14.0)];
            // Linear in log frequency between the target points.
            let mut level = target[0].1;
            for w in target.windows(2) {
                if hz >= w[0].0 && hz <= w[1].0 {
                    let t = (hz / w[0].0).ln() / (w[1].0 / w[0].0).ln();
                    level = w[0].1 + (w[1].1 - w[0].1) * t;
                }
            }
            *v = -30.0 + level;
        }
        let g = voice_gains(&avg, crate::fx::EQ_HZ);
        assert!(g[0] < -2.0, "less bass: {g:?}");
        assert!(g[3] > 2.0, "more presence: {g:?}");
        assert_eq!(g[2], 0.0);
    }
}

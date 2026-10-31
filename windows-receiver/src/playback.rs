//! A small buffer between the network and the sound card. Audio is kept as stereo frames
//! (left, right); mono audio is simply copied to both sides.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

pub const RATE: u32 = 48_000;
/// Samples per channel in a 20 ms packet.
pub const FRAME: usize = 960;
/// How far above the target the buffer may grow (80 ms) before the oldest audio is dropped.
const HEADROOM_FRAMES: usize = FRAME * 4;
const DEFAULT_TARGET_MS: usize = 40;

pub struct Playback {
    /// Interleaved L, R samples.
    queue: Mutex<VecDeque<f32>>,
    primed: AtomicBool,
    /// Frames to collect before (re)starting playback. Follows the network's jitter.
    target: AtomicUsize,
    /// Peaks of the most recent audio (left, right), as f32 bits, for the level meters.
    level_l: AtomicU32,
    level_r: AtomicU32,
    /// Output volume of this playback (1.0 = unchanged); used for the monitor.
    gain: AtomicU32,
    pub underruns: AtomicU64,
    pub dropped: AtomicU64,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            queue: Mutex::new(VecDeque::with_capacity(FRAME * 16)),
            primed: AtomicBool::new(false),
            target: AtomicUsize::new(DEFAULT_TARGET_MS * 48),
            level_l: AtomicU32::new(0),
            level_r: AtomicU32::new(0),
            gain: AtomicU32::new(1f32.to_bits()),
            underruns: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
        }
    }
}

impl Playback {
    /// Adds audio. `channels` is 1 (copied to both sides) or 2 (interleaved).
    pub fn push(&self, samples: &[f32], channels: usize) {
        let target = self.target.load(Ordering::Relaxed);
        let (mut peak_l, mut peak_r) = (0f32, 0f32);
        let mut q = self.queue.lock().unwrap();
        if channels == 2 {
            for pair in samples.chunks_exact(2) {
                peak_l = peak_l.max(pair[0].abs());
                peak_r = peak_r.max(pair[1].abs());
            }
            q.extend(samples.iter().copied());
        } else {
            for &s in samples {
                peak_l = peak_l.max(s.abs());
                q.push_back(s);
                q.push_back(s);
            }
            peak_r = peak_l;
        }
        self.level_l.store(peak_l.to_bits(), Ordering::Relaxed);
        self.level_r.store(peak_r.to_bits(), Ordering::Relaxed);
        if q.len() > (target + HEADROOM_FRAMES) * 2 {
            let excess = q.len() - target * 2;
            q.drain(..excess);
            self.dropped.fetch_add(excess as u64 / 2, Ordering::Relaxed);
        }
    }

    /// Sets how much audio to hold back, in milliseconds (20 to 200).
    pub fn set_target_ms(&self, ms: usize) {
        self.target.store(ms.clamp(20, 200) * 48, Ordering::Relaxed);
    }

    pub fn target_ms(&self) -> usize {
        self.target.load(Ordering::Relaxed) / 48
    }

    pub fn set_gain(&self, gain: f32) {
        self.gain.store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn gain(&self) -> f32 {
        f32::from_bits(self.gain.load(Ordering::Relaxed))
    }

    /// Levels (left, right) of the latest audio from 0 to 1, on a square-root scale
    /// so they move the way the ear hears.
    pub fn levels(&self) -> (f32, f32) {
        let get = |a: &AtomicU32| f32::from_bits(a.load(Ordering::Relaxed)).sqrt().clamp(0.0, 1.0);
        (get(&self.level_l), get(&self.level_r))
    }

    pub fn clear(&self) {
        self.queue.lock().unwrap().clear();
        self.primed.store(false, Ordering::Relaxed);
        self.level_l.store(0, Ordering::Relaxed);
        self.level_r.store(0, Ordering::Relaxed);
    }

    /// Fills `out` with interleaved stereo; silence while priming or on underrun.
    pub fn pull(&self, out: &mut [f32]) {
        let mut q = self.queue.lock().unwrap();
        if !self.primed.load(Ordering::Relaxed) {
            if q.len() >= self.target.load(Ordering::Relaxed) * 2 {
                self.primed.store(true, Ordering::Relaxed);
            } else {
                out.fill(0.0);
                return;
            }
        }
        let gain = self.gain();
        let n = out.len().min(q.len());
        for (slot, sample) in out.iter_mut().zip(q.drain(..n)) {
            *slot = sample * gain;
        }
        if n < out.len() {
            out[n..].fill(0.0);
            self.primed.store(false, Ordering::Relaxed);
            self.underruns.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Linear resampler (stereo) for sound cards that do not run at 48 kHz.
pub struct Resampler {
    ratio: f64,
    pos: f64,
    buf: Vec<f32>,
}

impl Resampler {
    pub fn new(out_rate: u32) -> Self {
        Self { ratio: RATE as f64 / out_rate as f64, pos: 0.0, buf: Vec::new() }
    }

    /// Fills `out` with interleaved stereo frames.
    pub fn fill(&mut self, playback: &Playback, out: &mut [f32]) {
        let mut chunk = [0f32; 960];
        for frame in out.chunks_exact_mut(2) {
            let i = self.pos.floor() as usize;
            while self.buf.len() < (i + 2) * 2 {
                playback.pull(&mut chunk);
                self.buf.extend_from_slice(&chunk);
            }
            let frac = (self.pos - i as f64) as f32;
            for c in 0..2 {
                frame[c] = self.buf[i * 2 + c] * (1.0 - frac) + self.buf[(i + 1) * 2 + c] * frac;
            }
            self.pos += self.ratio;
        }
        let used = self.pos.floor() as usize;
        self.buf.drain(..(used * 2).min(self.buf.len()));
        self.pos -= used as f64;
    }
}

//! A small buffer between the network and the sound card.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

pub const RATE: u32 = 48_000;
pub const FRAME: usize = 960;
/// Wait for this much audio before starting to play (60 ms), so small delays do not cause gaps.
const PRIME: usize = FRAME * 3;
/// If more than this piles up (200 ms), drop the oldest audio so the delay does not grow.
const MAX: usize = FRAME * 10;

pub struct Playback {
    queue: Mutex<VecDeque<f32>>,
    primed: AtomicBool,
    pub underruns: AtomicU64,
    pub dropped: AtomicU64,
}

impl Default for Playback {
    fn default() -> Self {
        Self {
            queue: Mutex::new(VecDeque::with_capacity(MAX + FRAME)),
            primed: AtomicBool::new(false),
            underruns: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
        }
    }
}

impl Playback {
    pub fn push(&self, samples: &[f32]) {
        let mut q = self.queue.lock().unwrap();
        q.extend(samples.iter().copied());
        if q.len() > MAX {
            let excess = q.len() - PRIME;
            q.drain(..excess);
            self.dropped.fetch_add(excess as u64, Ordering::Relaxed);
        }
    }

    pub fn buffered(&self) -> usize {
        self.queue.lock().unwrap().len()
    }

    pub fn clear(&self) {
        self.queue.lock().unwrap().clear();
        self.primed.store(false, Ordering::Relaxed);
    }

    /// Fills `out` with mono samples; silence while priming or on underrun.
    pub fn pull(&self, out: &mut [f32]) {
        let mut q = self.queue.lock().unwrap();
        if !self.primed.load(Ordering::Relaxed) {
            if q.len() >= PRIME {
                self.primed.store(true, Ordering::Relaxed);
            } else {
                out.fill(0.0);
                return;
            }
        }
        let n = out.len().min(q.len());
        for (slot, sample) in out.iter_mut().zip(q.drain(..n)) {
            *slot = sample;
        }
        if n < out.len() {
            out[n..].fill(0.0);
            self.primed.store(false, Ordering::Relaxed);
            self.underruns.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Linear resampler for sound cards that do not run at 48 kHz.
pub struct Resampler {
    ratio: f64,
    pos: f64,
    buf: Vec<f32>,
}

impl Resampler {
    pub fn new(out_rate: u32) -> Self {
        Self { ratio: RATE as f64 / out_rate as f64, pos: 0.0, buf: Vec::new() }
    }

    pub fn fill(&mut self, playback: &Playback, out: &mut [f32]) {
        let mut chunk = [0f32; 480];
        for slot in out.iter_mut() {
            let i = self.pos.floor() as usize;
            while self.buf.len() < i + 2 {
                playback.pull(&mut chunk);
                self.buf.extend_from_slice(&chunk);
            }
            let frac = (self.pos - i as f64) as f32;
            *slot = self.buf[i] * (1.0 - frac) + self.buf[i + 1] * frac;
            self.pos += self.ratio;
        }
        let used = self.pos.floor() as usize;
        self.buf.drain(..used.min(self.buf.len()));
        self.pos -= used as f64;
    }
}

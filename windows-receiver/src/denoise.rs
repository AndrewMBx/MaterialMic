//! Noise suppression on the PC (RNNoise, through the pure-Rust `nnnoiseless` port).
//! It runs here instead of on the phone: it works much better than the phone's built-in
//! effect and costs the phone no battery.

use nnnoiseless::DenoiseState;
use std::collections::VecDeque;

const BLOCK: usize = nnnoiseless::FRAME_SIZE; // 480 samples = 10 ms at 48 kHz

pub struct Denoiser {
    states: [Box<DenoiseState<'static>>; 2],
    input: [Vec<f32>; 2],
    output: [VecDeque<f32>; 2],
    /// The block before the one being cleaned, for each channel: the cleaner answers one block late,
    /// so this is the sound that matches what comes out (for mixing some of the original back).
    previous: [[f32; BLOCK]; 2],
    /// 1: only the cleaned sound; less lets some of the original through.
    strength: f32,
}

impl Default for Denoiser {
    fn default() -> Self {
        Self {
            states: [DenoiseState::new(), DenoiseState::new()],
            input: [Vec::new(), Vec::new()],
            output: [VecDeque::new(), VecDeque::new()],
            previous: [[0.0; BLOCK]; 2],
            strength: 1.0,
        }
    }
}

impl Denoiser {
    /// Cleans interleaved audio (`channels` is 1 or 2) and returns the same amount of audio.
    /// Audio is handled in 10 ms blocks, so the first call may return a little silence.
    pub fn process(&mut self, samples: &[f32], channels: usize) -> Vec<f32> {
        let frames = samples.len() / channels;
        for c in 0..channels {
            for f in 0..frames {
                // RNNoise expects 16-bit sized values.
                self.input[c].push(samples[f * channels + c] * 32768.0);
            }
            while self.input[c].len() >= BLOCK {
                let block: Vec<f32> = self.input[c].drain(..BLOCK).collect();
                let mut cleaned = [0f32; BLOCK];
                let _voice = self.states[c].process_frame(&mut cleaned, &block);
                if self.strength < 0.999 {
                    for (o, d) in cleaned.iter_mut().zip(self.previous[c].iter()) {
                        *o = *o * self.strength + *d * (1.0 - self.strength);
                    }
                }
                self.previous[c].copy_from_slice(&block);
                self.output[c].extend(cleaned);
            }
        }
        let mut out = vec![0f32; frames * channels];
        for c in 0..channels {
            for f in 0..frames {
                out[f * channels + c] = self.output[c].pop_front().unwrap_or(0.0) / 32768.0;
            }
        }
        out
    }

    /// How much of the cleaning is kept (1: all of it).
    pub fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
    }

    /// Forget buffered audio (when switched off or the stream restarts).
    pub fn reset(&mut self) {
        let strength = self.strength;
        *self = Self::default();
        self.strength = strength;
    }
}

#[cfg(test)]
mod lag {
    use super::*;
    #[test]
    fn the_cleaner_answers_one_block_late_which_is_what_the_mix_relies_on() {
        let mut d = Denoiser::default();
        let n = 48000;
        // Harmonic, voice-like tone with a changing envelope.
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 / 48000.0;
                let env = 0.5 + 0.5 * (2.0 * std::f32::consts::PI * 3.0 * t).sin();
                        // A deterministic noise (no period to confuse the lag).
                let mut z = (i as u32).wrapping_mul(2654435761).wrapping_add(12345);
                z ^= z >> 15;
                z = z.wrapping_mul(2246822519);
                z ^= z >> 13;
                ((z % 20000) as f32 / 10000.0 - 1.0) * 0.1 * (0.5 + 0.5 * env)
            })
            .collect();
        let mut y = Vec::new();
        for c in x.chunks(960) {
            y.extend(d.process(c, 1));
        }
        let mut best = (0usize, 0f32);
        for lag in 0..1200usize {
            let s: f32 = (6000..40000).map(|i| x[i - lag] * y[i]).sum();
            if s > best.1 { best = (lag, s); }
        }
        assert_eq!(best.0, BLOCK, "the original that matches the output is one block back");
    }
}

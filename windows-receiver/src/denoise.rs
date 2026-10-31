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
}

impl Default for Denoiser {
    fn default() -> Self {
        Self {
            states: [DenoiseState::new(), DenoiseState::new()],
            input: [Vec::new(), Vec::new()],
            output: [VecDeque::new(), VecDeque::new()],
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
                self.states[c].process_frame(&mut cleaned, &block);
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

    /// Forget buffered audio (when switched off or the stream restarts).
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

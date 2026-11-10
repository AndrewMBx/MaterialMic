//! Noise suppression on the PC (RNNoise, through the pure-Rust `nnnoiseless` port).
//! It runs here instead of on the phone: it works much better than the phone's built-in
//! effect and costs the phone no battery.

use nnnoiseless::DenoiseState;
use std::collections::VecDeque;

const BLOCK: usize = nnnoiseless::FRAME_SIZE; // 480 samples = 10 ms at 48 kHz

/// The gate is off for now: it was heard as making the sound worse. It comes back as an option in
/// the advanced settings of the audio tab.
const GATE_ON: bool = false;

/// RNNoise says for every 10 ms how likely it is a voice. At or above this the gate is open.
const VOICE: f32 = 0.2;
/// How long the gate stays open after the last voice (blocks of 10 ms), so the ends of words and
/// quiet syllables are not cut.
const HOLD: u32 = 30;
/// How far the sound is brought down when there is no voice (about -10 dB): what RNNoise could not
/// take out (keys, a fan's rumble between words) is far below the voice.
const FLOOR: f32 = 0.3;

pub struct Denoiser {
    states: [Box<DenoiseState<'static>>; 2],
    input: [Vec<f32>; 2],
    output: [VecDeque<f32>; 2],
    /// The gate after the cleaner: its gain now, and how many blocks it stays open.
    gate: [f32; 2],
    hold: [u32; 2],
}

impl Default for Denoiser {
    fn default() -> Self {
        Self {
            states: [DenoiseState::new(), DenoiseState::new()],
            input: [Vec::new(), Vec::new()],
            output: [VecDeque::new(), VecDeque::new()],
            gate: [1.0, 1.0],
            hold: [0, 0],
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
                let voice = self.states[c].process_frame(&mut cleaned, &block);
                // After the cleaner, a gate that follows its own idea of "voice": opens at once,
                // closes slowly, and never all the way (so nothing sounds cut off).
                if voice >= VOICE {
                    self.hold[c] = HOLD;
                } else {
                    self.hold[c] = self.hold[c].saturating_sub(1);
                }
                let target = if !GATE_ON || self.hold[c] > 0 { 1.0 } else { FLOOR };
                let from = self.gate[c];
                let to = from + (target - from) * if target > from { 0.7 } else { 0.18 };
                for (i, sample) in cleaned.iter_mut().enumerate() {
                    *sample *= from + (to - from) * (i as f32 + 1.0) / BLOCK as f32;
                }
                self.gate[c] = to;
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

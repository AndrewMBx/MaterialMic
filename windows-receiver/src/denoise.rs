//! Noise suppression on the PC (RNNoise, through the pure-Rust `nnnoiseless` port).
//! It runs here instead of on the phone: it works much better than the phone's built-in
//! effect and costs the phone no battery.
//!
//! The experimental "strong isolation" swaps RNNoise for DeepFilterNet3 (`deep-filter-rt`), which
//! copes better with noise that changes (keys, music, a television) and costs more processor.

#[cfg(feature = "deep")]
use deep_filter_rt::tract::{DfParams, DfTract, RuntimeParams};
use nnnoiseless::DenoiseState;
use std::collections::VecDeque;
use std::sync::mpsc;

/// Whether this program has strong isolation inside it. It is a build option: with it the program is
/// about 25 MB bigger (the model and the code that runs it), so the usual build leaves it out.
pub const STRONG: bool = cfg!(feature = "deep");

const BLOCK: usize = nnnoiseless::FRAME_SIZE; // 480 samples = 10 ms at 48 kHz

/// What one channel's model is: DeepFilterNet3, or nothing when the program is built without it (the
/// installer has no use for it and does not carry its 8 MB model and the code that runs it).
#[cfg(feature = "deep")]
type Model = DfTract;
#[cfg(not(feature = "deep"))]
type Model = ();

/// DeepFilterNet3, one model per channel, working in 10 ms blocks like RNNoise.
struct Deep {
    models: Vec<Model>,
    input: Vec<Vec<f32>>,
    output: Vec<VecDeque<f32>>,
    /// The strength the models were last set for.
    set_for: f32,
}

impl Deep {
    fn new(models: Vec<Model>) -> Self {
        let n = models.len();
        Self { models, input: vec![Vec::new(); n], output: vec![VecDeque::new(); n], set_for: -1.0 }
    }

    /// DeepFilterNet limits how much it takes away instead of mixing the original back: all of it
    /// at 100%, and less and less (quadratically, so the lower half of the slider is gentle) below.
    fn limit_for(strength: f32) -> f32 {
        if strength >= 0.999 { 100.0 } else { 60.0 * strength * strength }
    }

    #[cfg(not(feature = "deep"))]
    fn process(&mut self, samples: &[f32], _channels: usize, _strength: f32) -> Vec<f32> {
        samples.to_vec()
    }

    #[cfg(feature = "deep")]
    fn process(&mut self, samples: &[f32], channels: usize, strength: f32) -> Vec<f32> {
        if (strength - self.set_for).abs() > 1e-4 {
            self.set_for = strength;
            for m in &mut self.models {
                m.set_atten_lim(Self::limit_for(strength));
            }
        }
        let frames = samples.len() / channels;
        for c in 0..channels {
            let hop = self.models[c].hop_size;
            for f in 0..frames {
                self.input[c].push(samples[f * channels + c]);
            }
            while self.input[c].len() >= hop {
                let block: Vec<f32> = self.input[c].drain(..hop).collect();
                let noisy = ndarray::Array2::from_shape_vec((1, hop), block.clone()).expect("one row");
                let mut cleaned = ndarray::Array2::<f32>::zeros((1, hop));
                match self.models[c].process(noisy.view(), cleaned.view_mut()) {
                    Ok(_) => self.output[c].extend(cleaned.iter().copied()),
                    // The model failed on this block: the sound goes through as it came.
                    Err(_) => self.output[c].extend(block),
                }
            }
        }
        let mut out = vec![0f32; frames * channels];
        for c in 0..channels {
            for f in 0..frames {
                out[f * channels + c] = self.output[c].pop_front().unwrap_or(0.0);
            }
        }
        out
    }
}

/// Loads the models away from the audio thread: reading and preparing them takes a moment.
#[cfg(not(feature = "deep"))]
fn load_deep(_channels: usize) -> mpsc::Receiver<Option<Vec<Model>>> {
    let (tx, rx) = mpsc::channel();
    let _ = tx.send(None);
    rx
}

#[cfg(feature = "deep")]
fn load_deep(channels: usize) -> mpsc::Receiver<Option<Vec<Model>>> {
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new().name("deepfilter-load".into()).spawn(move || {
        let models: Option<Vec<DfTract>> = (0..channels)
            .map(|_| DfTract::new(DfParams::default(), &RuntimeParams::default()).ok())
            .collect();
        let _ = tx.send(models);
    });
    rx
}

pub struct Denoiser {
    /// Strong isolation asked for (DeepFilterNet3 instead of RNNoise).
    deep_wanted: bool,
    deep: Option<Deep>,
    loading: Option<mpsc::Receiver<Option<Vec<Model>>>>,
    /// The models could not be loaded: RNNoise stays.
    deep_failed: bool,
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
            deep_wanted: false,
            deep: None,
            loading: None,
            deep_failed: false,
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
        if self.deep_wanted && !self.deep_failed {
            self.poll_deep(channels);
        }
        if let Some(deep) = self.deep.as_mut() {
            return deep.process(samples, channels, self.strength);
        }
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

    /// Starts loading the strong isolation's models when asked for (RNNoise works meanwhile) and
    /// switches to them once they are ready.
    fn poll_deep(&mut self, channels: usize) {
        if self.deep.as_ref().is_some_and(|d| d.models.len() != channels) {
            self.deep = None;
        }
        if self.deep.is_some() {
            return;
        }
        let rx = self.loading.get_or_insert_with(|| load_deep(channels));
        match rx.try_recv() {
            Ok(Some(models)) => {
                self.loading = None;
                self.deep = Some(Deep::new(models));
                // What RNNoise had not played yet belongs to the old way of cleaning.
                for c in 0..2 {
                    self.input[c].clear();
                    self.output[c].clear();
                }
            }
            Ok(None) | Err(mpsc::TryRecvError::Disconnected) => {
                self.loading = None;
                self.deep_failed = true;
            }
            Err(mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Strong isolation (DeepFilterNet3) instead of RNNoise. It takes a moment to start, and RNNoise
    /// is used until it is ready.
    pub fn set_deep(&mut self, on: bool) {
        if on == self.deep_wanted {
            return;
        }
        self.deep_wanted = on;
        if !on {
            self.deep = None;
            self.loading = None;
            self.deep_failed = false;
            for c in 0..2 {
                self.input[c].clear();
                self.output[c].clear();
            }
        }
    }

    /// True while the strong isolation is the one cleaning the sound.
    pub fn deep_running(&self) -> bool {
        self.deep.is_some()
    }

    /// How much of the cleaning is kept (1: all of it).
    pub fn set_strength(&mut self, strength: f32) {
        self.strength = strength.clamp(0.0, 1.0);
    }

    /// Forget buffered audio (when switched off or the stream restarts).
    pub fn reset(&mut self) {
        let (strength, deep) = (self.strength, self.deep_wanted);
        *self = Self::default();
        self.strength = strength;
        // The models stay wanted; they are loaded again when the cleaning starts again.
        self.deep_wanted = deep;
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

#[cfg(all(test, feature = "deep"))]
mod deep {
    use super::*;

    fn noise(n: usize, seed: u32) -> Vec<f32> {
        (0..n)
            .map(|i| {
                let mut z = (i as u32).wrapping_mul(2654435761).wrapping_add(seed);
                z ^= z >> 15;
                z = z.wrapping_mul(2246822519);
                z ^= z >> 13;
                ((z % 20000) as f32 / 10000.0 - 1.0) * 0.1
            })
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    /// Feeds 10 ms chunks until the strong isolation has taken over (RNNoise works meanwhile).
    fn wait_for_deep(d: &mut Denoiser, channels: usize) {
        let chunk = vec![0.0f32; 480 * channels];
        for _ in 0..3000 {
            d.process(&chunk, channels);
            if d.deep_running() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the strong isolation never became ready");
    }

    #[test]
    fn strong_isolation_takes_over_when_ready_keeps_the_length_and_removes_noise() {
        let mut d = Denoiser::default();
        d.set_deep(true);
        assert!(!d.deep_running(), "RNNoise works until the models are loaded");
        // While loading, the sound still comes out (the length is the same).
        let out = d.process(&noise(960, 1), 1);
        assert_eq!(out.len(), 960);
        wait_for_deep(&mut d, 1);
        let x = noise(48000, 7);
        let mut y = Vec::new();
        for c in x.chunks(960) {
            let o = d.process(c, 1);
            assert_eq!(o.len(), c.len());
            y.extend(o);
        }
        assert!(y.iter().all(|v| v.is_finite()));
        let (before, after) = (rms(&x[24000..]), rms(&y[24000..]));
        assert!(after < before * 0.5, "noise goes down: {before} -> {after}");
        // Back to RNNoise when switched off.
        d.set_deep(false);
        assert!(!d.deep_running());
        assert_eq!(d.process(&x[..960], 1).len(), 960);
    }

    #[test]
    fn strong_isolation_works_for_stereo_and_a_lower_strength_lets_more_through() {
        let mut d = Denoiser::default();
        d.set_deep(true);
        wait_for_deep(&mut d, 2);
        let mono = noise(48000, 11);
        let stereo: Vec<f32> = mono.iter().flat_map(|v| [*v, *v]).collect();
        let run = |d: &mut Denoiser, strength: f32| {
            d.set_strength(strength);
            let mut y = Vec::new();
            for c in stereo.chunks(1920) {
                y.extend(d.process(c, 2));
            }
            assert_eq!(y.len(), stereo.len());
            rms(&y[48000..])
        };
        let full = run(&mut d, 1.0);
        let none = run(&mut d, 0.0);
        let half = run(&mut d, 0.5);
        assert!(full < half && half < none, "{full} < {half} < {none}");
        assert!(none > rms(&stereo[48000..]) * 0.9, "no cleaning at 0%");
    }

    /// `cargo test --release denoise::deep::speed -- --ignored --nocapture`: how much of one core.
    #[test]
    #[ignore]
    fn speed() {
        let started = std::time::Instant::now();
        let mut d = Denoiser::default();
        d.set_deep(true);
        wait_for_deep(&mut d, 1);
        eprintln!("ready after {:?}", started.elapsed());
        let x = noise(48000 * 10, 3);
        let t = std::time::Instant::now();
        for c in x.chunks(960) {
            d.process(c, 1);
        }
        eprintln!("10 s of mono took {:?} = {:.1}% of one core", t.elapsed(), t.elapsed().as_secs_f32() * 10.0);
        let mut r = Denoiser::default();
        let t = std::time::Instant::now();
        for c in x.chunks(960) {
            r.process(c, 1);
        }
        eprintln!("RNNoise: {:?} = {:.1}%", t.elapsed(), t.elapsed().as_secs_f32() * 10.0);
    }
}

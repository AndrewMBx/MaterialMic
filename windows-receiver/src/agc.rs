//! Automatic gain on the PC: quiet voices come up and loud ones come down toward one steady
//! level. It is for phones whose own microphone has no automatic gain.

/// Where the voice is brought to (the peak of what is being said), as a fraction of full scale.
const TARGET: f32 = 0.30;
/// Below this the sound is room noise, not a voice: the gain is not raised for it.
const NOISE_FLOOR: f32 = 0.004;
/// The most it lifts (x8 is about +18 dB) and the most it lowers.
const MAX_GAIN: f32 = 8.0;
const MIN_GAIN: f32 = 0.35;

pub struct Agc {
    gain: f32,
    envelope: f32,
}

impl Default for Agc {
    fn default() -> Self {
        Self { gain: 1.0, envelope: 0.0 }
    }
}

impl Agc {
    /// Back to no change (when it is turned off, so it starts fresh next time).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Changes interleaved audio in place. `rate` is the sample rate of one channel.
    pub fn process(&mut self, samples: &mut [f32], channels: usize, rate: f32) {
        let step = |ms: f32| 1.0 - (-1.0 / (ms * 0.001 * rate)).exp();
        let (peak_up, peak_down) = (step(3.0), step(250.0));
        let (gain_down, gain_up) = (step(8.0), step(600.0));
        for frame in samples.chunks_mut(channels.max(1)) {
            let level = frame.iter().fold(0.0f32, |m, x| m.max(x.abs()));
            // The level the speech is at: follows peaks quickly and lets go slowly.
            let k = if level > self.envelope { peak_up } else { peak_down };
            self.envelope += (level - self.envelope) * k;
            let wanted = if self.envelope < NOISE_FLOOR { self.gain } else { (TARGET / self.envelope).clamp(MIN_GAIN, MAX_GAIN) };
            // Lowering is quick (a shout must not blast), lifting is slow (breaths are not boosted).
            let k = if wanted < self.gain { gain_down } else { gain_up };
            self.gain += (wanted - self.gain) * k;
            for x in frame.iter_mut() {
                *x = soft_limit(*x * self.gain);
            }
        }
    }
}

/// Leaves quiet sound alone and bends anything above 0.6 smoothly toward 1.0.
fn soft_limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.6 {
        x
    } else {
        x.signum() * (0.6 + 0.4 * ((a - 0.6) / 0.4).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(amplitude: f32, frames: usize) -> Vec<f32> {
        (0..frames).map(|i| amplitude * (i as f32 * 0.07).sin()).collect()
    }

    fn peak(x: &[f32]) -> f32 {
        x.iter().fold(0.0, |m, v| m.max(v.abs()))
    }

    #[test]
    fn a_quiet_voice_is_brought_up_and_a_loud_one_down() {
        let mut quiet = tone(0.03, 48000 * 4);
        Agc::default().process(&mut quiet, 1, 48000.0);
        let after = peak(&quiet[48000 * 3..]);
        assert!(after > 0.18 && after < 0.45, "quiet voice ended at {after}");

        let mut loud = tone(0.9, 48000 * 4);
        Agc::default().process(&mut loud, 1, 48000.0);
        let after = peak(&loud[48000 * 3..]);
        assert!(after < 0.5 && after > 0.15, "loud voice ended at {after}");
        assert!(peak(&loud) <= 1.0);
    }

    #[test]
    fn room_noise_is_not_lifted_and_stereo_stays_in_step() {
        let mut hiss = tone(0.002, 48000 * 2);
        Agc::default().process(&mut hiss, 1, 48000.0);
        assert!(peak(&hiss) < 0.003, "the hiss was lifted to {}", peak(&hiss));
        // The two channels get the same gain, so the picture between them does not move.
        let mut st: Vec<f32> = tone(0.05, 48000).iter().flat_map(|v| [*v, *v * 0.5]).collect();
        Agc::default().process(&mut st, 2, 48000.0);
        for f in st.chunks(2).skip(2000) {
            if f[0].abs() > 0.01 {
                assert!((f[1] / f[0] - 0.5).abs() < 0.01);
            }
        }
    }
}

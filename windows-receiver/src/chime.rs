//! The small sound played when the microphone is muted or unmuted: two soft notes, falling
//! when muting and rising when unmuting. Made here, so no sound file is needed.

const RATE: u32 = 24_000;

/// Muting is always lower than unmuting, so the two are never confused: the base pitch is a few
/// semitones down for muting and up for unmuting.
const BASE_SHIFT: f32 = 2.5;

/// The sound as designed: no variation.
pub fn wav(muted: bool) -> Vec<u8> {
    wav_with(muted, if muted { -BASE_SHIFT } else { BASE_SHIFT }, 1.0, 1.0)
}

/// The sound with a little random change each time (pitch within a semitone, loudness and length
/// by a few percent), so hearing it many times does not get tiresome. The change is smaller than
/// the gap between muting and unmuting, so muting stays lower.
pub fn varied(muted: bool) -> Vec<u8> {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let base = if muted { -BASE_SHIFT } else { BASE_SHIFT };
    wav_with(muted, base + rng.gen_range(-1.0..1.0), rng.gen_range(0.8..1.0), rng.gen_range(0.9..1.12))
}

/// The sound of a phone connecting (three notes going up) or going away (three going down),
/// softer than the mute sound and with its own notes so the two are not mixed up. With `vary` it
/// changes a little each time.
pub fn link(connected: bool, vary: bool) -> Vec<u8> {
    use rand::Rng;
    let (semitones, gain, stretch) = if vary {
        let mut rng = rand::thread_rng();
        (rng.gen_range(-1.0..1.0), rng.gen_range(0.75..0.9), rng.gen_range(0.92..1.1))
    } else {
        (0.0, 0.85, 1.0)
    };
    let notes: [(f32, f32); 3] = if connected {
        [(440.0, 0.06), (554.4, 0.06), (659.3, 0.14)]
    } else {
        [(659.3, 0.06), (554.4, 0.06), (392.0, 0.14)]
    };
    render(&notes, semitones, gain, stretch)
}

/// A mono 16-bit WAV file in memory. `semitones` shifts the pitch, `gain` the loudness (0 to 1)
/// and `stretch` the length.
pub fn wav_with(muted: bool, semitones: f32, gain: f32, stretch: f32) -> Vec<u8> {
    let notes: [(f32, f32); 2] = if muted { [(784.0, 0.075), (523.0, 0.11)] } else { [(523.0, 0.075), (784.0, 0.11)] };
    render(&notes, semitones, gain, stretch)
}

fn render(notes: &[(f32, f32)], semitones: f32, gain: f32, stretch: f32) -> Vec<u8> {
    let shift = 2f32.powf(semitones / 12.0);
    let notes: Vec<(f32, f32)> = notes.iter().map(|&(f, d)| (f * shift, d * stretch)).collect();
    let mut samples: Vec<i16> = Vec::new();
    for &(freq, secs) in &notes {
        let n = (RATE as f32 * secs) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            // A quick attack and a smooth fade keep it from clicking.
            let attack = (t / 0.006).min(1.0);
            let fade = (1.0 - i as f32 / n as f32).powf(1.6);
            let tone = (2.0 * std::f32::consts::PI * freq * t).sin() + 0.25 * (4.0 * std::f32::consts::PI * freq * t).sin();
            samples.push((tone * attack * fade * 0.3 * gain * i16::MAX as f32) as i16);
        }
    }
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::wav;

    #[test]
    fn both_sounds_are_valid_wav_files() {
        for muted in [true, false] {
            let w = wav(muted);
            assert_eq!(&w[..4], b"RIFF");
            assert_eq!(&w[8..12], b"WAVE");
            let data = u32::from_le_bytes(w[40..44].try_into().unwrap()) as usize;
            assert_eq!(w.len(), 44 + data);
            assert!(w[44..].chunks(2).any(|c| c != [0, 0]));
        }
        assert_ne!(wav(true), wav(false));
        assert_ne!(super::link(true, false), super::link(false, false));
        assert_eq!(&super::link(true, true)[..4], b"RIFF");
        // Variations are valid too, and not all the same.
        let a = super::varied(true);
        let b = super::varied(true);
        assert_eq!(&a[..4], b"RIFF");
        assert_ne!(a, b);
    }
}

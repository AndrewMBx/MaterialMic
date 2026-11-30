//! The small sound played when the microphone is muted or unmuted: two soft notes, falling
//! when muting and rising when unmuting. Made here, so no sound file is needed.

const RATE: u32 = 24_000;

/// The drum has a soft tick with high content, so it is made at a higher rate.
const DRUM_RATE: u32 = 48_000;

/// Muting is always lower than unmuting, so the two are never confused: the base pitch is a few
/// semitones down for muting and up for unmuting.
const BASE_SHIFT: f32 = 2.5;

/// The sound of muting (`muted`) or unmuting. By default a soft drum; with `classic` the first
/// sounds (plain notes). With `vary` it changes a little each time.
pub fn mute_sound(muted: bool, vary: bool, classic: bool) -> Vec<u8> {
    if classic {
        return if vary { varied(muted) } else { wav(muted) };
    }
    let notes: &[f32] = if muted { &[G4, D4] } else { &[D4, A4] };
    drum_sound(notes, 0.10, vary)
}

/// The sound of a phone connecting (three notes going up) or going away (three going down).
pub fn link_sound(connected: bool, vary: bool, classic: bool) -> Vec<u8> {
    if classic {
        return link(connected, vary);
    }
    let notes: &[f32] = if connected { &[C4, E4, G4] } else { &[G4, E4, C4] };
    drum_sound(notes, 0.11, vary)
}

const C4: f32 = 261.63;
const D4: f32 = 293.66;
const E4: f32 = 329.63;
const G4: f32 = 392.0;
const A4: f32 = 440.0;

fn drum_sound(notes: &[f32], gap: f32, vary: bool) -> Vec<u8> {
    if vary {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        drum(notes, gap, rng.gen_range(-0.7..0.7), rng.gen_range(0.8..1.0), rng.gen_range(0.92..1.1), rng.gen())
    } else {
        drum(notes, gap, 0.0, 1.0, 1.0, 0x9E37_79B9)
    }
}

/// Soft tongue-drum notes: a round tone with a little overtone, a tiny fall in pitch and a soft
/// wooden tick when struck. Each note is cut short as the next one starts, so they never blur;
/// the last one rings out.
fn drum(notes: &[f32], gap: f32, semitones: f32, gain: f32, stretch: f32, seed: u32) -> Vec<u8> {
    use std::f32::consts::PI;
    let shift = 2f32.powf(semitones / 12.0);
    let gap = gap * stretch;
    let tau = 0.28 * stretch;
    let rate = DRUM_RATE as f32;
    let ring = 1.0 * stretch;
    let total = ((gap * (notes.len() as f32 - 1.0) + ring) * rate) as usize + 1;
    let mut mix = vec![0f32; total];
    let mut rng = seed | 1;
    // One-pole filters whose difference is a band of noise (about 700 Hz to 2.6 kHz).
    let hi = 1.0 - (-2.0 * PI * 2600.0 / rate).exp();
    let lo = 1.0 - (-2.0 * PI * 700.0 / rate).exp();
    for (i, &freq) in notes.iter().enumerate() {
        let last = i + 1 == notes.len();
        let len = ((if last { ring } else { gap + 0.05 }) * rate) as usize;
        let amp = if notes.len() == 3 && !last { 0.7 } else { 1.0 };
        let start = (i as f32 * gap * rate) as usize;
        let (mut phase, mut hi_s, mut lo_s) = (0f32, 0f32, 0f32);
        let fade = (0.05 * rate) as usize;
        for j in 0..len {
            let t = j as f32 / rate;
            let drop = 1.0 + 0.04 * (-t / 0.02).exp();
            phase += 2.0 * PI * freq * shift * drop / rate;
            let body = phase.sin() * (-t / tau).exp()
                + 0.15 * (phase * 2.0 * 1.002).sin() * (-t / (tau * 0.5)).exp()
                + 0.04 * (phase * 3.0).sin() * (-t / (tau * 0.25)).exp();
            rng ^= rng << 13;
            rng ^= rng >> 17;
            rng ^= rng << 5;
            let noise = (rng as f32 / u32::MAX as f32 * 2.0 - 1.0) * 1.7;
            hi_s += hi * (noise - hi_s);
            lo_s += lo * (noise - lo_s);
            let tick = (hi_s - lo_s) * 0.25 * (-t / 0.012).exp();
            let mut v = (body + tick) * (t / 0.004).min(1.0) * amp;
            if !last && j + fade > len {
                v *= (len - j) as f32 / fade as f32;
            }
            if let Some(slot) = mix.get_mut(start + j) {
                *slot += v;
            }
        }
    }
    // Soft limiting, then the level of the whole sound.
    let mut peak = 0f32;
    for v in mix.iter_mut() {
        *v = (*v * 1.05).tanh();
        peak = peak.max(v.abs());
    }
    let scale = if peak > 0.0 { 0.29 * gain / peak } else { 0.0 };
    let tail = (0.02 * rate) as usize;
    let n = mix.len();
    let samples: Vec<i16> = mix
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let f = if k + tail > n { (n - k) as f32 / tail as f32 } else { 1.0 };
            (v * scale * f * i16::MAX as f32) as i16
        })
        .collect();
    wav_bytes(&samples, DRUM_RATE)
}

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
    wav_bytes(&samples, RATE)
}

/// A mono 16-bit WAV file from samples.
fn wav_bytes(samples: &[i16], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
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
        // The drum (the default) and the classic sounds are valid and different from each other.
        for classic in [false, true] {
            for vary in [false, true] {
                let m = super::mute_sound(true, vary, classic);
                let l = super::link_sound(true, vary, classic);
                assert_eq!(&m[..4], b"RIFF");
                let data = u32::from_le_bytes(m[40..44].try_into().unwrap()) as usize;
                assert_eq!(m.len(), 44 + data);
                assert!(m[44..].chunks(2).any(|c| c != [0, 0]));
                assert_eq!(&l[..4], b"RIFF");
            }
        }
        assert_ne!(super::mute_sound(true, false, false), super::mute_sound(true, false, true));
        assert_ne!(super::mute_sound(true, false, false), super::mute_sound(false, false, false));
        assert_ne!(super::link_sound(true, false, false), super::link_sound(false, false, false));
        // Never louder than the level meant, and not silent.
        let w = super::mute_sound(false, false, false);
        let peak = w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
        assert!(peak > 5000 && peak < 12000, "peak {peak}");
        assert_eq!(&super::link(true, true)[..4], b"RIFF");
        // Variations are valid too, and not all the same.
        let a = super::varied(true);
        let b = super::varied(true);
        assert_eq!(&a[..4], b"RIFF");
        assert_ne!(a, b);
    }
}

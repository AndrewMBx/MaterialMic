//! The small sound played when the microphone is muted or unmuted: two soft notes, falling
//! when muting and rising when unmuting. Made here, so no sound file is needed.

const RATE: u32 = 24_000;

/// A mono 16-bit WAV file in memory.
pub fn wav(muted: bool) -> Vec<u8> {
    let notes: [(f32, f32); 2] = if muted { [(784.0, 0.075), (523.0, 0.11)] } else { [(523.0, 0.075), (784.0, 0.11)] };
    let mut samples: Vec<i16> = Vec::new();
    for (freq, secs) in notes {
        let n = (RATE as f32 * secs) as usize;
        for i in 0..n {
            let t = i as f32 / RATE as f32;
            // A quick attack and a smooth fade keep it from clicking.
            let attack = (t / 0.006).min(1.0);
            let fade = (1.0 - i as f32 / n as f32).powf(1.6);
            let tone = (2.0 * std::f32::consts::PI * freq * t).sin() + 0.25 * (4.0 * std::f32::consts::PI * freq * t).sin();
            samples.push((tone * attack * fade * 0.3 * i16::MAX as f32) as i16);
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
    }
}

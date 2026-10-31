//! Sends the audio to a Windows output device (for example "CABLE Input" from VB-CABLE).

use crate::playback::Playback;
use anyhow::Result;
use std::sync::Arc;

/// Keeps the output stream alive while it is held.
pub struct Output {
    _stream: Box<dyn std::any::Any>,
    pub device_name: String,
}

#[cfg(windows)]
pub fn start(device_hint: &str, playback: Arc<Playback>) -> Result<Output> {
    use crate::playback::{Resampler, RATE};
    use anyhow::{anyhow, bail};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let hint = device_hint.to_lowercase();
    let mut chosen = None;
    for device in host.output_devices()? {
        if let Ok(name) = device.name() {
            if name.to_lowercase().contains(&hint) {
                chosen = Some(device);
                break;
            }
        }
    }
    let device = match chosen {
        Some(d) => d,
        None => {
            eprintln!("Output \"{device_hint}\" not found; using the default output instead.");
            host.default_output_device().ok_or_else(|| anyhow!("no output device"))?
        }
    };
    let name = device.name().unwrap_or_else(|_| "unknown".into());

    let config = device
        .supported_output_configs()?
        .filter(|c| c.sample_format() == cpal::SampleFormat::F32)
        .find(|c| c.min_sample_rate().0 <= RATE && c.max_sample_rate().0 >= RATE)
        .map(|c| c.with_sample_rate(cpal::SampleRate(RATE)))
        .or_else(|| device.default_output_config().ok())
        .ok_or_else(|| anyhow!("no usable output format"))?;
    if config.sample_format() != cpal::SampleFormat::F32 {
        bail!("the output device does not offer 32-bit float audio");
    }
    let channels = config.channels() as usize;
    let rate = config.sample_rate().0;
    let mut resampler = (rate != RATE).then(|| Resampler::new(rate));
    let mut stereo = Vec::<f32>::new();

    let stream = device.build_output_stream(
        &config.into(),
        move |data: &mut [f32], _| {
            let frames = data.len() / channels;
            stereo.resize(frames * 2, 0.0);
            match resampler.as_mut() {
                Some(r) => r.fill(&playback, &mut stereo),
                None => playback.pull(&mut stereo),
            }
            for (frame, lr) in data.chunks_mut(channels).zip(stereo.chunks_exact(2)) {
                match channels {
                    1 => frame[0] = (lr[0] + lr[1]) * 0.5,
                    _ => {
                        frame[0] = lr[0];
                        frame[1] = lr[1];
                        frame[2..].fill(0.0);
                    }
                }
            }
        },
        |err| eprintln!("Output error: {err}"),
        None,
    )?;
    stream.play()?;
    Ok(Output { _stream: Box::new(stream), device_name: name })
}

#[cfg(not(windows))]
pub fn start(_device_hint: &str, playback: Arc<Playback>) -> Result<Output> {
    // Development builds on other systems just drain the buffer in real time.
    std::thread::spawn(move || {
        let mut sink = [0f32; 1920];
        loop {
            std::thread::sleep(std::time::Duration::from_millis(20));
            playback.pull(&mut sink);
        }
    });
    Ok(Output { _stream: Box::new(()), device_name: "none (not Windows)".into() })
}

/// Names of the output devices on this PC (empty on other systems).
#[cfg(windows)]
pub fn list_outputs() -> Vec<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    cpal::default_host()
        .output_devices()
        .map(|devices| devices.filter_map(|d| d.name().ok()).collect())
        .unwrap_or_default()
}

#[cfg(not(windows))]
pub fn list_outputs() -> Vec<String> {
    Vec::new()
}

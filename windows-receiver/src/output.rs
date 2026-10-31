//! Sends the audio to Windows output devices: the main one (for example "CABLE Input" from
//! VB-CABLE, so apps see a microphone) and, if wanted, a second one to listen on the PC.
//!
//! cpal streams must stay on the thread that made them, so a small manager thread owns them
//! and the rest of the program talks to it with commands.

use crate::playback::Playback;
use anyhow::Result;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

/// Keeps the output stream alive while it is held.
pub struct Output {
    _stream: Box<dyn std::any::Any>,
    /// The device actually used.
    pub device_name: String,
    /// False if the wanted device was not found and the Windows default was used instead.
    pub found: bool,
}

/// Opens an output. `wanted` is matched against device names (exact first, then "contains");
/// empty means the Windows default.
#[cfg(windows)]
pub fn start(wanted: &str, playback: Arc<Playback>) -> Result<Output> {
    use crate::playback::{Resampler, RATE};
    use anyhow::{anyhow, bail};
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let wanted_lower = wanted.to_lowercase();
    let mut exact = None;
    let mut partial = None;
    if !wanted.is_empty() {
        for device in host.output_devices()? {
            if let Ok(name) = device.name() {
                let lower = name.to_lowercase();
                if lower == wanted_lower && exact.is_none() {
                    exact = Some(device);
                } else if lower.contains(&wanted_lower) && partial.is_none() {
                    partial = Some(device);
                }
            }
        }
    }
    let found = wanted.is_empty() || exact.is_some() || partial.is_some();
    let device = match exact.or(partial) {
        Some(d) => d,
        None => host.default_output_device().ok_or_else(|| anyhow!("no output device"))?,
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
    Ok(Output { _stream: Box::new(stream), device_name: name, found })
}

#[cfg(not(windows))]
pub fn start(wanted: &str, playback: Arc<Playback>) -> Result<Output> {
    use std::sync::atomic::{AtomicBool, Ordering};

    // Development builds on other systems just drain the buffer in real time.
    struct Drain(Arc<AtomicBool>);
    impl Drop for Drain {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    std::thread::spawn(move || {
        let mut sink = [0f32; 1920];
        while !flag.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            playback.pull(&mut sink);
        }
    });
    let device_name = if wanted.is_empty() { "none (not Windows)".to_string() } else { wanted.to_string() };
    Ok(Output { _stream: Box::new(Drain(stop)), device_name, found: true })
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

// ---- Manager ----

enum Command {
    /// Main output, by (part of) the device name.
    SetOutput(String),
    /// Monitor output: `None` turns it off, `Some("")` is the Windows default.
    SetMonitor(Option<String>),
}

/// What the manager reports back for the window.
#[derive(Default, Clone, Debug)]
pub struct OutputStatus {
    pub current: String,
    pub error: Option<String>,
    pub monitor_current: Option<String>,
    pub monitor_error: Option<String>,
}

#[derive(Clone)]
pub struct AudioOut {
    tx: Sender<Command>,
    status: Arc<Mutex<OutputStatus>>,
}

impl AudioOut {
    /// Starts the manager thread. Nothing plays until a command is sent.
    pub fn spawn(main: Arc<Playback>, monitor: Arc<Playback>) -> Self {
        let (tx, rx) = mpsc::channel::<Command>();
        let status = Arc::new(Mutex::new(OutputStatus::default()));
        let shared = status.clone();
        std::thread::spawn(move || {
            let mut main_out: Option<Output> = None;
            let mut monitor_out: Option<Output> = None;
            for command in rx {
                match command {
                    Command::SetOutput(name) => {
                        main_out = None; // Release the old device first.
                        let result = start(&name, main.clone());
                        let mut st = shared.lock().unwrap();
                        match result {
                            Ok(out) => {
                                st.current = out.device_name.clone();
                                st.error = (!out.found).then(|| format!("{name}: not found"));
                                main_out = Some(out);
                            }
                            Err(e) => {
                                st.current.clear();
                                st.error = Some(format!("{e:#}"));
                            }
                        }
                    }
                    Command::SetMonitor(device) => {
                        monitor_out = None;
                        let mut st = shared.lock().unwrap();
                        st.monitor_current = None;
                        st.monitor_error = None;
                        if let Some(name) = device {
                            match start(&name, monitor.clone()) {
                                Ok(out) => {
                                    st.monitor_current = Some(out.device_name.clone());
                                    st.monitor_error = (!out.found).then(|| format!("{name}: not found"));
                                    monitor_out = Some(out);
                                }
                                Err(e) => st.monitor_error = Some(format!("{e:#}")),
                            }
                        }
                    }
                }
            }
            drop((main_out, monitor_out));
        });
        Self { tx, status }
    }

    pub fn set_output(&self, name: &str) {
        let _ = self.tx.send(Command::SetOutput(name.to_string()));
    }

    pub fn set_monitor(&self, device: Option<&str>) {
        let _ = self.tx.send(Command::SetMonitor(device.map(str::to_string)));
    }

    pub fn status(&self) -> OutputStatus {
        self.status.lock().unwrap().clone()
    }
}

//! Sends the audio to Windows output devices: the main one (for example "CABLE Input" from
//! VB-CABLE, so apps see a microphone) and, if wanted, a second one to listen on the PC.
//!
//! cpal streams must stay on the thread that made them, so a small manager thread owns them
//! and the rest of the program talks to it with commands.

use crate::playback::Playback;
use anyhow::Result;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How an open output is doing: the manager looks at it to notice a device that went away or
/// stopped asking for sound, and opens it again.
#[derive(Default)]
pub struct Health {
    /// Windows reported an error on the stream (device removed, format changed, audio service restarted).
    pub broken: AtomicBool,
    /// How many times the sound card asked for sound; it keeps growing while the stream lives.
    pub ticks: AtomicU64,
}

/// Keeps the output stream alive while it is held.
pub struct Output {
    _stream: Box<dyn std::any::Any>,
    pub health: Arc<Health>,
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
    let health = Arc::new(Health::default());
    let (beat, broke) = (health.clone(), health.clone());

    let stream = device.build_output_stream(
        &config.into(),
        move |data: &mut [f32], _| {
            beat.ticks.fetch_add(1, Ordering::Relaxed);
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
        move |err| {
            eprintln!("Output error: {err}");
            broke.broken.store(true, Ordering::Relaxed);
        },
        None,
    )?;
    stream.play()?;
    Ok(Output { _stream: Box::new(stream), health, device_name: name, found })
}

#[cfg(not(windows))]
pub fn start(wanted: &str, playback: Arc<Playback>) -> Result<Output> {
    // Development builds on other systems just drain the buffer in real time.
    struct Drain(Arc<AtomicBool>);
    impl Drop for Drain {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    let flag = stop.clone();
    let health = Arc::new(Health::default());
    let beat = health.clone();
    std::thread::spawn(move || {
        let mut sink = [0f32; 1920];
        while !flag.load(Ordering::Relaxed) {
            std::thread::sleep(std::time::Duration::from_millis(20));
            beat.ticks.fetch_add(1, Ordering::Relaxed);
            playback.pull(&mut sink);
        }
    });
    let device_name = if wanted.is_empty() { "none (not Windows)".to_string() } else { wanted.to_string() };
    Ok(Output { _stream: Box::new(Drain(stop)), health, device_name, found: true })
}

/// True if an output device matching `wanted` (a part of its name; empty is the default) exists now.
#[cfg(windows)]
pub fn has_output(wanted: &str) -> bool {
    wanted.is_empty() || list_outputs().iter().any(|n| n.to_lowercase().contains(&wanted.to_lowercase()))
}

#[cfg(not(windows))]
pub fn has_output(_wanted: &str) -> bool {
    true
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

/// How long a stream may stay silent toward the sound card before it is opened again.
const STALL: Duration = Duration::from_secs(3);
/// How often the manager looks at the streams.
const WATCH: Duration = Duration::from_millis(1000);
/// How often to look for a device that was not there when it was asked for.
const LOOK_AGAIN: Duration = Duration::from_secs(3);

/// Why an output is being opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// Asked for (or changed) by the person.
    Asked,
    /// The stream is gone: Windows reported an error on it.
    Broke,
    /// The sound card stopped asking for sound.
    Stalled,
    /// The device asked for was not there and now it is.
    Appeared,
    /// Opening failed before: trying again.
    Retry,
}

/// One output (the main one or the monitor) and what the manager knows about keeping it alive.
struct Slot {
    wanted: Option<String>,
    out: Option<Output>,
    last_try: Option<Instant>,
    failures: u32,
    /// The last tick count seen and since when it has been that.
    watch: (u64, Instant),
}

impl Slot {
    fn new() -> Self {
        Self { wanted: None, out: None, last_try: None, failures: 0, watch: (0, Instant::now()) }
    }

    fn set(&mut self, wanted: Option<String>) {
        self.wanted = wanted;
        self.out = None;
        self.failures = 0;
        self.last_try = None;
    }

    /// Whether the output must be opened (again) now, and why. `exists` says if a device is there.
    fn due(&mut self, now: Instant, exists: &dyn Fn(&str) -> bool) -> Option<Why> {
        let wanted = self.wanted.as_deref()?;
        let waited = |gap: Duration| self.last_try.map_or(true, |t| now.duration_since(t) >= gap);
        match &self.out {
            None => {
                // A failed try waits a little longer each time (up to 5 s), so a device that is
                // not ready yet is not hammered.
                let gap = Duration::from_millis(match self.failures {
                    0 => 0,
                    1 => 1000,
                    2 => 2000,
                    _ => 5000,
                });
                waited(gap).then_some(Why::Retry)
            }
            Some(out) => {
                if out.health.broken.load(Ordering::Relaxed) {
                    return Some(Why::Broke);
                }
                let ticks = out.health.ticks.load(Ordering::Relaxed);
                if ticks != self.watch.0 {
                    self.watch = (ticks, now);
                } else if now.duration_since(self.watch.1) > STALL {
                    return Some(Why::Stalled);
                }
                // The Windows default is playing instead of the device that was asked for: switch
                // as soon as that device shows up (not before, or the sound would be cut for nothing).
                (!out.found && waited(LOOK_AGAIN) && exists(wanted)).then_some(Why::Appeared)
            }
        }
    }

    /// Records the result of opening.
    fn opened(&mut self, now: Instant, result: &Result<Output>) {
        self.last_try = Some(now);
        self.watch = (0, now);
        self.failures = if result.is_ok() { 0 } else { self.failures.saturating_add(1) };
    }
}

#[derive(Clone)]
pub struct AudioOut {
    tx: Sender<Command>,
    status: Arc<Mutex<OutputStatus>>,
}

fn note(what: &str) {
    crate::store::connection_log(&format!("Audio output: {what}"));
}

impl AudioOut {
    /// Starts the manager thread. Nothing plays until a command is sent.
    pub fn spawn(main: Arc<Playback>, monitor: Arc<Playback>) -> Self {
        let (tx, rx) = mpsc::channel::<Command>();
        let status = Arc::new(Mutex::new(OutputStatus::default()));
        let shared = status.clone();
        std::thread::spawn(move || {
            let (mut main_slot, mut monitor_slot) = (Slot::new(), Slot::new());
            loop {
                match rx.recv_timeout(WATCH) {
                    Ok(Command::SetOutput(name)) => {
                        main_slot.set(Some(name));
                        Self::open_main(&mut main_slot, &main, &shared, Why::Asked);
                    }
                    Ok(Command::SetMonitor(device)) => {
                        monitor_slot.set(device);
                        Self::open_monitor(&mut monitor_slot, &monitor, &shared, Why::Asked);
                    }
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => break,
                }
                let now = Instant::now();
                if let Some(why) = main_slot.due(now, &has_output) {
                    Self::open_main(&mut main_slot, &main, &shared, why);
                }
                if let Some(why) = monitor_slot.due(now, &has_output) {
                    Self::open_monitor(&mut monitor_slot, &monitor, &shared, why);
                }
            }
        });
        Self { tx, status }
    }

    fn open_main(slot: &mut Slot, playback: &Arc<Playback>, shared: &Arc<Mutex<OutputStatus>>, why: Why) {
        let name = slot.wanted.clone().unwrap_or_default();
        slot.out = None; // Release the old device first.
        let result = start(&name, playback.clone());
        slot.opened(Instant::now(), &result);
        let mut st = shared.lock().unwrap();
        match result {
            Ok(out) => {
                if why != Why::Asked {
                    note(&format!("opened again ({why:?}): {}", out.device_name));
                }
                st.current = out.device_name.clone();
                st.error = (!out.found).then(|| format!("{name}: not found"));
                slot.out = Some(out);
            }
            Err(e) => {
                if why != Why::Retry || slot.failures <= 1 {
                    note(&format!("could not open \"{name}\" ({why:?}): {e:#}"));
                }
                st.current.clear();
                st.error = Some(format!("{e:#}"));
            }
        }
    }

    fn open_monitor(slot: &mut Slot, playback: &Arc<Playback>, shared: &Arc<Mutex<OutputStatus>>, why: Why) {
        slot.out = None;
        let mut st = shared.lock().unwrap();
        st.monitor_current = None;
        st.monitor_error = None;
        let Some(name) = slot.wanted.clone() else { return };
        let result = start(&name, playback.clone());
        slot.opened(Instant::now(), &result);
        match result {
            Ok(out) => {
                if why != Why::Asked {
                    note(&format!("monitor opened again ({why:?}): {}", out.device_name));
                }
                st.monitor_current = Some(out.device_name.clone());
                st.monitor_error = (!out.found).then(|| format!("{name}: not found"));
                slot.out = Some(out);
            }
            Err(e) => {
                if why != Why::Retry || slot.failures <= 1 {
                    note(&format!("monitor could not open \"{name}\" ({why:?}): {e:#}"));
                }
                st.monitor_error = Some(format!("{e:#}"));
            }
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn output(found: bool) -> Output {
        Output { _stream: Box::new(()), health: Arc::new(Health::default()), device_name: "CABLE Input".into(), found }
    }

    fn slot_with(out: Output) -> Slot {
        let mut slot = Slot::new();
        slot.wanted = Some("CABLE Input".into());
        slot.out = Some(out);
        slot
    }

    const THERE: &dyn Fn(&str) -> bool = &|_| true;
    const GONE: &dyn Fn(&str) -> bool = &|_| false;

    #[test]
    fn an_output_that_is_fine_is_left_alone() {
        let t0 = Instant::now();
        let out = output(true);
        let health = out.health.clone();
        let mut slot = slot_with(out);
        for s in 0..20 {
            health.ticks.fetch_add(100, Ordering::Relaxed);
            assert_eq!(slot.due(t0 + Duration::from_secs(s), THERE), None);
        }
        // Nothing asked for: nothing to open.
        slot.wanted = None;
        assert_eq!(slot.due(t0 + Duration::from_secs(99), THERE), None);
    }

    #[test]
    fn a_stream_that_broke_is_opened_again() {
        let t0 = Instant::now();
        let out = output(true);
        out.health.broken.store(true, Ordering::Relaxed);
        let mut slot = slot_with(out);
        assert_eq!(slot.due(t0, THERE), Some(Why::Broke));
    }

    #[test]
    fn a_stream_the_sound_card_stopped_calling_is_opened_again_after_a_few_seconds() {
        let t0 = Instant::now();
        let out = output(true);
        let health = out.health.clone();
        let mut slot = slot_with(out);
        health.ticks.fetch_add(5, Ordering::Relaxed);
        assert_eq!(slot.due(t0, THERE), None, "it just called");
        assert_eq!(slot.due(t0 + Duration::from_secs(2), THERE), None, "a short silence is fine");
        assert_eq!(slot.due(t0 + Duration::from_secs(4), THERE), Some(Why::Stalled));
        // Opened again: the count starts over and it gets its time before being judged again.
        slot.out = Some(output(true));
        slot.opened(t0 + Duration::from_secs(4), &Ok(output(true)));
        assert_eq!(slot.due(t0 + Duration::from_secs(5), THERE), None);
    }

    #[test]
    fn the_device_asked_for_is_taken_as_soon_as_it_shows_up_and_not_before() {
        let t0 = Instant::now();
        let out = output(false); // The Windows default is playing instead.
        let health = out.health.clone();
        let mut slot = slot_with(out);
        slot.last_try = Some(t0);
        for s in 1..10 {
            health.ticks.fetch_add(10, Ordering::Relaxed);
            assert_eq!(slot.due(t0 + Duration::from_secs(s), GONE), None, "not there yet: the sound is not cut");
        }
        health.ticks.fetch_add(10, Ordering::Relaxed);
        assert_eq!(slot.due(t0 + Duration::from_secs(10), THERE), Some(Why::Appeared));
    }

    #[test]
    fn a_failed_opening_is_tried_again_with_growing_pauses() {
        let t0 = Instant::now();
        let mut slot = Slot::new();
        slot.wanted = Some("CABLE Input".into());
        assert_eq!(slot.due(t0, THERE), Some(Why::Retry), "first time: at once");
        let fail: Result<Output> = Err(anyhow::anyhow!("busy"));
        slot.opened(t0, &fail);
        assert_eq!(slot.due(t0 + Duration::from_millis(500), THERE), None);
        assert_eq!(slot.due(t0 + Duration::from_millis(1100), THERE), Some(Why::Retry));
        slot.opened(t0 + Duration::from_millis(1100), &fail);
        assert_eq!(slot.due(t0 + Duration::from_millis(2500), THERE), None);
        assert_eq!(slot.due(t0 + Duration::from_millis(3200), THERE), Some(Why::Retry));
        slot.opened(t0 + Duration::from_millis(3200), &fail);
        slot.opened(t0 + Duration::from_millis(3300), &fail);
        assert_eq!(slot.due(t0 + Duration::from_millis(7000), THERE), None, "five seconds at most");
        assert_eq!(slot.due(t0 + Duration::from_millis(8400), THERE), Some(Why::Retry));
        // It opened: back to normal.
        slot.opened(t0 + Duration::from_secs(9), &Ok(output(true)));
        assert_eq!(slot.failures, 0);
    }
}

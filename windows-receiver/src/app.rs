//! What the window shows and what its buttons do. Nothing here draws, so it can be tested directly.

use crate::output::{list_outputs, AudioOut};
use crate::server::{Server, Ui};
use crate::store::Shortcut;
use crate::wake::{InviteState, Wake, WakeState};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A pairing waiting for the person to compare the 6-digit codes.
struct Pending {
    phone_name: String,
    code: String,
    answer: Sender<bool>,
}

/// Connects the pairing in the server to the window (and to the console, for debugging).
pub struct PairingUi {
    pending: Mutex<Option<Pending>>,
    console: bool,
    /// Called when a phone asks to pair, so the window can come to the front.
    ask_hook: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

impl PairingUi {
    pub fn new(console: bool) -> Arc<Self> {
        Arc::new(Self { pending: Mutex::new(None), console, ask_hook: Mutex::new(None) })
    }

    /// Calls `hook` whenever a phone asks to pair (the person has to answer, so the window is brought forward).
    pub fn on_ask(&self, hook: impl Fn() + Send + Sync + 'static) {
        *self.ask_hook.lock().unwrap() = Some(Box::new(hook));
    }

    /// The pairing the window should ask about, if any: (phone name, code).
    pub fn current(&self) -> Option<(String, String)> {
        self.pending.lock().unwrap().as_ref().map(|p| (p.phone_name.clone(), p.code.clone()))
    }

    /// Answers the pending pairing. False if there was none.
    pub fn answer(&self, same: bool) -> bool {
        match self.pending.lock().unwrap().take() {
            Some(p) => p.answer.send(same).is_ok(),
            None => false,
        }
    }

    /// Shows a pairing that nobody will answer (screenshots and tests).
    pub fn show_fake(&self, phone_name: &str, code: &str) {
        let (tx, rx) = mpsc::channel();
        std::mem::forget(rx);
        *self.pending.lock().unwrap() =
            Some(Pending { phone_name: phone_name.into(), code: code.into(), answer: tx });
    }
}

impl Ui for PairingUi {
    fn confirm_pairing(&self, phone_name: &str, code: &str) -> bool {
        let (tx, rx) = mpsc::channel();
        *self.pending.lock().unwrap() =
            Some(Pending { phone_name: phone_name.into(), code: code.into(), answer: tx });
        if let Some(hook) = &*self.ask_hook.lock().unwrap() {
            hook();
        }
        if self.console {
            if code.is_empty() {
                println!("\nPairing with \"{phone_name}\" (it read the code on screen). Type y and press Enter to accept (n to refuse).");
            } else {
                println!("\nPairing with \"{phone_name}\". Code: {code}");
                println!("If the phone shows the same code, type y and press Enter (n to refuse).");
            }
        }
        let answer = rx.recv_timeout(Duration::from_secs(60)).unwrap_or(false);
        self.pending.lock().unwrap().take();
        answer
    }

    fn log(&self, message: &str) {
        if self.console {
            println!("{message}");
        }
    }
}

/// Made-up phone for `--demo`, so the window can be tried (and photographed) without one.
pub struct Demo {
    pub connected: AtomicBool,
    pub phone: Mutex<Value>,
    started: Instant,
}

impl Demo {
    pub fn new(connected: bool) -> Self {
        Self {
            connected: AtomicBool::new(connected),
            phone: Mutex::new(json!({
                "t": "state", "muted": false, "volume": 1.0,
                "echo": true, "noise": true, "gain": false, "stereo": false, "low_latency": false, "bitrate": 0,
                "can": {"echo": true, "gain": true, "stereo": true},
                "mic": null,
                "mics": [
                    {"id": 1, "label": "Microfone embutido (base)"},
                    {"id": 2, "label": "Microfone embutido (topo)"},
                    {"id": 3, "label": "Fone USB"}
                ]
            })),
            started: Instant::now(),
        }
    }

    fn levels(&self) -> [f64; 2] {
        let t = self.started.elapsed().as_secs_f64();
        let muted = self.phone.lock().unwrap()["muted"].as_bool().unwrap_or(false);
        if muted {
            return [0.0, 0.0];
        }
        [0.45 + 0.35 * (t * 3.1).sin().abs(), 0.35 + 0.3 * (t * 2.3 + 1.0).sin().abs()]
    }
}

/// The QR code for pairing, as the window draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QrView {
    pub width: usize,
    pub modules: Arc<Vec<bool>>,
}

/// Everything the window shows, copied out of the receiver in one go.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    /// The code for pairing a phone, while the person has asked for it.
    pub qr: Option<QrView>,
    /// Phones on their "add a PC" screen that the person can pick: (id, name).
    pub pairable: Vec<(String, String)>,
    /// The phone that was invited and has not answered yet, and one that said no or did not
    /// answer: (id, said no).
    pub inviting: Option<String>,
    pub invite_result: Option<(String, bool)>,
    pub pc_name: String,
    pub phone_name: String,
    /// The id of the connected phone (empty when none, or in the demo).
    pub phone_id: String,
    /// Set while a phone is connected.
    pub phone: Option<PhoneState>,
    /// Levels, 0 to 64: left and right as they are played, and the sound just before the audio
    /// treatment (for the gate's marker).
    pub levels: [u8; 3],
    /// The spectrum bars (empty unless the window is showing it) and where the gate closes now (dB).
    pub spectrum: Vec<u8>,
    pub gate_db: f32,
    /// The loudest sample just before the treatment (0 to 1), more finely than `levels`.
    pub input_peak: f32,
    /// A pairing waiting for an answer: (phone name, 6-digit code).
    pub pairing: Option<(String, String)>,
    pub output: Output,
    pub monitor: Monitor,
    /// Paired phones: (id, name), the most used first.
    pub phones: Vec<(String, String)>,
    /// For each paired phone: its id, how many times it connected and when last (seconds since 1970, 0 if never).
    pub phone_stats: Vec<(String, u32, u64)>,
    /// Ids of the paired phones that are ready to be called from the PC.
    pub nearby: Vec<String>,
    /// The phone being asked to connect, and one that did not answer.
    pub trying: Option<String>,
    pub failed: Option<String>,
    pub stats: StatsView,
    pub prefs: Prefs,
    pub version: &'static str,
    /// Where the looking for a newer version is.
    pub update: crate::update::Status,
    pub strong: crate::update::StrongState,
}

/// Settings of the program itself (not of the phone or the sound).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Prefs {
    pub shortcuts: Vec<Shortcut>,
    pub close_to_tray: bool,
    /// What the person typed (empty: the computer's own name is used).
    pub pc_name: String,
    pub theme: u8,
    pub animations: bool,
    pub classic_window: bool,
    /// The accent color chosen in the preferences (None: Windows').
    pub accent: Option<[u8; 3]>,
    /// Only the buttons have the accent color; the rest is gray.
    /// The phone's sound settings as last known, with changes waiting for a phone on top.
    pub send: std::collections::BTreeMap<String, bool>,
    pub plain_surfaces: bool,
    /// The style of color (see `theme::palette_styled`).
    pub scheme: u8,
    /// Automatic gain done on the PC.
    pub pc_gain: bool,
    /// The audio treatment.
    pub fx: crate::fx::Fx,
    /// The tray and taskbar icon turns red when muted.
    pub tray_red: bool,
    pub mute_sound: bool,
    pub mute_vary: bool,
    pub classic_sounds: bool,
    pub link_sound: bool,
    pub autostart: bool,
    /// What to do about a newer version.
    pub update_mode: crate::update::Mode,
    pub update_channel: crate::update::Channel,
}

impl Prefs {
    /// The keys of the first shortcut that toggles mute, to show next to Mute in the tray menu.
    pub fn mute_keys(&self) -> (u32, u32) {
        self.shortcuts
            .iter()
            .find(|s| s.action == "toggle_mute" && s.enabled && s.key != 0)
            .map(|s| (s.mods, s.key))
            .unwrap_or((0, 0))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhoneState {
    pub muted: bool,
    pub volume: f32,
    pub echo: bool,
    pub noise: bool,
    pub gain: bool,
    pub stereo: bool,
    pub low_latency: bool,
    /// Opus bitrate in kbps for the whole stream; 0 = automatic.
    pub bitrate: u32,
    pub can_echo: bool,
    pub can_gain: bool,
    pub can_stereo: bool,
    pub mic: Option<i64>,
    pub mics: Vec<(i64, String)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub devices: Vec<String>,
    /// What the person picked (may be part of a name).
    pub wanted: String,
    /// What is really playing.
    pub current: String,
    pub error: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    pub enabled: bool,
    pub device: String,
    pub volume: f32,
    pub error: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatsView {
    /// What is really being received: 1 Opus, 2 PCM, 0 nothing yet.
    pub codec: u8,
    pub channels: u8,
    pub delay_ms: usize,
    pub lost: u64,
    pub jitter_ms: f32,
    /// Milliseconds left of measuring the voice for the equalizer.
    pub calib_left_ms: u32,
    /// How the last measuring ended: 0 none, 1 the equalizer was set, 2 no voice was heard.
    pub calib_result: u8,
}

/// What a button in the window asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Invite this phone (id), found on the network, to pair.
    Invite(String),
    Mute(bool),
    Disconnect,
    ShortcutAdd,
    ShortcutKeys(usize, u32, u32),
    ShortcutAction(usize, String),
    ShortcutEnabled(usize, bool),
    ShortcutRemove(usize),
    CloseToTray(bool),
    Theme(u8),
    Animations(bool),
    Accent(Option<[u8; 3]>),
    /// The accent while it is being dragged: shown at once, saved when the drag ends.
    AccentLive([u8; 3]),
    PlainSurfaces(bool),
    Scheme(u8),
    PcGain(bool),
    /// A change to the audio treatment (applied to what is there now).
    Fx(crate::fx::FxSet),
    /// A saved setting gets another name.
    FxRename(crate::fx::Part, usize, String),
    /// Ctrl+Z and Ctrl+Shift+Z on the audio page.
    FxUndo,
    FxRedo,
    /// Measure the person's voice for a few seconds and set the equalizer to suit it.
    VoiceCalibrate,
    TrayRed(bool),
    PcName(String),
    OpenUrl(String),
    Volume(f32),
    Echo(bool),
    Noise(bool),
    Gain(bool),
    Stereo(bool),
    LowLatency(bool),
    /// Opus bitrate in kbps (0 = automatic); only for a connected phone.
    Bitrate(u32),
    Mic(Option<i64>),
    Output(String),
    Monitor(bool),
    MonitorDevice(String),
    MonitorVolume(f32),
    Forget(String),
    Pair(bool),
    /// The person opened "add device": a code for pairing a phone.
    QrOpen,
    QrClose,
    GetVbCable,
    /// Ask this paired phone (id) to connect, without touching it.
    Connect(String),
    MuteSound(bool),
    MuteVary(bool),
    ClassicSounds(bool),
    LinkSound(bool),
    Autostart(bool),
    /// What to do about a newer version.
    UpdateMode(crate::update::Mode),
    UpdateChannel(crate::update::Channel),
    /// Look for a newer version now.
    UpdateCheck,
    /// Install the newer version that was found.
    UpdateInstall,
    /// Get the receiver with the stronger noise removal and swap to it.
    InstallStrong,
}

pub struct App {
    pub server: Arc<Server>,
    pub audio: AudioOut,
    pub ui: Arc<PairingUi>,
    pub demo: Option<Demo>,
    pub wake: Arc<Wake>,
    devices: Arc<Mutex<Option<(Instant, Vec<String>)>>>,
    devices_busy: Arc<AtomicBool>,
    advertiser: Mutex<Option<Advertiser>>,
    /// The code on screen, if any (the key and secret behind it are in the store).
    qr: Mutex<Option<QrView>>,
    pub updater: Arc<crate::update::Updater>,
}

/// The announcement on the network that lets phones find this computer.
pub struct Advertiser {
    pub daemon: mdns_sd::ServiceDaemon,
    pub id: String,
    pub port: u16,
}

impl Advertiser {
    /// Takes the announcement off the network when the program ends, so phones stop seeing a
    /// computer that is gone (and do not try an old address first).
    pub fn goodbye(&self) {
        let fullname = format!("{}._materialmic._tcp.local.", self.id);
        if let Ok(done) = self.daemon.unregister(&fullname) {
            // The goodbye packets go out before this returns, or after a short wait.
            let _ = done.recv_timeout(Duration::from_millis(400));
        }
        if let Ok(done) = self.daemon.shutdown() {
            let _ = done.recv_timeout(Duration::from_millis(200));
        }
    }

    /// Announces the computer again under a new name.
    pub fn rename(&self, name: &str) {
        use mdns_sd::ServiceInfo;
        let host = format!("{}.local.", name.to_lowercase().replace(' ', "-"));
        let props = [("v", "1"), ("id", self.id.as_str()), ("name", name)];
        if let Ok(info) = ServiceInfo::new("_materialmic._tcp.local.", &self.id, &host, "", self.port, &props[..]) {
            let info = info.enable_addr_auto();
            let _ = self.daemon.unregister(info.get_fullname());
            let _ = self.daemon.register(info);
        }
    }
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const DEVICES_REFRESH: Duration = Duration::from_secs(20);

impl App {
    pub fn new(server: Arc<Server>, audio: AudioOut, ui: Arc<PairingUi>, demo: Option<Demo>) -> Self {
        Self { server, audio, ui, demo, wake: Arc::new(Wake::default()), devices: Arc::new(Mutex::new(None)), devices_busy: Arc::new(AtomicBool::new(false)), advertiser: Mutex::new(None), qr: Mutex::new(None), updater: crate::update::Updater::new() }
    }

    /// Starts looking for newer versions in the background (not for the demo or the tests). Takes the
    /// choice the installer left ("keep it up to date") first.
    pub fn start_updates(&self) {
        if let Some(dir) = crate::store::default_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
            if let Some(mode) = crate::update::take_installer_choice(&dir) {
                let _ = self.server.store.update_settings(|s| s.update_mode = mode);
            }
        }
        let (a, b, c) = (self.server.clone(), self.server.clone(), self.server.clone());
        self.updater.start(VERSION, crate::denoise::STRONG, move || a.store.settings().update_mode, move || c.store.settings().update_channel, move || b.controller.shown().is_some());
    }

    /// Applies the saved output settings (at start).
    pub fn apply_saved_settings(&self) {
        let s = self.server.store.settings();
        self.audio.set_output(&s.output);
        self.server.monitor.set_gain(s.monitor_volume);
        if s.monitor_enabled {
            self.audio.set_monitor(Some(&s.monitor_device));
        }
    }

    fn devices(&self) -> Vec<String> {
        if self.demo.is_some() {
            return vec![
                "CABLE Input (VB-Audio Virtual Cable)".into(),
                "Alto-falantes (Realtek Audio)".into(),
                "Fones de ouvido (USB Audio)".into(),
            ];
        }
        // Listing the Windows audio devices can take a while (and stall the system a little when a
        // virtual driver is slow), so it is never done on the window's thread: the window gets the
        // last list, and a helper thread refreshes it now and then.
        let mut cache = self.devices.lock().unwrap();
        let stale = cache.as_ref().map(|(at, _)| at.elapsed() > DEVICES_REFRESH).unwrap_or(true);
        if stale && !self.devices_busy.swap(true, Ordering::AcqRel) {
            let (slot, busy) = (self.devices.clone(), self.devices_busy.clone());
            std::thread::spawn(move || {
                let list = list_outputs();
                *slot.lock().unwrap() = Some((Instant::now(), list));
                busy.store(false, Ordering::Release);
            });
        }
        cache.as_ref().map(|(_, list)| list.clone()).unwrap_or_default()
    }

    /// The raw phone state: the demo's, or what the phone last reported.
    fn phone_json(&self) -> (bool, String, Value) {
        match &self.demo {
            Some(d) => {
                let connected = d.connected.load(Ordering::Relaxed);
                let mut p = if connected { d.phone.lock().unwrap().clone() } else { Value::Null };
                if connected {
                    p["level"] = json!(d.levels());
                }
                (connected, "Phone".to_string(), p)
            }
            None => {
                let c = &self.server.controller;
                match c.shown() {
                    Some(state) => (true, c.phone_name(), state),
                    None => (false, c.phone_name(), Value::Null),
                }
            }
        }
    }

    /// Just the input levels (0 to 64), cheap enough to ask many times a second.
    /// The spectrum bars; asking for them is what turns the analysis on.
    pub fn spectrum(&self) -> Vec<u8> {
        self.server.stats.analyzer_seen_ms.store(crate::server::clock_ms(), Ordering::Relaxed);
        self.server.stats.spectrum.lock().unwrap().clone()
    }

    /// Where the gate closes now, in dB.
    pub fn gate_db(&self) -> f32 {
        f32::from_bits(self.server.stats.gate_db.load(Ordering::Relaxed))
    }

    /// The peak of the sound as it goes into the treatment (0 to 1), not rounded to 64 steps.
    pub fn input_peak(&self) -> f32 {
        match &self.demo {
            Some(d) if d.connected.load(Ordering::Relaxed) => (d.levels()[0] as f32 * 0.6).powi(2),
            Some(_) => 0.0,
            None => f32::from_bits(self.server.stats.fx_in_peak.load(Ordering::Relaxed)),
        }
    }

    pub fn levels(&self) -> [u8; 3] {
        let (level, before) = match &self.demo {
            Some(d) if d.connected.load(Ordering::Relaxed) => {
                let l = d.levels();
                ((l[0] as f32, l[1] as f32), (l[0] * 0.6) as f32)
            }
            Some(_) => ((0.0, 0.0), 0.0),
            None => {
                let raw = f32::from_bits(self.server.stats.fx_in_peak.load(Ordering::Relaxed));
                (self.server.playback.levels(), raw.sqrt())
            }
        };
        let q = |v: f32| (v.clamp(0.0, 1.0) * 64.0).round() as u8;
        [q(level.0), q(level.1), q(before)]
    }

    pub fn snapshot(&self) -> Snapshot {
        let (connected, phone_name, phone) = self.phone_json();
        let settings = self.server.store.settings();
        let status = self.audio.status();
        let stats = &self.server.stats;
        let flag = |key: &str| phone[key].as_bool().unwrap_or(false);
        let can = |key: &str| phone["can"][key].as_bool().unwrap_or(true);
        let phone_state = (connected && phone.is_object()).then(|| PhoneState {
            muted: flag("muted"),
            volume: phone["volume"].as_f64().unwrap_or(1.0) as f32,
            echo: flag("echo"),
            noise: flag("noise"),
            gain: flag("gain"),
            stereo: flag("stereo"),
            low_latency: flag("low_latency"),
            bitrate: phone["bitrate"].as_u64().unwrap_or(0) as u32,
            can_echo: can("echo"),
            can_gain: can("gain"),
            can_stereo: phone["can"]["stereo"].as_bool().unwrap_or(false),
            mic: phone["mic"].as_i64(),
            mics: phone["mics"]
                .as_array()
                .map(|list| {
                    list.iter()
                        .filter_map(|m| Some((m["id"].as_i64()?, m["label"].as_str()?.to_string())))
                        .collect()
                })
                .unwrap_or_default(),
        });
        self.qr_keep_fresh();
        Snapshot {
            qr: self.qr.lock().unwrap().clone(),
            pairable: if self.demo.is_some() { Vec::new() } else { self.wake.pairable().into_iter().filter(|(id, _)| !self.server.store.phones().iter().any(|p| &p.id == id)).collect() },
            inviting: match self.wake.invite_state() {
                InviteState::Asking(id) => Some(id),
                _ => None,
            },
            invite_result: match self.wake.invite_state() {
                InviteState::Declined(id) => Some((id, true)),
                InviteState::Failed(id) => Some((id, false)),
                _ => None,
            },
            pc_name: self.server.display_name(),
            phone_name,
            phone_id: if self.demo.is_none() { self.server.controller.phone_id() } else { String::new() },
            phone: phone_state,
            levels: self.levels(),
            spectrum: Vec::new(),
            gate_db: self.gate_db(),
            input_peak: self.input_peak(),
            pairing: self.ui.current(),
            output: Output {
                devices: self.devices(),
                wanted: settings.output,
                current: status.current,
                error: status.error.is_some(),
            },
            monitor: Monitor {
                enabled: settings.monitor_enabled,
                device: settings.monitor_device,
                volume: settings.monitor_volume,
                error: status.monitor_error.is_some(),
            },
            phones: self.server.store.phones().iter().map(|p| (p.id.clone(), p.name.clone())).collect(),
            phone_stats: self.server.store.phones().iter().map(|p| (p.id.clone(), p.uses, p.last_used)).collect(),
            nearby: if self.demo.is_some() { self.server.store.phones().iter().map(|p| p.id.clone()).collect() } else { self.wake.nearby() },
            trying: match self.wake.state() {
                WakeState::Trying(id) => Some(id),
                _ => None,
            },
            failed: match self.wake.state() {
                WakeState::Failed(id) => Some(id),
                _ => None,
            },
            stats: StatsView {
                codec: stats.codec.load(Ordering::Relaxed),
                channels: stats.channels.load(Ordering::Relaxed),
                // Nothing is being sent without a phone, so there is no delay, loss or jitter to show.
                delay_ms: if connected { self.server.playback.target_ms() } else { 0 },
                lost: if connected { stats.lost.load(Ordering::Relaxed) } else { 0 },
                jitter_ms: if connected { stats.jitter_ms10.load(Ordering::Relaxed) as f32 / 10.0 } else { 0.0 },
                calib_left_ms: stats.calib_ms.load(Ordering::Relaxed),
                calib_result: stats.calib_result.load(Ordering::Relaxed),
            },
            prefs: Prefs { shortcuts: settings.shortcuts.clone(), close_to_tray: settings.close_to_tray, pc_name: settings.pc_name.clone(), theme: settings.theme, animations: settings.animations, classic_window: settings.classic_window, accent: settings.accent, send: settings.send.shown(), plain_surfaces: settings.plain_surfaces, scheme: settings.scheme, pc_gain: settings.pc_gain, fx: settings.fx.clone(), tray_red: settings.tray_red, mute_sound: settings.mute_sound, mute_vary: settings.mute_vary, classic_sounds: settings.classic_sounds, link_sound: settings.link_sound, autostart: settings.autostart, update_mode: settings.update_mode, update_channel: settings.update_channel },
            version: VERSION,
            update: self.updater.status(),
            strong: self.updater.strong_state(),
        }
    }

    /// Does what a button asked for.
    pub fn act(&self, action: Action) {
        match action {
            Action::Mute(v) => self.set_phone(json!({"muted": v})),
            Action::Volume(v) => self.set_phone(json!({"volume": v.clamp(0.0, 3.0)})),
            Action::Echo(v) => self.send_setting("echo", v),
            Action::Noise(v) => self.send_setting("noise", v),
            Action::Gain(v) => self.send_setting("gain", v),
            Action::Stereo(v) => self.send_setting("stereo", v),
            Action::LowLatency(v) => self.send_setting("low_latency", v),
            Action::Bitrate(v) => self.set_phone(json!({"bitrate": v})),
            Action::Mic(id) => self.set_phone(json!({"mic": id})),
            Action::Output(name) => {
                let _ = self.server.store.update_settings(|s| s.output = name.clone());
                self.audio.set_output(&name);
            }
            Action::Monitor(v) => self.monitor(Some(v), None, None),
            Action::MonitorDevice(d) => self.monitor(None, Some(d), None),
            Action::MonitorVolume(v) => self.monitor(None, None, Some(v)),
            Action::Forget(id) => {
                let _ = self.server.store.remove_phone(&id);
            }
            Action::Pair(same) => {
                self.ui.answer(same);
            }
            Action::Invite(id) => {
                self.wake.invite(id, self.server.store.pc_id(), self.server.display_name(), self.server.store.clone());
            }
            Action::QrOpen => self.qr_open(),
            Action::QrClose => self.qr_close(),
            Action::GetVbCable => crate::cable::start(),
            Action::Connect(id) => {
                if let Some(key) = self.server.store.key_for(&id) {
                    let known = self.server.store.phone_wake(&id);
                    self.wake.connect(id, key, self.server.store.pc_id(), known);
                }
            }
            Action::Disconnect => {
                if self.demo.is_none() {
                    self.server.controller.disconnect();
                }
            }
            Action::ShortcutAdd => {
                let _ = self.server.store.update_settings(|s| {
                    s.shortcuts.push(Shortcut { action: "toggle_mute".into(), mods: 0, key: 0, enabled: true });
                });
            }
            Action::ShortcutKeys(i, mods, key) => {
                let _ = self.server.store.update_settings(|s| {
                    if let Some(item) = s.shortcuts.get_mut(i) {
                        item.mods = mods;
                        item.key = key;
                    }
                });
            }
            Action::ShortcutAction(i, name) => {
                let _ = self.server.store.update_settings(|s| {
                    if let Some(item) = s.shortcuts.get_mut(i) {
                        item.action = name;
                    }
                });
            }
            Action::ShortcutEnabled(i, on) => {
                let _ = self.server.store.update_settings(|s| {
                    if let Some(item) = s.shortcuts.get_mut(i) {
                        item.enabled = on;
                    }
                });
            }
            Action::ShortcutRemove(i) => {
                let _ = self.server.store.update_settings(|s| {
                    if i < s.shortcuts.len() {
                        s.shortcuts.remove(i);
                    }
                });
            }
            Action::CloseToTray(v) => {
                let _ = self.server.store.update_settings(|s| s.close_to_tray = v);
            }
            Action::Theme(v) => {
                let _ = self.server.store.update_settings(|s| s.theme = v.min(2));
            }
            Action::Accent(color) => {
                let _ = self.server.store.update_settings(|s| s.accent = color);
            }
            Action::AccentLive(color) => {
                self.server.store.change_settings_unsaved(|s| s.accent = Some(color));
            }
            Action::PcGain(v) => {
                let _ = self.server.store.update_settings(|s| s.pc_gain = v);
            }
            Action::VoiceCalibrate => {
                self.server.stats.calib_result.store(0, Ordering::Relaxed);
                self.server.stats.calib_ms.store(6000, Ordering::Relaxed);
            }
            Action::Fx(change) => {
                let _ = self.server.store.change_fx(change);
            }
            Action::FxRename(part, i, name) => {
                let _ = self.server.store.edit_fx(|fx| fx.saved.rename(part, i, &name));
            }
            Action::FxUndo => {
                self.server.store.undo_fx();
            }
            Action::FxRedo => {
                self.server.store.redo_fx();
            }
            Action::PlainSurfaces(v) => {
                let _ = self.server.store.update_settings(|s| s.plain_surfaces = v);
            }
            Action::Scheme(v) => {
                let _ = self.server.store.update_settings(|s| s.scheme = v.min(crate::theme::SCHEMES as u8 - 1));
            }
            Action::TrayRed(v) => {
                let _ = self.server.store.update_settings(|s| s.tray_red = v);
            }
            Action::Animations(v) => {
                let _ = self.server.store.update_settings(|s| s.animations = v);
            }
            Action::PcName(name) => {
                let _ = self.server.store.update_settings(|s| s.pc_name = name.trim().chars().take(40).collect());
                if let Some(ad) = self.advertiser.lock().unwrap().as_ref() {
                    ad.rename(&self.server.display_name());
                }
            }
            Action::OpenUrl(url) => crate::util::open_url(&url),
            Action::MuteSound(v) => {
                let _ = self.server.store.update_settings(|s| s.mute_sound = v);
            }
            Action::LinkSound(v) => {
                let _ = self.server.store.update_settings(|s| s.link_sound = v);
            }
            Action::MuteVary(v) => {
                let _ = self.server.store.update_settings(|s| s.mute_vary = v);
            }
            Action::ClassicSounds(v) => {
                let _ = self.server.store.update_settings(|s| s.classic_sounds = v);
            }
            Action::UpdateMode(m) => {
                let _ = self.server.store.update_settings(|s| s.update_mode = m);
            }
            Action::UpdateChannel(ch) => {
                let _ = self.server.store.update_settings(|s| s.update_channel = ch);
                self.updater.channel_changed();
            }
            Action::UpdateCheck => self.updater.check_now(),
            Action::UpdateInstall => self.updater.install_now(),
            Action::InstallStrong => self.updater.install_strong(),
            Action::Autostart(v) => {
                let _ = self.server.store.update_settings(|s| s.autostart = v);
                crate::autostart::set(v);
            }
        }
    }

    /// Keeps the network announcement, so a new computer name can be announced.
    /// Makes a new code for pairing a phone (the old one stops working).
    pub fn qr_open(&self) {
        let port = self.advertiser.lock().unwrap().as_ref().map(|a| a.port).unwrap_or(0);
        let session = crate::qrpair::QrSession::new();
        let offer = crate::qrpair::Offer::new(&session, &self.server.store.pc_id(), &self.server.display_name(), port, crate::qrpair::local_ipv4s());
        let Some((width, modules)) = crate::qrpair::modules(&offer.to_link()) else { return };
        *self.server.store.qr.lock().unwrap() = Some(session);
        *self.qr.lock().unwrap() = Some(QrView { width, modules: Arc::new(modules) });
    }

    /// Takes the code away: it no longer works.
    pub fn qr_close(&self) {
        *self.server.store.qr.lock().unwrap() = None;
        *self.qr.lock().unwrap() = None;
    }

    /// A code that was shown for too long (or used) is replaced while the window still asks for one.
    fn qr_keep_fresh(&self) {
        let shown = self.qr.lock().unwrap().is_some();
        let alive = self.server.store.qr.lock().unwrap().as_ref().map(|s| !s.expired()).unwrap_or(false);
        if shown && !alive {
            self.qr_open();
        }
    }

    /// The program is ending: say goodbye on the network.
    pub fn say_goodbye(&self) {
        if let Some(ad) = self.advertiser.lock().unwrap().as_ref() {
            ad.goodbye();
        }
    }

    pub fn set_advertiser(&self, advertiser: Advertiser) {
        *self.advertiser.lock().unwrap() = Some(advertiser);
    }

    /// Does what a shortcut says. `Open` is for the window code to handle.
    pub fn run_shortcut(&self, action: &str) {
        let (connected, _, phone) = self.phone_json();
        let phone_on = connected && phone.is_object();
        let flag = |k: &str| phone[k].as_bool().unwrap_or(false);
        match action {
            "toggle_mute" => {
                self.toggle_mute();
            }
            "mute" if phone_on => self.set_phone(json!({"muted": true})),
            "unmute" if phone_on => self.set_phone(json!({"muted": false})),
            "mute" => self.server.store.queue_mute(true),
            "unmute" => self.server.store.queue_mute(false),
            "volume_up" | "volume_down" if phone_on => {
                let now = phone["volume"].as_f64().unwrap_or(1.0) as f32;
                let step = if action == "volume_up" { 0.1 } else { -0.1 };
                let next = ((now + step) * 10.0).round() / 10.0;
                self.set_phone(json!({"volume": next.clamp(0.0, 3.0)}));
            }
            "toggle_listen" => {
                let on = self.server.store.settings().monitor_enabled;
                self.act(Action::Monitor(!on));
            }
            "toggle_noise" if phone_on => self.act(Action::Noise(!flag("noise"))),
            "toggle_echo" if phone_on => self.act(Action::Echo(!flag("echo"))),
            "disconnect" => self.act(Action::Disconnect),
            _ => {}
        }
    }

    /// Mutes or unmutes the phone (for the shortcut). With no phone connected the change waits for
    /// the next one (the last change, made here or on the phone, is the one that counts). False
    /// when it only waited.
    pub fn toggle_mute(&self) -> bool {
        let (connected, _, phone) = self.phone_json();
        if !connected || !phone.is_object() {
            let waiting = self.server.store.settings().send.queued.get("muted").copied().unwrap_or(false);
            self.server.store.queue_mute(!waiting);
            return false;
        }
        let muted = phone["muted"].as_bool().unwrap_or(false);
        self.set_phone(json!({"muted": !muted}));
        true
    }

    /// A sound setting of the phone: sent now, or kept for the next phone if none is connected.
    fn send_setting(&self, key: &str, value: bool) {
        if self.phone_json().0 {
            self.set_phone(json!({ key: value }));
        } else {
            self.server.store.queue_send(key, value);
        }
    }

    fn set_phone(&self, fields: Value) {
        if let Some(demo) = &self.demo {
            let mut phone = demo.phone.lock().unwrap();
            if let Some(map) = fields.as_object() {
                for (k, v) in map {
                    phone[k.as_str()] = v.clone();
                }
            }
            return;
        }
        self.server.controller.set(fields);
    }

    fn monitor(&self, enabled: Option<bool>, device: Option<String>, volume: Option<f32>) {
        let before = self.server.store.settings();
        let after = self
            .server
            .store
            .update_settings(|s| {
                if let Some(v) = enabled {
                    s.monitor_enabled = v;
                }
                if let Some(v) = &device {
                    s.monitor_device = v.clone();
                }
                if let Some(v) = volume {
                    s.monitor_volume = v.clamp(0.0, 2.0);
                }
            })
            .unwrap_or(before.clone());
        self.server.monitor.set_gain(after.monitor_volume);
        if after.monitor_enabled != before.monitor_enabled || after.monitor_device != before.monitor_device {
            self.audio.set_monitor(after.monitor_enabled.then_some(after.monitor_device.as_str()));
        }
    }
}

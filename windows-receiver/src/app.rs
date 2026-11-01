//! What the window shows and what its buttons do. No HTTP in here, so it can be tested directly.

use crate::output::{list_outputs, AudioOut};
use crate::server::{Server, Ui};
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
pub struct WebUi {
    pending: Mutex<Option<Pending>>,
    console: bool,
}

impl WebUi {
    pub fn new(console: bool) -> Arc<Self> {
        Arc::new(Self { pending: Mutex::new(None), console })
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

impl Ui for WebUi {
    fn confirm_pairing(&self, phone_name: &str, code: &str) -> bool {
        let (tx, rx) = mpsc::channel();
        *self.pending.lock().unwrap() =
            Some(Pending { phone_name: phone_name.into(), code: code.into(), answer: tx });
        if self.console {
            println!("\nPairing with \"{phone_name}\". Code: {code}");
            println!("If the phone shows the same code, type y and press Enter (n to refuse).");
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
                "echo": true, "noise": true, "gain": false, "stereo": false, "low_latency": false,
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

pub struct App {
    pub server: Arc<Server>,
    pub audio: AudioOut,
    pub ui: Arc<WebUi>,
    pub token: String,
    pub demo: Option<Demo>,
    devices: Mutex<Option<(Instant, Vec<String>)>>,
    show: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

impl App {
    pub fn new(server: Arc<Server>, audio: AudioOut, ui: Arc<WebUi>, token: String, demo: Option<Demo>) -> Self {
        Self { server, audio, ui, token, demo, devices: Mutex::new(None), show: Mutex::new(None) }
    }

    /// What to do when someone asks for the window (a second launch, or the tray icon).
    pub fn set_show_handler(&self, handler: impl Fn() + Send + Sync + 'static) {
        *self.show.lock().unwrap() = Some(Box::new(handler));
    }

    fn request_show(&self) -> bool {
        match self.show.lock().unwrap().as_ref() {
            Some(show) => {
                show();
                true
            }
            None => false,
        }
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
        let mut cache = self.devices.lock().unwrap();
        match cache.as_ref() {
            Some((at, list)) if at.elapsed() < Duration::from_secs(5) => list.clone(),
            _ => {
                let list = list_outputs();
                *cache = Some((Instant::now(), list.clone()));
                list
            }
        }
    }

    pub fn state(&self) -> Value {
        let (connected, phone_name, phone) = match &self.demo {
            Some(d) => (
                d.connected.load(Ordering::Relaxed),
                "Galaxy S20 FE".to_string(),
                if d.connected.load(Ordering::Relaxed) {
                    let mut p = d.phone.lock().unwrap().clone();
                    p["level"] = json!(d.levels());
                    p
                } else {
                    Value::Null
                },
            ),
            None => {
                let c = &self.server.controller;
                (c.connected(), c.phone_name(), c.state())
            }
        };
        let received = self.server.playback.levels();
        let level_in = match phone.get("level").and_then(Value::as_array) {
            Some(l) if l.len() == 2 => json!([l[0], l[1]]),
            _ => json!([received.0, received.1]),
        };
        let settings = self.server.store.settings();
        let status = self.audio.status();
        let devices = self.devices();
        let stats = &self.server.stats;
        let rel = Ordering::Relaxed;
        let pairing = self.ui.current().map(|(name, code)| json!({"name": name, "code": code}));
        json!({
            "connected": connected,
            "phone_name": phone_name,
            "phone": phone,
            "levels": {"in": level_in, "out": [received.0, received.1]},
            "pairing": pairing,
            "output": {"current": status.current, "devices": devices, "error": status.error,
                       "wanted": settings.output},
            "monitor": {"enabled": settings.monitor_enabled, "device": settings.monitor_device,
                        "volume": settings.monitor_volume, "devices": devices,
                        "current": status.monitor_current, "error": status.monitor_error},
            "phones": self.server.store.phones().iter()
                .map(|p| json!({"id": p.id, "name": p.name})).collect::<Vec<_>>(),
            "stats": {
                "packets": stats.packets.load(rel), "lost": stats.lost.load(rel),
                "rejected": stats.rejected.load(rel),
                "underruns": self.server.playback.underruns.load(rel),
                "dropped": self.server.playback.dropped.load(rel),
                "jitter_ms": stats.jitter_ms10.load(rel) as f64 / 10.0,
                "delay_ms": self.server.playback.target_ms(),
            },
            "pc_name": self.server.name,
            "accent": crate::accent::system_accent(),
            "version": VERSION,
        })
    }

    /// Handles one API call. Returns the HTTP status and the JSON answer.
    pub fn handle(&self, method: &str, path: &str, body: &Value) -> (u16, Value) {
        match (method, path) {
            ("GET", "/api/state") => (200, self.state()),
            ("POST", "/api/set") => self.set(body),
            ("POST", "/api/pair") => {
                let answered = self.ui.answer(body["ok"].as_bool().unwrap_or(false));
                (200, json!({"ok": answered}))
            }
            ("POST", "/api/output") => match body["name"].as_str() {
                Some(name) => {
                    let _ = self.server.store.update_settings(|s| s.output = name.to_string());
                    self.audio.set_output(name);
                    (200, json!({"ok": true}))
                }
                None => bad("name"),
            },
            ("POST", "/api/monitor") => self.monitor(body),
            ("POST", "/api/show") => (200, json!({"ok": self.request_show()})),
            ("POST", "/api/link") => match body["which"].as_str() {
                // Only links that are written here can be opened, never one the page makes up.
                Some("vbcable") => {
                    crate::launch::open_in_browser("https://vb-audio.com/Cable/");
                    (200, json!({"ok": true}))
                }
                _ => bad("which"),
            },
            ("POST", "/api/forget") => match body["id"].as_str() {
                Some(id) => {
                    let _ = self.server.store.remove_phone(id);
                    (200, json!({"ok": true}))
                }
                None => bad("id"),
            },
            _ => (404, json!({"ok": false, "error": "not found"})),
        }
    }

    fn set(&self, body: &Value) -> (u16, Value) {
        // Only the settings the phone knows about go through.
        let mut fields = serde_json::Map::new();
        for key in ["muted", "echo", "noise", "gain", "stereo", "low_latency"] {
            if let Some(v) = body.get(key).and_then(Value::as_bool) {
                fields.insert(key.into(), json!(v));
            }
        }
        if let Some(v) = body.get("volume").and_then(Value::as_f64) {
            fields.insert("volume".into(), json!(v.clamp(0.0, 2.0)));
        }
        if let Some(mic) = body.get("mic") {
            if mic.is_null() || mic.is_i64() {
                fields.insert("mic".into(), mic.clone());
            }
        }
        if fields.is_empty() {
            return bad("fields");
        }
        if let Some(demo) = &self.demo {
            let mut phone = demo.phone.lock().unwrap();
            for (k, v) in fields {
                phone[k.as_str()] = v;
            }
            return (200, json!({"ok": true}));
        }
        if self.server.controller.set(Value::Object(fields)) {
            (200, json!({"ok": true}))
        } else {
            (409, json!({"ok": false, "error": "phone not connected"}))
        }
    }

    fn monitor(&self, body: &Value) -> (u16, Value) {
        let before = self.server.store.settings();
        let after = self
            .server
            .store
            .update_settings(|s| {
                if let Some(v) = body["enabled"].as_bool() {
                    s.monitor_enabled = v;
                }
                if let Some(v) = body["device"].as_str() {
                    s.monitor_device = v.to_string();
                }
                if let Some(v) = body["volume"].as_f64() {
                    s.monitor_volume = v.clamp(0.0, 2.0) as f32;
                }
            })
            .unwrap_or(before.clone());
        self.server.monitor.set_gain(after.monitor_volume);
        if after.monitor_enabled != before.monitor_enabled || after.monitor_device != before.monitor_device {
            self.audio.set_monitor(after.monitor_enabled.then_some(after.monitor_device.as_str()));
        }
        (200, json!({"ok": true}))
    }
}

fn bad(what: &str) -> (u16, Value) {
    (400, json!({"ok": false, "error": format!("missing or wrong: {what}")}))
}

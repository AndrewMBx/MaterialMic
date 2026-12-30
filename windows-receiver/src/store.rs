//! Remembers this PC's id and the phones that were paired with it.

use crate::util::{hex, unhex};
use anyhow::Result;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone)]
pub struct Phone {
    pub id: String,
    pub name: String,
    /// Pairing key, hex.
    pub key: String,
    /// How many times this phone connected, and when last (seconds since 1970).
    #[serde(default)]
    pub uses: u32,
    #[serde(default)]
    pub last_used: u64,
    /// Where this phone's "ready" listener was last reachable ("ip:port"), told by the phone when
    /// it connected: waking it can try this at once, without waiting for the network search.
    #[serde(default)]
    pub wake: String,
}

/// One keyboard or mouse shortcut: what it does and which keys trigger it.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Shortcut {
    /// One of [`SHORTCUT_ACTIONS`].
    pub action: String,
    /// Modifiers as Windows names them for `RegisterHotKey` (Alt 1, Ctrl 2, Shift 4, Win 8).
    pub mods: u32,
    /// Key code (virtual key); 0 means not set yet.
    pub key: u32,
    pub enabled: bool,
}

/// Everything a shortcut can do.
pub const SHORTCUT_ACTIONS: [&str; 10] = [
    "toggle_mute",
    "mute",
    "unmute",
    "volume_up",
    "volume_down",
    "toggle_listen",
    "toggle_noise",
    "toggle_echo",
    "open",
    "disconnect",
];

/// The sound settings that live on the phone (echo, noise, gain, stereo, sending mode).
pub const SEND_KEYS: [&str; 5] = ["echo", "noise", "gain", "stereo", "low_latency"];

/// What the phone last reported for them, and what was changed with no phone connected (it is
/// sent when the next one connects).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SendPrefs {
    #[serde(default)]
    pub last: std::collections::BTreeMap<String, bool>,
    #[serde(default)]
    pub queued: std::collections::BTreeMap<String, bool>,
    /// When (milliseconds since 1970) the waiting mute was changed here: the phone keeps its own
    /// mute if it was changed after that, so the last change wins, wherever it was made.
    #[serde(default)]
    pub muted_at: u64,
}

impl SendPrefs {
    /// What to show: the change waiting to be sent, or else what the phone last said.
    pub fn shown(&self) -> std::collections::BTreeMap<String, bool> {
        let mut all = self.last.clone();
        all.extend(self.queued.iter().map(|(k, v)| (k.clone(), *v)));
        all
    }
}

/// Things the person can change in the receiver's window.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Settings {
    /// Output for apps (a virtual cable). Matched by part of its name.
    #[serde(default = "default_output")]
    pub output: String,
    /// Also play the phone on the PC's own speakers or headphones.
    #[serde(default)]
    pub monitor_enabled: bool,
    /// Device for the monitor; empty means the Windows default.
    #[serde(default)]
    pub monitor_device: String,
    #[serde(default = "default_volume")]
    pub monitor_volume: f32,
    /// The old single mute shortcut, only read once to fill `shortcuts`.
    #[serde(default = "default_hotkey")]
    pub mute_hotkey: (u32, u32),
    /// Global shortcuts (keyboard or mouse buttons) for the program's functions.
    #[serde(default)]
    pub shortcuts: Vec<Shortcut>,
    #[serde(default)]
    pub shortcuts_ready: bool,
    /// The port the receiver listens on (0: not chosen yet). It is kept between runs so a phone
    /// that remembers where this PC was finds it again at once after the program restarted.
    #[serde(default)]
    pub listen_port: u16,
    /// The close button (X) hides the window and the receiver goes on in the tray; off, it quits.
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    /// The name phones see for this computer; empty means the computer's own name.
    #[serde(default)]
    pub pc_name: String,
    /// 0 follows Windows, 1 is light, 2 is dark.
    #[serde(default)]
    pub theme: u8,
    /// Animate the interface (turn off for none).
    #[serde(default = "default_true")]
    pub animations: bool,
    /// Automatic gain done on the PC (for a phone whose microphone has none).
    #[serde(default)]
    pub pc_gain: bool,
    /// The audio treatment (rumble filter, equalizer, gate, compressor, suppressor strength).
    #[serde(default)]
    pub fx: crate::fx::Fx,
    /// The window with rounded corners (drawn by us) did not show up once: use the plain Windows
    /// window from now on.
    #[serde(default)]
    pub classic_window: bool,
    /// The accent color the person chose (None: the one Windows uses).
    #[serde(default)]
    pub accent: Option<[u8; 3]>,
    /// The phone's sound settings, as last known (shown when no phone is connected).
    #[serde(default)]
    pub send: SendPrefs,
    /// Only the buttons (and other marks) have the accent color; the rest of the window is gray.
    #[serde(default)]
    pub plain_surfaces: bool,
    /// The style of color: 0 tonal, 1 vibrant, 2 expressive, 3 neutral, 4 monochrome (see `theme::palette_styled`).
    #[serde(default)]
    pub scheme: u8,
    /// The tray and taskbar icon turns red when muted (otherwise it takes the opposite theme).
    #[serde(default)]
    pub tray_red: bool,
    /// Play a small sound when the microphone is muted or unmuted.
    #[serde(default = "default_true")]
    pub mute_sound: bool,
    /// Play a sound when a phone connects or goes away.
    #[serde(default = "default_true")]
    pub link_sound: bool,
    /// Let that sound change a little each time (still lower to mute, higher to unmute).
    #[serde(default = "default_true")]
    pub mute_vary: bool,
    /// The first sounds (two or three plain notes) instead of the soft drum.
    #[serde(default)]
    pub classic_sounds: bool,
    /// Start with Windows, in the tray.
    #[serde(default)]
    pub autostart: bool,
    /// What to do about a newer version (look and say so, by default).
    #[serde(default)]
    pub update_mode: crate::update::Mode,
    #[serde(default)]
    pub update_channel: crate::update::Channel,
}

/// Ctrl + Alt + M.
pub const DEFAULT_HOTKEY: (u32, u32) = (0x0002 | 0x0001, 0x4D);

fn default_hotkey() -> (u32, u32) {
    DEFAULT_HOTKEY
}

fn default_true() -> bool {
    true
}

fn default_output() -> String {
    "CABLE Input".into()
}

fn default_volume() -> f32 {
    1.0
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output: default_output(),
            monitor_enabled: false,
            monitor_device: String::new(),
            monitor_volume: 1.0,
            mute_hotkey: DEFAULT_HOTKEY,
            shortcuts: Vec::new(),
            shortcuts_ready: false,
            listen_port: 0,
            close_to_tray: true,
            pc_name: String::new(),
            theme: 0,
            animations: true,
            classic_window: false,
            pc_gain: false,
            fx: crate::fx::Fx::default(),
            accent: None,
            send: SendPrefs::default(),
            plain_surfaces: false,
            scheme: 0,
            tray_red: false,
            mute_sound: true,
            mute_vary: true,
            classic_sounds: false,
            link_sound: true,
            autostart: false,
            update_mode: crate::update::Mode::default(),
            update_channel: crate::update::Channel::default(),
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Data {
    pc_id: String,
    phones: Vec<Phone>,
    #[serde(default)]
    settings: Settings,
}

pub struct Store {
    path: Option<PathBuf>,
    data: Mutex<Data>,
    /// `Settings::pc_gain`, where the audio thread can read it without locking anything.
    pc_gain: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// `Settings::fx`, for the audio thread.
    fx: std::sync::Arc<std::sync::RwLock<crate::fx::Fx>>,
    /// What the treatment was before each change, for undo and redo.
    fx_history: Mutex<crate::fx::History>,
    /// The QR code on screen for pairing, if any (never saved).
    pub qr: Mutex<Option<crate::qrpair::QrSession>>,
    /// Phones the person picked in the "add device" window (id -> when): the PC already said yes to
    /// them, so when one of them asks to pair the PC does not ask again. Never saved.
    invited: Mutex<std::collections::HashMap<String, std::time::Instant>>,
    /// What the second copy of the saved settings (presets) holds, so it is only written when it changes.
    backup_last: Mutex<Option<String>>,
}

/// How long a pick made on the PC stays good: time for the person to answer on the phone.
const INVITE_LIFE: std::time::Duration = std::time::Duration::from_secs(120);

impl Store {
    /// The person picked this phone on the PC.
    pub fn invite(&self, phone_id: &str) {
        self.invited.lock().unwrap().insert(phone_id.to_string(), std::time::Instant::now());
    }

    /// Whether the phone was picked on the PC a moment ago. A pick is used once.
    pub fn take_invite(&self, phone_id: &str) -> bool {
        let mut invited = self.invited.lock().unwrap();
        invited.retain(|_, t| t.elapsed() < INVITE_LIFE);
        invited.remove(phone_id).is_some()
    }

    /// Loads (or creates) the store at `path`. `None` keeps everything in memory (tests).
    pub fn open(path: Option<PathBuf>) -> Result<Self> {
        let mut data: Data = match &path {
            Some(p) if p.exists() => serde_json::from_slice(&std::fs::read(p)?)?,
            _ => Data::default(),
        };
        // The presets have a second copy outside the settings folder, so they survive an uninstall that
        // also deletes the settings: with none of their own they come back from it.
        if data.settings.fx.saved.is_empty() {
            if let Some(saved) = path.as_deref().and_then(read_backup) {
                data.settings.fx.saved = saved;
            }
        }
        // First run with shortcuts: the old mute shortcut becomes the first one.
        if !data.settings.shortcuts_ready {
            let (mods, key) = data.settings.mute_hotkey;
            if key != 0 {
                data.settings.shortcuts.push(Shortcut { action: "toggle_mute".into(), mods, key, enabled: true });
            }
            data.settings.shortcuts_ready = true;
        }
        if data.pc_id.is_empty() {
            let mut id = [0u8; 16];
            rand::rngs::OsRng.fill_bytes(&mut id);
            data.pc_id = hex(&id);
        }
        let pc_gain = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(data.settings.pc_gain));
        let fx = std::sync::Arc::new(std::sync::RwLock::new(data.settings.fx.clone().clamped()));
        let store = Self { path, data: Mutex::new(data), pc_gain, fx, fx_history: Mutex::new(crate::fx::History::default()), qr: Mutex::new(None), invited: Mutex::new(Default::default()), backup_last: Mutex::new(None) };
        store.save()?;
        Ok(store)
    }

    pub fn fx_handle(&self) -> std::sync::Arc<std::sync::RwLock<crate::fx::Fx>> {
        self.fx.clone()
    }

    pub fn pc_gain_flag(&self) -> std::sync::Arc<std::sync::atomic::AtomicBool> {
        self.pc_gain.clone()
    }

    pub fn pc_id(&self) -> String {
        self.data.lock().unwrap().pc_id.clone()
    }

    pub fn key_for(&self, phone_id: &str) -> Option<[u8; 32]> {
        let data = self.data.lock().unwrap();
        let phone = data.phones.iter().find(|p| p.id == phone_id)?;
        unhex(&phone.key).ok()?.try_into().ok()
    }

    /// The paired phones, the one used most often first.
    pub fn phones(&self) -> Vec<Phone> {
        let mut phones = self.data.lock().unwrap().phones.clone();
        phones.sort_by(|a, b| b.uses.cmp(&a.uses).then(b.last_used.cmp(&a.last_used)));
        phones
    }

    /// Counts a connection of this phone.
    pub fn touch_phone(&self, id: &str) {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        {
            let mut data = self.data.lock().unwrap();
            if let Some(phone) = data.phones.iter_mut().find(|p| p.id == id) {
                phone.uses = phone.uses.saturating_add(1);
                phone.last_used = now;
            }
        }
        let _ = self.save();
    }

    /// Notes where this phone's "ready" listener can be reached (`ip:port`).
    pub fn set_phone_wake(&self, id: &str, wake: &str) {
        {
            let mut data = self.data.lock().unwrap();
            match data.phones.iter_mut().find(|p| p.id == id) {
                Some(phone) if phone.wake != wake => phone.wake = wake.to_string(),
                _ => return,
            }
        }
        let _ = self.save();
    }

    /// Where this phone's "ready" listener was last reachable, if known.
    pub fn phone_wake(&self, id: &str) -> Option<std::net::SocketAddr> {
        self.data.lock().unwrap().phones.iter().find(|p| p.id == id)?.wake.parse().ok()
    }

    /// Opens the listening socket on the port used last time, or on a free one (kept for next time).
    pub fn listen(&self) -> std::io::Result<std::net::TcpListener> {
        let wanted = self.settings().listen_port;
        let listener = if wanted != 0 {
            std::net::TcpListener::bind(("0.0.0.0", wanted)).or_else(|_| std::net::TcpListener::bind("0.0.0.0:0"))?
        } else {
            std::net::TcpListener::bind("0.0.0.0:0")?
        };
        let port = listener.local_addr()?.port();
        if port != wanted {
            let _ = self.update_settings(|s| s.listen_port = port);
        }
        Ok(listener)
    }

    /// A phone told us it has a new name.
    pub fn rename_phone(&self, id: &str, name: &str) {
        let changed = {
            let mut data = self.data.lock().unwrap();
            match data.phones.iter_mut().find(|p| p.id == id) {
                Some(phone) if phone.name != name && !name.is_empty() => {
                    phone.name = name.to_string();
                    true
                }
                _ => false,
            }
        };
        if changed {
            let _ = self.save();
        }
    }

    pub fn remove_phone(&self, id: &str) -> Result<()> {
        self.data.lock().unwrap().phones.retain(|p| p.id != id);
        self.save()
    }

    pub fn settings(&self) -> Settings {
        self.data.lock().unwrap().settings.clone()
    }

    /// Changes a setting for now, without writing the file (for values that change many times a
    /// second, like a color being dragged). The next `update_settings` saves it.
    pub fn change_settings_unsaved(&self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.data.lock().unwrap().settings);
    }

    /// The phone reported its state: remember its sound settings (written only when they change).
    pub fn see_send_state(&self, state: &serde_json::Value) {
        let changed = {
            let mut data = self.data.lock().unwrap();
            let mut changed = false;
            // What this phone can do (so the window shows only that, even with no phone).
            for key in ["echo", "gain", "stereo"] {
                if let Some(v) = state["can"][key].as_bool() {
                    changed |= data.settings.send.last.insert(format!("can_{key}"), v) != Some(v);
                }
            }
            for key in SEND_KEYS {
                if let Some(v) = state[key].as_bool() {
                    changed |= data.settings.send.last.insert(key.to_string(), v) != Some(v);
                }
            }
            changed
        };
        if changed {
            let _ = self.save();
        }
    }

    /// A sound setting changed with no phone connected: it waits for the next one.
    pub fn queue_send(&self, key: &str, value: bool) {
        let _ = self.update_settings(|s| {
            s.send.queued.insert(key.to_string(), value);
        });
    }

    /// Mute changed with no phone connected: it waits for the next one, with the time it was changed.
    pub fn queue_mute(&self, value: bool) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        let _ = self.update_settings(|s| {
            s.send.queued.insert("muted".to_string(), value);
            s.send.muted_at = now;
        });
    }

    /// The changes that waited for a phone, as the fields of a "set" message (and forgets them).
    /// A waiting mute carries `at`, the time it was changed.
    pub fn take_queued_send(&self) -> Option<serde_json::Value> {
        let (queued, muted_at) = {
            let mut data = self.data.lock().unwrap();
            (std::mem::take(&mut data.settings.send.queued), data.settings.send.muted_at)
        };
        if queued.is_empty() {
            return None;
        }
        let _ = self.save();
        let mut fields = serde_json::json!(queued);
        if queued.contains_key("muted") && muted_at > 0 {
            fields["at"] = serde_json::json!(muted_at);
        }
        Some(fields)
    }

    pub fn update_settings(&self, change: impl FnOnce(&mut Settings)) -> Result<Settings> {
        let updated = {
            let mut data = self.data.lock().unwrap();
            change(&mut data.settings);
            self.pc_gain.store(data.settings.pc_gain, std::sync::atomic::Ordering::Relaxed);
            data.settings.fx = data.settings.fx.clone().clamped();
            *self.fx.write().unwrap() = data.settings.fx.clone();
            data.settings.clone()
        };
        self.save()?;
        Ok(updated)
    }

    /// A change to the audio treatment, remembered so it can be taken back.
    pub fn change_fx(&self, change: crate::fx::FxSet) -> Result<Settings> {
        let mut history = self.fx_history.lock().unwrap();
        self.update_settings(|s| history.apply(&mut s.fx, change))
    }

    /// Any other change to the treatment (the voice measurement), remembered the same way.
    pub fn edit_fx(&self, change: impl FnOnce(&mut crate::fx::Fx)) -> Result<Settings> {
        let mut history = self.fx_history.lock().unwrap();
        self.update_settings(|s| history.edit(&mut s.fx, change))
    }

    /// Takes the last change to the treatment back (false when there is none).
    pub fn undo_fx(&self) -> bool {
        let mut history = self.fx_history.lock().unwrap();
        let mut done = false;
        let _ = self.update_settings(|s| done = history.undo(&mut s.fx));
        done
    }

    /// Puts back what `undo_fx` took back.
    pub fn redo_fx(&self) -> bool {
        let mut history = self.fx_history.lock().unwrap();
        let mut done = false;
        let _ = self.update_settings(|s| done = history.redo(&mut s.fx));
        done
    }

    pub fn add_phone(&self, id: &str, name: &str, key: &[u8; 32]) -> Result<()> {
        {
            let mut data = self.data.lock().unwrap();
            data.phones.retain(|p| p.id != id);
            data.phones.push(Phone { id: id.into(), name: name.into(), key: hex(key), uses: 0, last_used: 0, wake: String::new() });
        }
        self.save()
    }

    fn save(&self) -> Result<()> {
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let (bytes, saved) = {
                let data = self.data.lock().unwrap();
                (serde_json::to_vec_pretty(&*data)?, serde_json::to_string(&data.settings.fx.saved)?)
            };
            std::fs::write(path, bytes)?;
            // The second copy of the presets, written only when they changed (best effort).
            let mut last = self.backup_last.lock().unwrap();
            if last.as_deref() != Some(saved.as_str()) {
                if let Some(copy) = backup_path(path) {
                    if let Some(dir) = copy.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    if std::fs::write(&copy, &saved).is_ok() {
                        *last = Some(saved);
                    }
                }
            }
        }
        Ok(())
    }
}

/// Where the second copy of the presets is kept: `%LOCALAPPDATA%\MaterialMic\presets.json` on Windows
/// (the uninstaller never touches it, even when it deletes the settings), beside the settings elsewhere.
fn backup_path(settings: &std::path::Path) -> Option<PathBuf> {
    if cfg!(windows) {
        if let Some(base) = std::env::var_os("LOCALAPPDATA") {
            return Some(PathBuf::from(base).join("MaterialMic").join("presets.json"));
        }
    }
    Some(settings.with_file_name("presets-backup.json"))
}

fn read_backup(settings: &std::path::Path) -> Option<crate::fx::Saved> {
    let text = std::fs::read(backup_path(settings)?).ok()?;
    serde_json::from_slice(&text).ok()
}

/// `%APPDATA%\MaterialMic\receiver.json` on Windows, `~/.config/materialmic/receiver.json` elsewhere.
pub fn default_path() -> Option<PathBuf> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        return Some(PathBuf::from(appdata).join("MaterialMic").join("receiver.json"));
    }
    let home = std::env::var_os("HOME")?;
    Some(PathBuf::from(home).join(".config").join("materialmic").join("receiver.json"))
}

/// Adds a line to `connection.log` beside the settings (kept short), so a dropped connection can
/// be looked into afterwards. Times are UTC.
pub fn connection_log(message: &str) {
    let Some(dir) = default_path().and_then(|p| p.parent().map(|d| d.to_path_buf())) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("connection.log");
    if std::fs::metadata(&path).map(|m| m.len() > 100_000).unwrap_or(false) {
        let _ = std::fs::remove_file(&path);
    }
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let line = format!("{:02}:{:02}:{:02} UTC  {message}\n", secs / 3600 % 24, secs / 60 % 60, secs % 60);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod backup_tests {
    use super::*;

    #[test]
    fn presets_come_back_from_their_second_copy_when_the_settings_are_gone() {
        let dir = std::env::temp_dir().join(format!("mm-backup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("receiver.json");
        {
            let store = Store::open(Some(path.clone())).unwrap();
            store
                .update_settings(|s| {
                    let set = s.fx.eq_set();
                    s.fx.saved.eq.push(crate::fx::Named { name: "Voz".into(), set });
                })
                .unwrap();
        }
        // The settings are deleted (an uninstall that also deletes them): the presets are still there.
        std::fs::remove_file(&path).unwrap();
        let store = Store::open(Some(path.clone())).unwrap();
        assert_eq!(store.settings().fx.saved.eq.len(), 1);
        assert_eq!(store.settings().fx.saved.eq[0].name, "Voz");
        // Deleting them on purpose is remembered too: they do not come back.
        store.update_settings(|s| s.fx.saved.eq.clear()).unwrap();
        drop(store);
        std::fs::remove_file(&path).unwrap();
        let store = Store::open(Some(path)).unwrap();
        assert!(store.settings().fx.saved.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod send_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sound_changes_made_with_no_phone_wait_and_go_out_once() {
        let store = Store::open(None).unwrap();
        // What the phone said last is what is shown.
        store.see_send_state(&json!({"echo": true, "noise": false, "stereo": false}));
        assert_eq!(store.settings().send.shown().get("echo"), Some(&true));
        // A change with no phone shows at once and waits.
        store.queue_send("noise", true);
        store.queue_send("echo", false);
        let shown = store.settings().send.shown();
        assert_eq!((shown.get("noise"), shown.get("echo")), (Some(&true), Some(&false)));
        // The next phone gets exactly those changes (not what the old state was), then they are gone.
        assert_eq!(store.take_queued_send(), Some(json!({"echo": false, "noise": true})));
        assert_eq!(store.take_queued_send(), None);
        // The phone's own report takes over again.
        store.see_send_state(&json!({"echo": false, "noise": true}));
        assert_eq!(store.settings().send.shown().get("noise"), Some(&true));
    }
}

#[cfg(test)]
mod listen_tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("mm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("receiver.json")
    }

    #[test]
    fn the_receiver_listens_on_the_same_port_after_a_restart() {
        let path = temp("listen");
        let first = {
            let store = Store::open(Some(path.clone())).unwrap();
            store.listen().unwrap().local_addr().unwrap().port()
        };
        let store = Store::open(Some(path.clone())).unwrap();
        assert_eq!(store.settings().listen_port, first, "kept in the settings");
        let again = store.listen().unwrap();
        assert_eq!(again.local_addr().unwrap().port(), first, "the phone's remembered address is still right");
        // The port is taken by someone else: another one is used and kept instead.
        let other = store.listen().unwrap();
        let second = other.local_addr().unwrap().port();
        assert_ne!(second, first);
        assert_eq!(store.settings().listen_port, second);
    }

    #[test]
    fn where_a_phone_can_be_woken_is_remembered() {
        let path = temp("wake");
        let key = [3u8; 32];
        {
            let store = Store::open(Some(path.clone())).unwrap();
            store.add_phone("p1", "Galaxy", &key).unwrap();
            assert_eq!(store.phone_wake("p1"), None);
            store.set_phone_wake("p1", "192.168.0.7:49321");
            store.set_phone_wake("nobody", "192.168.0.8:1");
        }
        let store = Store::open(Some(path)).unwrap();
        assert_eq!(store.phone_wake("p1"), Some("192.168.0.7:49321".parse().unwrap()));
        assert_eq!(store.phone_wake("nobody"), None);
        assert_eq!(store.phone_wake("p1").map(|a| a.port()), Some(49321));
    }
}

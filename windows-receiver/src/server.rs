//! TCP control server: pairing, sessions, and the UDP audio receiver.

use crate::crypto::{self, AudioCipher, Sealer};
use crate::denoise::Denoiser;
use crate::playback::{Playback, FRAME};
use crate::qrpair;
use crate::store::Store;
use crate::util::{b64, unb64};
use crate::wire::{parse_audio_header, read_json, write_json, AUDIO_HEADER_LEN, read_mixed};
use anyhow::{anyhow, bail, Context, Result};
use audiopus::coder::Decoder;
use audiopus::packet::Packet;
use audiopus::{Channels, MutSignals, SampleRate};
use p256::ecdh::EphemeralSecret;
use p256::{EncodedPoint, PublicKey};
use rand::{rngs::OsRng, Rng, RngCore};
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

pub trait Ui: Send + Sync {
    /// Asks the person whether this phone may pair (`code` is empty: there are no digits to compare).
    fn confirm_pairing(&self, phone_name: &str, code: &str) -> bool;
    fn log(&self, message: &str);
}

/// What the PC knows about the phone and a way to send it changes.
/// How long a phone that just dropped still counts as connected on screen.
const GRACE: Duration = Duration::from_secs(4);

#[derive(Default)]
pub struct Controller {
    sender: Mutex<Option<Sender<Value>>>,
    state: Mutex<Value>,
    phone_name: Mutex<String>,
    /// The id of the phone that is connected (names can repeat, e.g. after reinstalling the phone app).
    phone_id: Mutex<String>,
    mute_hook: Mutex<Option<Box<dyn Fn(bool) + Send + Sync>>>,
    link_hook: Mutex<Option<Box<dyn Fn(bool) + Send + Sync>>>,
    /// True once `link_hook(true)` was called and `link_hook(false)` was not yet.
    announced: AtomicBool,
    /// What the phone last reported, kept for a moment after a quick drop (see `GRACE`).
    held: Mutex<Option<(Instant, Value)>>,
    /// How much louder than the phone sent it the sound is made here (f32 bits, 1.0 or more).
    boost_bits: AtomicU32,
    /// Counts the sessions; only the newest one counts (a phone that reconnects while its old
    /// connection is still open must not be removed when the old one finally ends).
    generation: AtomicU64,
    /// The control connection of the newest session, to cut it off when a newer one starts.
    live_conn: Mutex<Option<TcpStream>>,
}

impl Controller {
    /// A new session starts: from now on it is the one that counts, and an older one that is
    /// still open (its phone has dropped without the PC noticing yet) is cut off at once.
    fn begin_session(&self, conn: &TcpStream) -> u64 {
        let number = self.generation.fetch_add(1, Ordering::SeqCst) + 1;
        let old = std::mem::replace(&mut *self.live_conn.lock().unwrap(), conn.try_clone().ok());
        if let Some(old) = old {
            let _ = old.shutdown(std::net::Shutdown::Both);
        }
        number
    }

    fn is_current(&self, number: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == number
    }

    /// Asks the phone to change some settings, e.g. `{"muted": true}`.
    pub fn set(&self, fields: Value) -> bool {
        match self.sender.lock().unwrap().as_ref() {
            Some(tx) => tx.send(fields).is_ok(),
            None => false,
        }
    }

    /// Ends the connection on purpose: the phone is told so, and does not come back by itself.
    pub fn disconnect(&self) -> bool {
        self.set(json!({"bye": true}))
    }

    pub fn state(&self) -> Value {
        self.state.lock().unwrap().clone()
    }

    /// Whether the phone should still be shown as connected: it is, or it dropped a moment ago
    /// (a screen turning off, the audio format changing) and may be back any second.
    pub fn shown(&self) -> Option<Value> {
        if self.connected() {
            let state = self.state();
            if !state.is_null() {
                return Some(state);
            }
            // Back, but the phone has not reported yet: keep what was shown until it does.
            if let Some((at, old)) = &*self.held.lock().unwrap() {
                if at.elapsed() < GRACE {
                    return Some(old.clone());
                }
            }
            return Some(state);
        }
        match &*self.held.lock().unwrap() {
            Some((at, state)) if at.elapsed() < GRACE => Some(state.clone()),
            _ => None,
        }
    }

    pub fn phone_id(&self) -> String {
        self.phone_id.lock().unwrap().clone()
    }

    pub fn phone_name(&self) -> String {
        self.phone_name.lock().unwrap().clone()
    }

    pub fn connected(&self) -> bool {
        self.sender.lock().unwrap().is_some()
    }

    /// Calls `hook(muted)` whenever the phone reports a different mute state than before (not for
    /// the first report of a connection).
    pub fn on_mute_change(&self, hook: impl Fn(bool) + Send + Sync + 'static) {
        *self.mute_hook.lock().unwrap() = Some(Box::new(hook));
    }

    /// Calls `hook(true)` when a phone connects and `hook(false)` when it goes away.
    pub fn on_link_change(&self, hook: impl Fn(bool) + Send + Sync + 'static) {
        *self.link_hook.lock().unwrap() = Some(Box::new(hook));
    }

    /// The phone came or went. A drop that ends on its own is not announced at once: if the phone
    /// is back within `GRACE`, nothing changed as far as the person can tell.
    fn link_changed(self: &Arc<Self>, connected: bool, quick_return_possible: bool) {
        if connected {
            if !self.announced.swap(true, Ordering::SeqCst) {
                self.announce(true);
            }
            return;
        }
        if !quick_return_possible {
            *self.held.lock().unwrap() = None;
            if self.announced.swap(false, Ordering::SeqCst) {
                self.announce(false);
            }
            return;
        }
        let me = self.clone();
        thread::spawn(move || {
            thread::sleep(GRACE);
            if !me.connected() {
                *me.held.lock().unwrap() = None;
                if me.announced.swap(false, Ordering::SeqCst) {
                    me.announce(false);
                }
            }
        });
    }

    fn announce(&self, connected: bool) {
        if let Some(hook) = self.link_hook.lock().unwrap().as_ref() {
            hook(connected);
        }
    }

    /// The volume the PC adds: above 100% always (the phone sends the sound as it is), and also
    /// below it when the phone says the PC sets the volume (`pc_volume`, with noise suppression on).
    pub fn boost(&self) -> f32 {
        let bits = self.boost_bits.load(Ordering::Relaxed);
        // Nothing stored yet (the default) is no change.
        let value = if bits == 0 { 1.0 } else { f32::from_bits(bits) };
        if value.is_finite() && value > 0.0 { value.min(3.0) } else { 1.0 }
    }

    fn new_state(&self, msg: Value) {
        let volume = msg["volume"].as_f64().unwrap_or(1.0) as f32;
        let pc_volume = msg["pc_volume"].as_bool().unwrap_or(false);
        // Never exactly 0 (that is how "nothing stored" looks): a volume of 0 is a tiny one.
        let wanted = if pc_volume { volume.max(1e-6) } else { volume.max(1.0) };
        self.boost_bits.store(wanted.to_bits(), Ordering::Relaxed);
        let muted = msg["muted"].as_bool().unwrap_or(false);
        let before = {
            let mut state = self.state.lock().unwrap();
            let before = state.get("muted").and_then(Value::as_bool);
            *state = msg;
            before
        };
        // The phone has reported again: what was kept from before is no longer needed.
        *self.held.lock().unwrap() = None;
        if before.is_some_and(|b| b != muted) {
            if let Some(hook) = self.mute_hook.lock().unwrap().as_ref() {
                hook(muted);
            }
        }
    }
}

#[derive(Default)]
pub struct Stats {
    pub packets: AtomicU64,
    pub lost: AtomicU64,
    pub rejected: AtomicU64,
    /// Network jitter (RFC 3550 style) and the delay chosen from it, in milliseconds x10.
    pub jitter_ms10: AtomicU64,
    /// What the phone is sending now: codec (1 Opus, 2 PCM) and channels, for the window.
    pub codec: AtomicU8,
    pub channels: AtomicU8,
    /// The peak of the latest audio just before the treatment (f32 bits), for the gate's marker.
    pub fx_in_peak: AtomicU32,
    /// The level (dB, f32 bits) under which the gate is closing the sound now.
    pub gate_db: AtomicU32,
    /// When the window last asked for the spectrum (milliseconds of the clock), and the bars.
    pub analyzer_seen_ms: AtomicU64,
    pub spectrum: std::sync::Mutex<Vec<u8>>,
    /// Milliseconds left of measuring the person's voice for the equalizer (0: not measuring).
    pub calib_ms: AtomicU32,
    /// How the last measuring ended: 0 none yet (or measuring), 1 the equalizer was set, 2 no voice was heard.
    pub calib_result: std::sync::atomic::AtomicU8,
}

/// A clock in milliseconds that only the audio and the window compare with each other.
pub fn clock_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// True if the other side closed the connection without sending anything (a quick "are you there?").
fn closed_at_once(conn: &TcpStream) -> bool {
    let _ = conn.set_read_timeout(Some(Duration::from_millis(300)));
    let mut byte = [0u8; 1];
    matches!(conn.peek(&mut byte), Ok(0))
}

pub struct Server {
    pub store: Arc<Store>,
    pub ui: Arc<dyn Ui>,
    /// Where the audio is played for apps (a virtual cable).
    pub playback: Arc<Playback>,
    /// A second copy, for listening on the PC's own speakers or headphones.
    pub monitor: Arc<Playback>,
    pub controller: Arc<Controller>,
    pub stats: Arc<Stats>,
    pub name: String,
    /// Whether to clean the noise on the PC; follows the phone's `noise` setting.
    pub noise_on: Arc<AtomicBool>,
}

impl Server {
    /// Accepts connections forever. Only one phone is served at a time.
    pub fn serve(self: &Arc<Self>, listener: TcpListener) -> Result<()> {
        for conn in listener.incoming() {
            let Ok(conn) = conn else { continue };
            let me = self.clone();
            thread::spawn(move || {
                let peer = conn.peer_addr().map(|a| a.to_string()).unwrap_or_default();
                // A phone looking for this PC may only touch the door and leave: not worth a log line.
                if closed_at_once(&conn) {
                    return;
                }
                if let Err(e) = me.handle(conn) {
                    let line = format!("Connection from {peer} ended: {e:#}");
                    crate::store::connection_log(&line);
                    me.ui.log(&line);
                }
            });
        }
        Ok(())
    }

    pub(crate) fn handle(&self, mut conn: TcpStream) -> Result<()> {
        // Not there on a Bluetooth socket.
        let _ = conn.set_nodelay(true);
        let _ = conn.set_read_timeout(Some(Duration::from_secs(30)));
        let first = read_json(&mut conn, None)?;
        match first["t"].as_str() {
            Some("pair1") => self.pairing(conn, first),
            Some("pairq") => self.pairing_qr(conn, first),
            Some("hello") => self.session(conn, first),
            _ => bail!("unexpected first message"),
        }
    }

    fn pairing(&self, mut conn: TcpStream, pair1: Value) -> Result<()> {
        let phone_id = pair1["id"].as_str().context("missing id")?.to_string();
        let phone_name = pair1["name"].as_str().unwrap_or("Phone").to_string();
        let commit = unb64(pair1["commit"].as_str().context("missing commit")?)?;

        let secret = EphemeralSecret::random(&mut OsRng);
        let pk_b = EncodedPoint::from(secret.public_key()).as_bytes().to_vec();
        let mut n_b = [0u8; 16];
        OsRng.fill_bytes(&mut n_b);
        write_json(
            &mut conn,
            None,
            &json!({"t":"pair2","id":self.store.pc_id(),"name":self.display_name(),"pk":b64(&pk_b),"n":b64(&n_b)}),
        )?;

        let pair3 = read_json(&mut conn, None)?;
        let pk_a = unb64(pair3["pk"].as_str().context("missing pk")?)?;
        let n_a = unb64(pair3["n"].as_str().context("missing n")?)?;
        if crypto::commitment(&pk_a, &n_a).as_slice() != commit.as_slice() {
            bail!("pairing commitment does not match");
        }
        let phone_pk = PublicKey::from_sec1_bytes(&pk_a).map_err(|_| anyhow!("bad public key"))?;
        let z = secret.diffie_hellman(&phone_pk);
        let (key, _code) = crypto::pairing_secrets(z.raw_secret_bytes(), &pk_a, &pk_b, &n_a, &n_b);

        // The person has up to a minute to answer. Only the phone's name is shown, not the code; and
        // a phone the person picked on this PC was already said yes to.
        let _ = conn.set_read_timeout(Some(Duration::from_secs(90)));
        let accepted = self.store.take_invite(&phone_id) || self.ui.confirm_pairing(&phone_name, "");
        write_json(&mut conn, None, &json!({"t": if accepted { "pair_ok" } else { "pair_no" }}))?;
        let answer = read_json(&mut conn, None)?;
        if accepted && answer["t"] == "pair_ok" {
            self.store.add_phone(&phone_id, &phone_name, &key)?;
            self.ui.log(&format!("Paired with {phone_name}."));
            Ok(())
        } else {
            bail!("pairing was not confirmed on both devices")
        }
    }

    /// Pairing by QR code: the phone proved it saw the code on screen, so there are no numbers to
    /// compare; the person only says yes to this phone. The PC's answer proves it has the key the
    /// code was made for.
    fn pairing_qr(&self, mut conn: TcpStream, msg: Value) -> Result<()> {
        let phone_id = msg["id"].as_str().context("missing id")?.to_string();
        let phone_name = msg["name"].as_str().unwrap_or("Phone").to_string();
        let pk_a = unb64(msg["pk"].as_str().context("missing pk")?)?;
        let n_a = unb64(msg["n"].as_str().context("missing n")?)?;
        let mac = unb64(msg["mac"].as_str().context("missing mac")?)?;

        let session = {
            let mut slot = self.store.qr.lock().unwrap();
            let verdict = match slot.as_mut() {
                None => Err("qr_none"),
                Some(s) if s.expired() => Err("qr_expired"),
                Some(s) => match s.check(&pk_a, &n_a, &mac) {
                    qrpair::Check::Ok => Ok(()),
                    qrpair::Check::Wrong => Err("qr_wrong"),
                    qrpair::Check::TooMany => Err("qr_expired"),
                },
            };
            match verdict {
                // A code works once: from here on nobody else can use it.
                Ok(()) => slot.take().unwrap(),
                Err(code) => {
                    if code == "qr_expired" {
                        *slot = None;
                    }
                    drop(slot);
                    write_json(&mut conn, None, &json!({"t":"error","code":code}))?;
                    bail!("pairing by code refused: {code}");
                }
            }
        };
        let phone_pk = PublicKey::from_sec1_bytes(&pk_a).map_err(|_| anyhow!("bad public key"))?;
        let z = session.secret.diffie_hellman(&phone_pk);
        let mut n_b = [0u8; 16];
        OsRng.fill_bytes(&mut n_b);
        let (key, transcript) = qrpair::pairing_key(z.raw_secret_bytes(), &pk_a, &session.pk, &n_a, &n_b, &session.token);

        // The code on the PC's screen is the PC's yes: whoever read it is let in, so nothing is asked
        // here. (`pairq_wait` is still sent first, so a phone can show that it is waiting.)
        write_json(&mut conn, None, &json!({"t":"pairq_wait"}))?;
        let _ = conn.set_read_timeout(Some(Duration::from_secs(30)));
        write_json(
            &mut conn,
            None,
            &json!({"t":"pairq2","id":self.store.pc_id(),"name":self.display_name(),"pk":b64(&session.pk),"n":b64(&n_b),
                    "mac":b64(&qrpair::reply_mac(&key, &transcript))}),
        )?;
        let answer = read_json(&mut conn, None)?;
        if answer["t"] == "pair_ok" {
            self.store.add_phone(&phone_id, &phone_name, &key)?;
            self.ui.log(&format!("Paired with {phone_name} (by code)."));
            Ok(())
        } else {
            bail!("the phone did not confirm the pairing")
        }
    }

    /// The name phones see: the one the person chose, or the computer's own.
    pub fn display_name(&self) -> String {
        let chosen = self.store.settings().pc_name;
        if chosen.trim().is_empty() { self.name.clone() } else { chosen.trim().to_string() }
    }

    fn session(&self, mut conn: TcpStream, hello: Value) -> Result<()> {
        let phone_id = hello["id"].as_str().context("missing id")?;
        let n_a = unb64(hello["n"].as_str().context("missing n")?)?;
        let Some(pairing_key) = self.store.key_for(phone_id) else {
            write_json(&mut conn, None, &json!({"t":"error","code":"unknown_device"}))?;
            bail!("unknown phone {phone_id}");
        };
        let mut n_b = [0u8; 16];
        OsRng.fill_bytes(&mut n_b);
        write_json(&mut conn, None, &json!({"t":"welcome","id":self.store.pc_id(),"n":b64(&n_b),"name":self.display_name()}))?;

        let keys = crypto::session_keys(&pairing_key, &n_a, &n_b);
        let mut open = Sealer::new(&keys.phone_to_pc);
        let mut seal = Sealer::new(&keys.pc_to_phone);

        let stream_msg = read_json(&mut conn, Some(&mut open))?;
        if stream_msg["t"] != "stream" {
            bail!("expected stream");
        }
        let codec = match stream_msg["codec"].as_str() {
            Some("opus") => Codec::Opus,
            Some("pcm16") => Codec::Pcm16,
            _ => bail!("unsupported codec"),
        };

        let channels = if stream_msg["channels"].as_u64() == Some(2) { 2 } else { 1 };
        self.stats.codec.store(if matches!(codec, Codec::Opus) { 1 } else { 2 }, Ordering::Relaxed);
        self.stats.channels.store(channels as u8, Ordering::Relaxed);

        // Over Bluetooth there is no second channel: the audio shares the control stream.
        let in_stream = stream_msg["link"] == "bt";
        let (source, port, audio_tx) = if in_stream {
            let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(64);
            (AudioSource::Stream(rx), 0, Some(tx))
        } else {
            let udp = UdpSocket::bind("0.0.0.0:0")?;
            udp.set_read_timeout(Some(Duration::from_millis(250)))?;
            let port = udp.local_addr()?.port();
            (AudioSource::Udp(udp), port, None)
        };
        let sid: u32 = OsRng.gen();
        write_json(&mut conn, Some(&mut seal), &json!({"t":"ready","udp":port,"sid":sid}))?;

        let phone_name = hello["name"].as_str().unwrap_or("phone").to_string();
        self.store.touch_phone(phone_id);
        // Where the phone's "ready" listener can be reached, to wake it at once next time.
        if let (Some(port), Ok(peer)) = (hello["wake"].as_u64().filter(|p| (1..=65535).contains(p)), conn.peer_addr()) {
            self.store.set_phone_wake(phone_id, &std::net::SocketAddr::new(peer.ip(), port as u16).to_string());
        }
        let prev = hello["prev"].as_str().unwrap_or("").to_string();
        let via = if in_stream { ", Bluetooth" } else { "" };
        let line = format!("{phone_name} connected (audio: {codec:?}, {channels} ch{via}). Phone says the last link ended: {}", if prev.is_empty() { "-" } else { &prev });
        crate::store::connection_log(&line);
        self.ui.log(&line);

        let stop = Arc::new(AtomicBool::new(false));
        let audio = {
            let input = AudioInput {
                source,
                sid,
                cipher: AudioCipher::new(&keys.audio),
                codec,
                channels,
                sinks: vec![self.playback.clone(), self.monitor.clone()],
                stats: self.stats.clone(),
                stop: stop.clone(),
                noise_on: self.noise_on.clone(),
                pc_gain: self.store.pc_gain_flag(),
                fx: self.store.fx_handle(),
                store: self.store.clone(),
                controller: self.controller.clone(),
            };
            thread::spawn(move || receive_audio(input))
        };

        let (set_tx, set_rx) = mpsc::channel::<Value>();
        let number = self.controller.begin_session(&conn);
        // The numbers on screen are about this connection, not the ones before it.
        for counter in [&self.stats.packets, &self.stats.lost, &self.stats.rejected, &self.stats.jitter_ms10] {
            counter.store(0, Ordering::Relaxed);
        }
        // What was changed on the PC while no phone was here goes to this one first.
        if let Some(fields) = self.store.take_queued_send() {
            let _ = set_tx.send(fields);
        }
        *self.controller.sender.lock().unwrap() = Some(set_tx);
        *self.controller.phone_name.lock().unwrap() = phone_name.clone();
        *self.controller.phone_id.lock().unwrap() = phone_id.to_string();
        self.store.rename_phone(phone_id, &phone_name);
        self.controller.link_changed(true, false);

        // A reader thread keeps reading frames so the loop below can also send.
        let (event_tx, event_rx) = mpsc::channel::<Option<Value>>();
        let mut reader = conn.try_clone()?;
        let _ = reader.set_read_timeout(None);
        thread::spawn(move || loop {
            let next = read_mixed(&mut reader).and_then(|(audio, body)| {
                if audio {
                    // A full queue drops the packet, as a network would.
                    if let Some(tx) = &audio_tx {
                        let _ = tx.try_send(body);
                    }
                    return Ok(None);
                }
                Ok(Some(serde_json::from_slice::<Value>(&open.open(&body)?)?))
            });
            match next {
                Ok(None) => {}
                Ok(Some(v)) => {
                    if event_tx.send(Some(v)).is_err() {
                        break;
                    }
                }
                Err(_) => {
                    let _ = event_tx.send(None);
                    break;
                }
            }
        });

        let result = self.control_loop(&mut conn, &mut seal, &event_rx, &set_rx);

        stop.store(true, Ordering::Relaxed);
        if !self.controller.is_current(number) {
            // A newer connection from the phone took over while this one was still open: it has
            // nothing to clean up, and must not take the phone away from the new one.
            let _ = conn.shutdown(std::net::Shutdown::Both);
            let _ = audio.join();
            let line = format!("{phone_name}: an older connection ended (a newer one took over).");
            crate::store::connection_log(&line);
            self.ui.log(&line);
            return Ok(());
        }
        // After a goodbye for good (or from the PC's own Disconnect) the phone is gone at once; after
        // a restart request or a link that just broke it may be right back.
        let quick = matches!(result, Ok(true)) || result.is_err();
        let last_state = std::mem::replace(&mut *self.controller.state.lock().unwrap(), Value::Null);
        if quick {
            *self.controller.held.lock().unwrap() = Some((Instant::now(), last_state));
        }
        *self.controller.sender.lock().unwrap() = None;
        *self.controller.live_conn.lock().unwrap() = None;
        self.controller.link_changed(false, quick);
        let _ = conn.shutdown(std::net::Shutdown::Both);
        let _ = audio.join();
        self.playback.clear();
        self.monitor.clear();
        self.noise_on.store(false, Ordering::Relaxed);
        let line = match &result {
            Ok(true) => format!("{phone_name} restarted the link (audio format change)."),
            Ok(false) => format!("{phone_name} disconnected (it said goodbye or closed)."),
            Err(e) => format!("{phone_name} disconnected: {e:#}"),
        };
        crate::store::connection_log(&line);
        self.ui.log(&line);
        result.map(|_| ())
    }

    fn control_loop(
        &self,
        conn: &mut TcpStream,
        seal: &mut Sealer,
        events: &Receiver<Option<Value>>,
        sets: &Receiver<Value>,
    ) -> Result<bool> {
        let mut last_heard = Instant::now();
        // The treatment as the phone last heard it (it hears it again when it changes, from either side).
        let mut told_fx = Value::Null;
        // The phone has said it keeps the settings of the treatment (new phones do, in `fx_all` or `fx_get`).
        let mut phone_fx = false;
        // The phone keeps a copy of the settings the person saved: the first time in a link it says what it
        // has (a PC that lost its own takes them back); after that the PC's are sent whenever they change.
        let mut presets_since: Option<Instant> = None;
        let mut presets_synced = false;
        let mut told_saved = Value::Null;
        let mut link_told = Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now);
        let mut told_at = Instant::now().checked_sub(Duration::from_secs(1)).unwrap_or_else(Instant::now);
        loop {
            // How the link is doing, for the phone to show (about once a second).
            if link_told.elapsed() >= Duration::from_secs(1) {
                link_told = Instant::now();
                let st = &self.stats;
                write_json(
                    conn,
                    Some(seal),
                    &json!({
                        "t": "link",
                        "delay_ms": self.playback.target_ms(),
                        "lost": st.lost.load(Ordering::Relaxed),
                        "jitter": st.jitter_ms10.load(Ordering::Relaxed) as f64 / 10.0,
                    }),
                )?;
            }
            if phone_fx && told_at.elapsed() >= Duration::from_millis(120) {
                told_at = Instant::now();
                let now = crate::phonefx::view(&self.store.fx_handle().read().unwrap());
                if now != told_fx {
                    let mut msg = now.clone();
                    msg["t"] = json!("fx");
                    write_json(conn, Some(seal), &msg)?;
                    told_fx = now;
                }
            }
            if phone_fx {
                let since = *presets_since.get_or_insert_with(Instant::now);
                // A phone that does not know this message never answers: after a moment the PC goes on alone.
                if !presets_synced && since.elapsed() > Duration::from_secs(2) {
                    presets_synced = true;
                }
                if presets_synced {
                    let now = serde_json::to_value(&self.store.fx_handle().read().unwrap().saved).unwrap_or(Value::Null);
                    if now != told_saved {
                        write_json(conn, Some(seal), &json!({"t":"fx_presets","saved":crate::phonefx::compact(now.clone())}))?;
                        told_saved = now;
                    }
                }
            }
            while let Ok(fields) = sets.try_recv() {
                if fields.get("bye").is_some() {
                    write_json(conn, Some(seal), &json!({"t":"bye","why":"user"}))?;
                    return Ok(false);
                }
                let mut msg = fields;
                msg["t"] = json!("set");
                write_json(conn, Some(seal), &msg)?;
            }
            match events.recv_timeout(Duration::from_millis(20)) {
                Ok(Some(msg)) => {
                    last_heard = Instant::now();
                    match msg["t"].as_str() {
                        Some("state") => {
                            self.noise_on.store(msg["noise"].as_bool().unwrap_or(false), Ordering::Relaxed);
                            self.store.see_send_state(&msg);
                            self.controller.new_state(msg);
                        }
                        Some("fx_all") => {
                            phone_fx = true;
                            let _ = self.store.edit_fx(|fx| crate::phonefx::apply_all(fx, &msg));
                        }
                        Some("fx_get") => phone_fx = true,
                        Some("fx_presets") => {
                            phone_fx = true;
                            if !presets_synced {
                                presets_synced = true;
                                let theirs = msg["saved"].clone();
                                let _ = self.store.edit_fx(|fx| {
                                    crate::phonefx::adopt_saved(fx, &theirs);
                                });
                            }
                        }
                        Some("fx_set") => {
                            phone_fx = true;
                            if let Some(change) = crate::phonefx::change(&msg) {
                                let _ = self.store.change_fx(change);
                            } else if let Some((part, i, name)) = crate::phonefx::rename(&msg) {
                                let _ = self.store.edit_fx(|fx| fx.saved.rename(part, i, &name));
                            }
                        }
                        Some("ping") => write_json(conn, Some(seal), &json!({"t":"pong"}))?,
                        // The phone only sets the audio up again: it comes right back.
                        Some("bye") => {
                            let why = msg["why"].as_str().unwrap_or("-");
                            crate::store::connection_log(&format!("The phone said goodbye (why: {why})."));
                            return Ok(why == "restart");
                        }
                        _ => {}
                    }
                }
                Ok(None) => bail!("the phone's connection closed without a goodbye"),
                Err(RecvTimeoutError::Timeout) => {
                    if last_heard.elapsed() > Duration::from_secs(25) {
                        bail!("no message from the phone for 25 seconds");
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(false),
            }
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Codec {
    Opus,
    Pcm16,
}

/// Where the audio packets arrive from.
enum AudioSource {
    Udp(UdpSocket),
    /// Taken off the control stream by its reader.
    Stream(Receiver<Vec<u8>>),
}

impl AudioSource {
    /// The next packet, copied into `buf`; `None` when none came for a moment.
    fn next(&self, buf: &mut [u8]) -> Option<usize> {
        match self {
            AudioSource::Udp(udp) => udp.recv_from(buf).ok().map(|(n, _)| n),
            AudioSource::Stream(rx) => match rx.recv_timeout(Duration::from_millis(250)) {
                Ok(packet) if packet.len() <= buf.len() => {
                    buf[..packet.len()].copy_from_slice(&packet);
                    Some(packet.len())
                }
                Ok(_) => None,
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => {
                    thread::sleep(Duration::from_millis(50));
                    None
                }
            },
        }
    }
}

struct AudioInput {
    source: AudioSource,
    sid: u32,
    cipher: AudioCipher,
    codec: Codec,
    channels: usize,
    sinks: Vec<Arc<Playback>>,
    stats: Arc<Stats>,
    stop: Arc<AtomicBool>,
    noise_on: Arc<AtomicBool>,
    /// Automatic gain done here (for a phone that has none).
    pc_gain: Arc<AtomicBool>,
    /// The audio treatment the person chose.
    fx: Arc<std::sync::RwLock<crate::fx::Fx>>,
    store: Arc<Store>,
    controller: Arc<Controller>,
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

fn receive_audio(input: AudioInput) {
    let AudioInput { source, sid, cipher, codec, channels, sinks, stats, stop, noise_on, pc_gain, fx, store, controller } = input;
    let mut boosted: Vec<f32> = Vec::new();
    let mut decoder = match codec {
        Codec::Opus => Decoder::new(
            SampleRate::Hz48000,
            if channels == 2 { Channels::Stereo } else { Channels::Mono },
        )
        .ok(),
        Codec::Pcm16 => None,
    };
    let mut buf = [0u8; 2048];
    let mut next: Option<u64> = None;
    let mut pcm = [0f32; FRAME * 2];
    let mut denoiser = Denoiser::default();
    let mut denoising = false;
    let mut agc = crate::agc::Agc::default();
    let mut leveled: Vec<f32> = Vec::new();
    let mut leveling = false;
    let mut chain = crate::fx::Chain::default();
    let mut analyzer = crate::spectrum::Analyzer::default();
    let mut mono: Vec<f32> = Vec::new();
    let mut chain_set = crate::fx::Fx::default();
    let mut treated: Vec<f32> = Vec::new();
    // The delay follows the network: 4x the jitter plus one packet, rising fast and falling slowly.
    let mut last_arrival: Option<Instant> = None;
    let mut last_frames = FRAME;
    let mut jitter = 0f32;
    // Audio carried by the current burst of packets so far.
    let mut carried_ms = 20f32;
    let mut target = 40f32;

    let push = |samples: &[f32]| {
        for sink in &sinks {
            sink.push(samples, channels);
        }
    };

    while !stop.load(Ordering::Relaxed) {
        let Some(n) = source.next(&mut buf) else { continue };
        let packet = &buf[..n];
        let arrived = Instant::now();
        let Some((packet_sid, counter)) = parse_audio_header(packet) else {
            stats.rejected.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        if packet_sid != sid || next.is_some_and(|expected| counter < expected) {
            stats.rejected.fetch_add(1, Ordering::Relaxed);
            continue;
        }
        let Ok(payload) = cipher.open(sid, counter, &packet[..AUDIO_HEADER_LEN], &packet[AUDIO_HEADER_LEN..]) else {
            stats.rejected.fetch_add(1, Ordering::Relaxed);
            continue;
        };

        // A gap: count it and cover one packet. Opus guesses from what came before;
        // raw audio just gets silence of the same length.
        if let Some(expected) = next {
            if counter > expected {
                stats.lost.fetch_add(counter - expected, Ordering::Relaxed);
                let concealed = decoder.as_mut().and_then(|dec| {
                    let out = MutSignals::try_from(&mut pcm[..FRAME * channels]).ok()?;
                    dec.decode_float(None, out, false).ok()
                });
                let frames = concealed.unwrap_or(last_frames);
                if concealed.is_none() {
                    pcm[..frames * channels].fill(0.0);
                }
                push(&pcm[..frames * channels]);
            }
        }
        next = Some(counter + 1);

        let decoded = match codec {
            Codec::Opus => decoder.as_mut().and_then(|d| {
                let input = Packet::try_from(&payload[..]).ok()?;
                let out = MutSignals::try_from(&mut pcm[..FRAME * channels]).ok()?;
                d.decode_float(Some(input), out, false).ok()
            }),
            // Raw audio comes in short packets (interleaved when stereo).
            Codec::Pcm16
                if !payload.is_empty()
                    && payload.len() % (2 * channels) == 0
                    && payload.len() <= FRAME * 2 * channels =>
            {
                for (slot, bytes) in pcm.iter_mut().zip(payload.chunks_exact(2)) {
                    *slot = i16::from_le_bytes([bytes[0], bytes[1]]) as f32 / 32768.0;
                }
                Some(payload.len() / (2 * channels))
            }
            Codec::Pcm16 => None,
        };
        let Some(frames) = decoded else { continue };

        // Packets that arrive together (a sender that sends two back to back) are one burst. The
        // jitter is how far the time between bursts is from the audio the last burst carried.
        let ms = frames as f32 / 48.0;
        match last_arrival {
            Some(previous) => {
                let gap_ms = arrived.duration_since(previous).as_secs_f32() * 1000.0;
                if gap_ms > 500.0 {
                    // The phone stopped sending for a while (it releases the microphone when it is
                    // muted for long) and started again: not network jitter.
                    carried_ms = ms;
                } else if gap_ms >= 3.0 {
                    jitter += ((gap_ms - carried_ms).abs() - jitter) / 16.0;
                    let wanted = (carried_ms + 4.0 * jitter).clamp(20.0, 150.0);
                    target = if wanted > target { wanted } else { target * 0.995 + wanted * 0.005 };
                    for sink in &sinks {
                        sink.set_target_ms(target.round() as usize);
                    }
                    stats.jitter_ms10.store((jitter * 10.0) as u64, Ordering::Relaxed);
                    carried_ms = ms;
                } else {
                    carried_ms += ms;
                }
            }
            None => carried_ms = ms,
        }
        last_arrival = Some(arrived);
        last_frames = frames;

        let samples = &pcm[..frames * channels];
        // New treatment settings, when there are some.
        {
            let wanted = fx.read().unwrap();
            if *wanted != chain_set {
                chain_set = wanted.clone();
                chain.configure(&chain_set);
                denoiser.set_strength(chain_set.strength);
                denoiser.set_deep(chain_set.deep);
            }
        }
        let mut cleaned: Option<Vec<f32>> = None;
        if noise_on.load(Ordering::Relaxed) {
            denoising = true;
            cleaned = Some(denoiser.process(samples, channels));
        } else if denoising {
            denoiser.reset();
            denoising = false;
        }
        let mut out: &[f32] = cleaned.as_deref().unwrap_or(samples);
        let peak = out.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        stats.fx_in_peak.store(peak.to_bits(), Ordering::Relaxed);
        // The spectrum, while the window shows it or the person's voice is being measured.
        let calibrating = stats.calib_ms.load(Ordering::Relaxed);
        let shown = clock_ms().saturating_sub(stats.analyzer_seen_ms.load(Ordering::Relaxed)) < 800;
        if shown || calibrating > 0 {
            mono.clear();
            mono.extend(out.chunks(channels).map(|f| f.iter().sum::<f32>() / channels as f32));
            analyzer.push(&mono, calibrating > 0 && peak > 0.01);
            if shown {
                *stats.spectrum.lock().unwrap() = analyzer.bytes();
            }
            if calibrating > 0 {
                let left = calibrating.saturating_sub(ms.round() as u32);
                stats.calib_ms.store(left, Ordering::Relaxed);
                if left == 0 {
                    stats.calib_result.store(if analyzer.average_db().is_some() { 1 } else { 2 }, Ordering::Relaxed);
                    if let Some(avg) = analyzer.average_db() {
                        let gains = crate::spectrum::voice_gains(&avg, crate::fx::EQ_HZ);
                        let _ = store.edit_fx(|fx| {
                            fx.bands = crate::fx::Band::standard();
                            for (b, g) in fx.bands.iter_mut().zip(gains) {
                                b.gain = g;
                            }
                            fx.eq_on = true;
                            fx.enabled = true;
                        });
                    }
                    analyzer.clear_average();
                }
            }
        }
        if chain_set.active() {
            treated.clear();
            treated.extend_from_slice(out);
            chain.process(&mut treated, channels);
            stats.gate_db.store(chain.gate_db_now().to_bits(), Ordering::Relaxed);
            out = &treated;
        }
        if pc_gain.load(Ordering::Relaxed) {
            leveling = true;
            leveled.clear();
            leveled.extend_from_slice(out);
            agc.process(&mut leveled, channels, 48_000.0);
            out = &leveled;
        } else if leveling {
            agc.reset();
            leveling = false;
        }
        // Above 100% the phone only sends the sound as it is, and the volume is added here, with a
        // limiter so loud parts bend instead of breaking up.
        let boost = controller.boost();
        if (boost - 1.0).abs() > 0.001 {
            boosted.clear();
            boosted.extend(out.iter().map(|&x| soft_limit(x * boost)));
            out = &boosted;
        }
        push(out);
        stats.packets.fetch_add(1, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod boost_tests {
    use super::soft_limit;

    #[test]
    fn the_limiter_leaves_quiet_sound_and_never_exceeds_full_scale() {
        assert_eq!(soft_limit(0.3), 0.3);
        assert_eq!(soft_limit(-0.5), -0.5);
        for k in 0..=100 {
            let x = k as f32 * 0.1;
            assert!(soft_limit(x) <= 1.0 && soft_limit(-x) >= -1.0);
            assert!(soft_limit(x) >= soft_limit((x - 0.1).max(0.0)), "it only rises");
        }
        assert!(soft_limit(3.0) > 0.99);
    }
}

#[cfg(test)]
mod grace_tests {
    use super::*;

    #[test]
    fn a_phone_that_just_dropped_still_shows_as_connected_for_a_moment() {
        let c = Controller::default();
        assert!(c.shown().is_none());
        *c.held.lock().unwrap() = Some((Instant::now(), json!({"volume": 1.0})));
        assert_eq!(c.shown().unwrap()["volume"], 1.0);
        *c.held.lock().unwrap() = Some((Instant::now() - GRACE - Duration::from_millis(50), json!({})));
        assert!(c.shown().is_none());
    }

    #[test]
    fn a_phone_that_is_back_but_has_not_reported_yet_keeps_the_old_picture() {
        let c = Controller::default();
        *c.held.lock().unwrap() = Some((Instant::now(), json!({"volume": 2.0})));
        let (tx, _rx) = mpsc::channel::<Value>();
        *c.sender.lock().unwrap() = Some(tx);
        assert_eq!(c.shown().unwrap()["volume"], 2.0);
        c.new_state(json!({"volume": 1.0}));
        assert_eq!(c.shown().unwrap()["volume"], 1.0);
    }
}

#[cfg(test)]
mod door_tests {
    use super::*;

    #[test]
    fn touching_the_door_and_leaving_is_not_a_connection() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        // A phone that only checks the PC is there.
        drop(TcpStream::connect(address).unwrap());
        let (quiet, _) = listener.accept().unwrap();
        assert!(closed_at_once(&quiet));
        // One that goes on to say something is a connection (even when it is slow to speak).
        let mut talker = TcpStream::connect(address).unwrap();
        let (busy, _) = listener.accept().unwrap();
        assert!(!closed_at_once(&busy), "silent for a moment is not closed");
        use std::io::Write;
        talker.write_all(b"x").unwrap();
        assert!(!closed_at_once(&busy));
    }
}

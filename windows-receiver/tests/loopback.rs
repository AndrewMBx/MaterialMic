//! A fake phone talks to the real server over loopback: pairing, session, audio, control.

use audiopus::coder::Encoder;
use audiopus::{Application, Channels, SampleRate};
use materialmic::crypto::{self, AudioCipher, Sealer};
use materialmic::playback::{Playback, FRAME};
use materialmic::server::{Controller, Server, Stats, Ui};
use materialmic::store::Store;
use materialmic::util::{b64, hex, unb64};
use materialmic::wire::{audio_header, read_json, write_json};
use p256::ecdh::EphemeralSecret;
use p256::{EncodedPoint, PublicKey};
use rand::{rngs::OsRng, RngCore};
use serde_json::{json, Value};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::time::{Duration, Instant};

struct AutoUi(bool);
impl Ui for AutoUi {
    fn confirm_pairing(&self, _: &str, _: &str) -> bool {
        self.0
    }
    fn log(&self, _: &str) {}
}

struct Rig {
    port: u16,
    server: Arc<Server>,
}

fn start(accept: bool) -> Rig {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = Arc::new(Server {
        store: Arc::new(Store::open(None).unwrap()),
        ui: Arc::new(AutoUi(accept)),
        playback: Arc::new(Playback::default()),
        monitor: Arc::new(Playback::default()),
        noise_on: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        controller: Arc::new(Controller::default()),
        stats: Arc::new(Stats::default()),
        name: "TEST-PC".into(),
    });
    let s = server.clone();
    std::thread::spawn(move || {
        let _ = s.serve(listener);
    });
    Rig { port, server }
}

struct Phone {
    id: String,
    key: [u8; 32],
}

/// The phone side of pairing; returns the key and the code the phone would show.
fn pair(port: u16, phone_confirms: bool) -> Option<(Phone, String)> {
    pair_as(port, None, phone_confirms)
}

fn pair_as(port: u16, phone_id: Option<&str>, phone_confirms: bool) -> Option<(Phone, String)> {
    let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut id_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut id_bytes);
    let id = phone_id.map(str::to_string).unwrap_or_else(|| hex(&id_bytes));
    let secret = EphemeralSecret::random(&mut OsRng);
    let pk_a = EncodedPoint::from(secret.public_key()).as_bytes().to_vec();
    let mut n_a = [0u8; 16];
    OsRng.fill_bytes(&mut n_a);

    write_json(
        &mut conn,
        None,
        &json!({"t":"pair1","v":1,"id":id,"name":"Fake phone","commit":b64(&crypto::commitment(&pk_a, &n_a))}),
    )
    .unwrap();
    let pair2 = read_json(&mut conn, None).unwrap();
    let pk_b = unb64(pair2["pk"].as_str().unwrap()).unwrap();
    let n_b = unb64(pair2["n"].as_str().unwrap()).unwrap();
    write_json(&mut conn, None, &json!({"t":"pair3","pk":b64(&pk_a),"n":b64(&n_a)})).unwrap();

    let z = secret.diffie_hellman(&PublicKey::from_sec1_bytes(&pk_b).unwrap());
    let (key, code) = crypto::pairing_secrets(z.raw_secret_bytes(), &pk_a, &pk_b, &n_a, &n_b);

    let pc_answer = read_json(&mut conn, None).unwrap();
    write_json(&mut conn, None, &json!({"t": if phone_confirms { "pair_ok" } else { "pair_no" }})).unwrap();
    if pc_answer["t"] == "pair_ok" && phone_confirms {
        std::thread::sleep(Duration::from_millis(200));
        Some((Phone { id, key }, code))
    } else {
        None
    }
}

/// The phone side of pairing by QR code. `proof_token` is the secret the phone claims to have read.
/// Returns what the PC answered first (`pairq_wait` or an error) and, if paired, the phone.
fn pair_qr(port: u16, offer: &materialmic::qrpair::Offer, proof_token: [u8; 16]) -> (Value, Option<Phone>) {
    let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut id_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut id_bytes);
    let id = hex(&id_bytes);
    let secret = EphemeralSecret::random(&mut OsRng);
    let pk_a = EncodedPoint::from(secret.public_key()).as_bytes().to_vec();
    let mut n_a = [0u8; 16];
    OsRng.fill_bytes(&mut n_a);
    let mac = materialmic::qrpair::request_mac(&proof_token, &pk_a, &n_a);
    write_json(&mut conn, None, &json!({"t":"pairq","v":1,"id":id,"name":"Fake phone","pk":b64(&pk_a),"n":b64(&n_a),"mac":b64(&mac)})).unwrap();
    let first = read_json(&mut conn, None).unwrap();
    if first["t"] != "pairq_wait" {
        return (first, None);
    }
    let second = read_json(&mut conn, None).unwrap();
    if second["t"] != "pairq2" {
        return (second, None);
    }
    let pk_b = unb64(second["pk"].as_str().unwrap()).unwrap();
    let n_b = unb64(second["n"].as_str().unwrap()).unwrap();
    // The key must be the one the code was made for.
    assert_eq!(materialmic::qrpair::fingerprint(&pk_b), offer.fp, "the PC's key is the one in the code");
    let z = secret.diffie_hellman(&PublicKey::from_sec1_bytes(&pk_b).unwrap());
    let (key, transcript) = materialmic::qrpair::pairing_key(z.raw_secret_bytes(), &pk_a, &pk_b, &n_a, &n_b, &proof_token);
    let proof = unb64(second["mac"].as_str().unwrap()).unwrap();
    assert_eq!(proof, materialmic::qrpair::reply_mac(&key, &transcript), "the PC proves it has the key");
    write_json(&mut conn, None, &json!({"t":"pair_ok"})).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    (first, Some(Phone { id, key }))
}

fn new_offer(rig: &Rig) -> materialmic::qrpair::Offer {
    let session = materialmic::qrpair::QrSession::new();
    let offer = materialmic::qrpair::Offer::new(&session, &rig.server.store.pc_id(), "TEST-PC", rig.port, vec![]);
    *rig.server.store.qr.lock().unwrap() = Some(session);
    offer
}

#[test]
fn a_phone_picked_on_the_pc_pairs_without_the_pc_asking_again_and_only_once() {
    // The PC's dialog would say no to everyone.
    let rig = start(false);
    assert!(pair(rig.port, true).is_none(), "not picked: the PC asks, and here says no");
    let id = "00112233445566778899aabbccddeeff";
    rig.server.store.invite(id);
    let (phone, _) = pair_as(rig.port, Some(id), true).expect("picked on the PC: no question");
    assert_eq!(rig.server.store.key_for(&phone.id), Some(phone.key));
    assert!(!rig.server.store.take_invite(id), "a pick is used once");
    // Someone else cannot ride on the pick.
    rig.server.store.invite(id);
    assert!(pair(rig.port, true).is_none());
}

#[test]
fn pairing_by_qr_code_needs_no_numbers_and_works_once() {
    let rig = start(true);
    let offer = new_offer(&rig);
    let (first, phone) = pair_qr(rig.port, &offer, offer.token);
    assert_eq!(first["t"], "pairq_wait");
    let phone = phone.expect("paired");
    assert_eq!(rig.server.store.key_for(&phone.id), Some(phone.key));
    // The code worked once: it is gone.
    assert!(rig.server.store.qr.lock().unwrap().is_none());
    let (again, none) = pair_qr(rig.port, &offer, offer.token);
    assert_eq!(again["code"], "qr_none");
    assert!(none.is_none());
}

#[test]
fn pairing_by_qr_code_refuses_a_phone_that_did_not_see_the_code() {
    let rig = start(true);
    let offer = new_offer(&rig);
    // Someone on the network who only guesses: wrong proofs are refused, and too many end the code.
    for _ in 0..4 {
        let (answer, none) = pair_qr(rig.port, &offer, [9u8; 16]);
        assert_eq!(answer["code"], "qr_wrong");
        assert!(none.is_none());
    }
    let (answer, _) = pair_qr(rig.port, &offer, [9u8; 16]);
    assert_eq!(answer["code"], "qr_expired");
    // The real phone arrives late: the code is gone.
    let (answer, none) = pair_qr(rig.port, &offer, offer.token);
    assert_eq!(answer["code"], "qr_none");
    assert!(none.is_none());
}

#[test]
fn pairing_by_qr_code_asks_nothing_on_the_pc_because_the_code_was_the_yes() {
    // The PC's dialog would say no to everyone, and is never asked.
    let rig = start(false);
    let offer = new_offer(&rig);
    let (_, phone) = pair_qr(rig.port, &offer, offer.token);
    assert!(phone.is_some(), "the code was the yes");
}

struct Session {
    conn: TcpStream,
    seal: Sealer,
    open: Sealer,
    audio_key: [u8; 32],
    udp_port: u16,
    sid: u32,
}

fn connect(port: u16, phone: &Phone, codec: &str) -> Session {
    let mut conn = TcpStream::connect(("127.0.0.1", port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut n_a = [0u8; 16];
    OsRng.fill_bytes(&mut n_a);
    write_json(&mut conn, None, &json!({"t":"hello","v":1,"id":phone.id,"n":b64(&n_a)})).unwrap();
    let welcome = read_json(&mut conn, None).unwrap();
    assert_eq!(welcome["t"], "welcome");
    let n_b = unb64(welcome["n"].as_str().unwrap()).unwrap();
    let keys = crypto::session_keys(&phone.key, &n_a, &n_b);
    let mut seal = Sealer::new(&keys.phone_to_pc);
    let mut open = Sealer::new(&keys.pc_to_phone);
    write_json(&mut conn, Some(&mut seal), &json!({"t":"stream","codec":codec,"rate":48000,"frame_ms":20})).unwrap();
    let ready = read_json(&mut conn, Some(&mut open)).unwrap();
    assert_eq!(ready["t"], "ready");
    Session {
        conn,
        seal,
        open,
        audio_key: keys.audio,
        udp_port: ready["udp"].as_u64().unwrap() as u16,
        sid: ready["sid"].as_u64().unwrap() as u32,
    }
}

fn send_packet(udp: &UdpSocket, s: &Session, counter: u64, payload: &[u8]) {
    let header = audio_header(s.sid, counter);
    let body = AudioCipher::new(&s.audio_key).seal(s.sid, counter, &header, payload).unwrap();
    let mut packet = header.to_vec();
    packet.extend(body);
    udp.send_to(&packet, ("127.0.0.1", s.udp_port)).unwrap();
}

fn sine(frame: usize) -> [f32; FRAME] {
    let mut out = [0f32; FRAME];
    for (i, slot) in out.iter_mut().enumerate() {
        let t = (frame * FRAME + i) as f32 / 48_000.0;
        *slot = (t * 440.0 * std::f32::consts::TAU).sin() * 0.5;
    }
    out
}

/// The next message from the PC that is not one it sends on its own (`fx`, `link`).
fn read_next(conn: &mut TcpStream, open: &mut Sealer) -> anyhow::Result<Value> {
    loop {
        let m: Value = read_json(conn, Some(open))?;
        if m["t"] != "fx" && m["t"] != "link" {
            return Ok(m);
        }
    }
}

fn wait_until(mut condition: impl FnMut() -> bool) -> bool {
    for _ in 0..100 {
        if condition() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn pairing_codes_match_and_key_is_stored() {
    let rig = start(true);
    let (phone, _code) = pair(rig.port, true).expect("paired");
    assert!(wait_until(|| rig.server.store.key_for(&phone.id) == Some(phone.key)));
}

#[test]
fn pairing_refused_by_the_pc_stores_nothing() {
    let rig = start(false);
    assert!(pair(rig.port, true).is_none());
    assert!(rig.server.store.key_for("anything").is_none());
}

#[test]
fn unknown_phone_is_rejected() {
    let rig = start(true);
    let mut conn = TcpStream::connect(("127.0.0.1", rig.port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    write_json(&mut conn, None, &json!({"t":"hello","v":1,"id":"00".repeat(16),"n":b64(&[1u8; 16])})).unwrap();
    let answer = read_json(&mut conn, None).unwrap();
    assert_eq!(answer["code"], "unknown_device");
}

#[test]
fn opus_audio_reaches_playback_and_control_works() {
    let rig = start(true);
    let (phone, _) = pair(rig.port, true).unwrap();
    assert!(wait_until(|| rig.server.store.key_for(&phone.id).is_some()));
    let mut session = connect(rig.port, &phone, "opus");

    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut encoder = Encoder::new(SampleRate::Hz48000, Channels::Mono, Application::Voip).unwrap();
    let mut packet = [0u8; 1500];
    for n in 0..10u64 {
        let pcm = sine(n as usize);
        let len = encoder.encode_float(&pcm[..], &mut packet[..]).unwrap();
        send_packet(&udp, &session, n, &packet[..len]);
    }
    assert!(wait_until(|| rig.server.stats.packets.load(std::sync::atomic::Ordering::Relaxed) == 10));
    // (The audio is decoded and queued a moment after it is counted, so keep listening.)
    let deadline = Instant::now() + Duration::from_secs(3);
    let mut loud = false;
    while !loud && Instant::now() < deadline {
        let mut out = vec![0f32; FRAME * 8];
        rig.server.playback.pull(&mut out);
        loud = out.iter().any(|s| s.abs() > 0.1);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(loud, "decoded audio should not be silent");

    // A packet with a wrong counter in the header is rejected.
    let header = audio_header(session.sid, 11);
    let body = AudioCipher::new(&session.audio_key).seal(session.sid, 12, &header, b"x").unwrap();
    let mut forged = header.to_vec();
    forged.extend(body);
    udp.send_to(&forged, ("127.0.0.1", session.udp_port)).unwrap();
    assert!(wait_until(|| rig.server.stats.rejected.load(std::sync::atomic::Ordering::Relaxed) >= 1));

    // The phone reports its state; the PC asks for a change and the phone receives it.
    write_json(
        &mut session.conn,
        Some(&mut session.seal),
        &json!({"t":"state","muted":false,"volume":1.0,"echo":true,"noise":true,"gain":false}),
    )
    .unwrap();
    assert!(wait_until(|| rig.server.controller.state()["volume"] == 1.0));
    assert!(rig.server.controller.set(json!({"muted": true})));
    let set: Value = read_next(&mut session.conn, &mut session.open).unwrap();
    assert_eq!(set["t"], "set");
    assert_eq!(set["muted"], true);

    write_json(&mut session.conn, Some(&mut session.seal), &json!({"t":"ping"})).unwrap();
    let pong = read_next(&mut session.conn, &mut session.open).unwrap();
    assert_eq!(pong["t"], "pong");
}

#[test]
fn the_phone_sees_and_changes_the_audio_treatment() {
    let rig = start(true);
    let (phone, _) = pair(rig.port, true).unwrap();
    assert!(wait_until(|| rig.server.store.key_for(&phone.id).is_some()));
    let mut session = connect(rig.port, &phone, "pcm16");
    // The phone asks, and the PC tells what is set.
    write_json(&mut session.conn, Some(&mut session.seal), &json!({"t":"fx_get"})).unwrap();
    session.conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let first: Value = loop {
        let m: Value = read_json(&mut session.conn, Some(&mut session.open)).unwrap();
        if m["t"] == "link" {
            assert!(m["delay_ms"].is_number() && m["lost"].is_number());
            continue;
        }
        break m;
    };
    assert_eq!(first["t"], "fx");
    assert_eq!(first["on"], true);
    // A change from the phone is applied (kept in range) and reported back.
    write_json(
        &mut session.conn,
        Some(&mut session.seal),
        &json!({"t":"fx_set","k":"strength","v":0.25}),
    )
    .unwrap();
    write_json(&mut session.conn, Some(&mut session.seal), &json!({"t":"fx_set","k":"hp_hz","v":5000})).unwrap();
    assert!(wait_until(|| {
        let fx = rig.server.store.fx_handle();
        let fx = fx.read().unwrap();
        fx.strength == 0.25 && fx.high_pass_hz == 300.0
    }));
    let told: Value = loop {
        let m: Value = read_json(&mut session.conn, Some(&mut session.open)).unwrap();
        if m["t"] == "fx" && m["strength"] == 0.25 && m["hp_hz"] == 300.0 {
            break m;
        }
    };
    assert_eq!(told["voice"], -1);
    // The phone's whole set of settings is applied too.
    write_json(
        &mut session.conn,
        Some(&mut session.seal),
        &json!({"t":"fx_all","on":true,"strength":0.8,"hp":true,"hp_hz":110,"eq_on":true,"eq":[1,0,0,0,-2],"gate":true,"gate_auto":true,"gate_margin":12,"comp":true,"comp_amt":0.5}),
    )
    .unwrap();
    assert!(wait_until(|| {
        let fx = rig.server.store.fx_handle();
        let fx = fx.read().unwrap();
        fx.strength == 0.8 && fx.high_pass && fx.high_pass_hz == 110.0 && fx.gate_auto && fx.bands[4].gain == -2.0
    }));
}

#[test]
fn pcm_fallback_and_lost_packet_are_handled() {
    let rig = start(true);
    let (phone, _) = pair(rig.port, true).unwrap();
    assert!(wait_until(|| rig.server.store.key_for(&phone.id).is_some()));
    let session = connect(rig.port, &phone, "pcm16");
    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let pcm: Vec<u8> = (0..FRAME).flat_map(|i| ((i as i16) * 10).to_le_bytes()).collect();
    send_packet(&udp, &session, 0, &pcm);
    send_packet(&udp, &session, 2, &pcm); // counter 1 is "lost"
    assert!(wait_until(|| rig.server.stats.packets.load(std::sync::atomic::Ordering::Relaxed) == 2));
    assert_eq!(rig.server.stats.lost.load(std::sync::atomic::Ordering::Relaxed), 1);

    // Raw audio also comes as 10 ms packets (480 samples).
    send_packet(&udp, &session, 3, &pcm[..FRAME]);
    assert!(wait_until(|| rig.server.stats.packets.load(std::sync::atomic::Ordering::Relaxed) == 3));
}

/// Prints fixed values for the Android unit test. Run: cargo test vectors -- --nocapture
#[test]
fn vectors() {
    use p256::SecretKey;
    let sk_a = SecretKey::from_slice(&[0x11; 32]).unwrap();
    let sk_b = SecretKey::from_slice(&[0x22; 32]).unwrap();
    let pk_a = EncodedPoint::from(sk_a.public_key()).as_bytes().to_vec();
    let pk_b = EncodedPoint::from(sk_b.public_key()).as_bytes().to_vec();
    let z = p256::ecdh::diffie_hellman(sk_a.to_nonzero_scalar(), sk_b.public_key().as_affine());
    let n_a = [0xA1u8; 16];
    let n_b = [0xB2u8; 16];
    let (key, code) = crypto::pairing_secrets(z.raw_secret_bytes(), &pk_a, &pk_b, &n_a, &n_b);
    let keys = crypto::session_keys(&key, &n_a, &n_b);
    let mut sealer = Sealer::new(&keys.phone_to_pc);
    let first = sealer.seal(b"{\"t\":\"ping\"}").unwrap();
    let second = sealer.seal(b"{\"t\":\"ping\"}").unwrap();
    let header = audio_header(0x01020304, 7);
    let audio = AudioCipher::new(&keys.audio).seal(0x01020304, 7, &header, b"opus-bytes").unwrap();
    println!("PK_A={}\nPK_B={}", hex(&pk_a), hex(&pk_b));
    println!("Z={}", hex(z.raw_secret_bytes()));
    println!("COMMIT={}", hex(&crypto::commitment(&pk_a, &n_a)));
    println!("PAIRING_KEY={}\nSAS={}", hex(&key), code);
    println!("P2PC={}\nPC2P={}\nAUDIO={}", hex(&keys.phone_to_pc), hex(&keys.pc_to_phone), hex(&keys.audio));
    println!("SEALED1={}\nSEALED2={}", hex(&first), hex(&second));
    println!("AUDIO_PACKET_BODY={}", hex(&audio));
}

fn stereo_sine(frame: usize) -> Vec<f32> {
    // Left: 440 Hz. Right: silence. So we can tell the channels apart.
    let mut out = vec![0f32; FRAME * 2];
    for i in 0..FRAME {
        let t = (frame * FRAME + i) as f32 / 48_000.0;
        out[i * 2] = (t * 440.0 * std::f32::consts::TAU).sin() * 0.5;
    }
    out
}

#[test]
fn stereo_opus_keeps_the_channels_apart_and_reaches_the_monitor() {
    let rig = start(true);
    let (phone, _) = pair(rig.port, true).unwrap();
    assert!(wait_until(|| rig.server.store.key_for(&phone.id).is_some()));

    let mut conn = TcpStream::connect(("127.0.0.1", rig.port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut n_a = [0u8; 16];
    OsRng.fill_bytes(&mut n_a);
    write_json(&mut conn, None, &json!({"t":"hello","v":1,"id":phone.id,"n":b64(&n_a)})).unwrap();
    let welcome = read_json(&mut conn, None).unwrap();
    let keys = crypto::session_keys(&phone.key, &n_a, &unb64(welcome["n"].as_str().unwrap()).unwrap());
    let (mut seal, mut open) = (Sealer::new(&keys.phone_to_pc), Sealer::new(&keys.pc_to_phone));
    write_json(
        &mut conn,
        Some(&mut seal),
        &json!({"t":"stream","codec":"opus","channels":2,"rate":48000,"frame_ms":20}),
    )
    .unwrap();
    let ready = read_json(&mut conn, Some(&mut open)).unwrap();
    let session = Session {
        conn,
        seal,
        open,
        audio_key: keys.audio,
        udp_port: ready["udp"].as_u64().unwrap() as u16,
        sid: ready["sid"].as_u64().unwrap() as u32,
    };

    let udp = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut encoder = Encoder::new(SampleRate::Hz48000, Channels::Stereo, Application::Audio).unwrap();
    let mut packet = [0u8; 1500];
    for n in 0..10u64 {
        let len = encoder.encode_float(&stereo_sine(n as usize)[..], &mut packet[..]).unwrap();
        send_packet(&udp, &session, n, &packet[..len]);
    }
    assert!(wait_until(|| rig.server.stats.packets.load(std::sync::atomic::Ordering::Relaxed) == 10));

    // Both the main output and the monitor got the audio, with the right channel loud.
    // (The audio is decoded and queued a moment after it is counted, so keep listening.)
    for sink in [&rig.server.playback, &rig.server.monitor] {
        let (mut left, mut right) = (0f32, 0f32);
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline && left <= 0.1 {
            let mut out = vec![0f32; FRAME * 8];
            sink.pull(&mut out);
            left = out.chunks_exact(2).map(|p| p[0].abs()).fold(left, f32::max);
            right = out.chunks_exact(2).map(|p| p[1].abs()).fold(right, f32::max);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(left > 0.1, "left channel should carry the tone");
        assert!(right < 0.05, "right channel should stay quiet");
    }
}

#[test]
fn noise_suppression_quiets_noise_and_keeps_length() {
    use materialmic::denoise::Denoiser;
    let mut d = Denoiser::default();
    // Steady hiss: after some blocks the suppressor should clearly reduce it.
    let mut seed = 12345u32;
    let mut rng = move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (seed >> 8) as f32 / 8_388_608.0 - 1.0
    };
    let mut last_out = Vec::new();
    for _ in 0..60 {
        let input: Vec<f32> = (0..FRAME).map(|_| rng() * 0.05).collect();
        let out = d.process(&input, 1);
        assert_eq!(out.len(), input.len());
        last_out = out;
    }
    let rms = |v: &[f32]| (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt();
    assert!(rms(&last_out) < 0.02, "hiss should be reduced, rms {}", rms(&last_out));
}

#[test]
fn a_goodbye_for_good_removes_the_phone_at_once_but_a_plain_close_waits() {
    for (say_goodbye, expect_gone_at_once) in [(true, true), (false, false)] {
        let rig = start(true);
        let (phone, _) = pair(rig.port, true).unwrap();
        assert!(wait_until(|| rig.server.store.key_for(&phone.id).is_some()));
        let mut session = connect(rig.port, &phone, "opus");
        assert!(wait_until(|| rig.server.controller.connected()));
        if say_goodbye {
            // What the phone does: the goodbye, then the sending side shuts, a moment, then close.
            write_json(&mut session.conn, Some(&mut session.seal), &json!({"t":"bye","why":"user"})).unwrap();
            session.conn.shutdown(std::net::Shutdown::Write).unwrap();
            std::thread::sleep(Duration::from_millis(40));
        }
        drop(session);
        assert!(wait_until(|| !rig.server.controller.connected()));
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(rig.server.controller.shown().is_none(), expect_gone_at_once, "goodbye: {say_goodbye}");
    }
}

#[test]
fn a_phone_that_reconnects_is_not_removed_when_its_old_connection_ends() {
    let rig = start(true);
    let (phone, _) = pair(rig.port, true).unwrap();
    assert!(wait_until(|| rig.server.store.key_for(&phone.id).is_some()));
    // The old connection stays open and silent (the phone's side died without telling anyone).
    let mut old = connect(rig.port, &phone, "opus");
    assert!(wait_until(|| rig.server.controller.connected()));
    let new = connect(rig.port, &phone, "opus");
    // The PC cuts the old one off at once...
    old.conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    assert!(read_next(&mut old.conn, &mut old.open).is_err(), "the old connection was closed");
    // ...and the phone stays connected, now and after the old session has been cleaned up.
    std::thread::sleep(Duration::from_millis(500));
    assert!(rig.server.controller.connected());
    assert!(rig.server.controller.shown().is_some());
    drop(new);
}

#[test]
fn over_one_stream_the_audio_shares_the_control_channel() {
    use std::io::Write;
    let rig = start(true);
    let (phone, _) = pair(rig.port, true).expect("paired");
    assert!(wait_until(|| rig.server.store.key_for(&phone.id).is_some()));

    let mut conn = TcpStream::connect(("127.0.0.1", rig.port)).unwrap();
    conn.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut n_a = [0u8; 16];
    OsRng.fill_bytes(&mut n_a);
    write_json(&mut conn, None, &json!({"t":"hello","v":1,"id":phone.id,"n":b64(&n_a)})).unwrap();
    let welcome = read_json(&mut conn, None).unwrap();
    let n_b = unb64(welcome["n"].as_str().unwrap()).unwrap();
    let keys = crypto::session_keys(&phone.key, &n_a, &n_b);
    let mut seal = Sealer::new(&keys.phone_to_pc);
    let mut open = Sealer::new(&keys.pc_to_phone);
    write_json(&mut conn, Some(&mut seal), &json!({"t":"stream","codec":"pcm16","link":"bt","rate":48000,"frame_ms":10})).unwrap();
    let ready = read_json(&mut conn, Some(&mut open)).unwrap();
    assert_eq!(ready["udp"], 0);
    let sid = ready["sid"].as_u64().unwrap() as u32;

    let cipher = AudioCipher::new(&keys.audio);
    for counter in 0..5u64 {
        let header = audio_header(sid, counter);
        let mut packet = header.to_vec();
        packet.extend(cipher.seal(sid, counter, &header, &[1u8; 960]).unwrap());
        conn.write_all(&(packet.len() as u16 | materialmic::wire::AUDIO_FRAME).to_be_bytes()).unwrap();
        conn.write_all(&packet).unwrap();
    }
    assert!(wait_until(|| rig.server.stats.packets.load(std::sync::atomic::Ordering::Relaxed) == 5));
    // Control messages still work between them.
    write_json(&mut conn, Some(&mut seal), &json!({"t":"ping"})).unwrap();
    assert_eq!(read_next(&mut conn, &mut open).unwrap()["t"], "pong");
}

#[test]
fn a_phone_asking_on_the_network_learns_who_and_where_the_pc_is() {
    let rig = start(true);
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = socket.local_addr().unwrap();
    materialmic::probe::answer(rig.server.clone(), socket, rig.port);
    let phone = UdpSocket::bind("127.0.0.1:0").unwrap();
    phone.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    phone.send_to(b"something else", address).unwrap();
    phone.send_to(materialmic::probe::QUESTION, address).unwrap();
    let mut buf = [0u8; 512];
    let n = phone.recv(&mut buf).unwrap();
    let reply: Value = serde_json::from_slice(&buf[..n]).unwrap();
    assert_eq!((reply["name"].as_str(), reply["port"].as_u64()), (Some("TEST-PC"), Some(rig.port as u64)));
    assert_eq!(reply["id"], rig.server.store.pc_id());
}

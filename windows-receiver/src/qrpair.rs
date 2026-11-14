//! Pairing by QR code: the phone looks at a code on this screen instead of comparing numbers.
//! The code carries where to find the PC, a fingerprint of a key made for it and a secret that
//! works once. See `docs/PROTOCOL.md`.

use crate::crypto;
use anyhow::{bail, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use p256::ecdh::EphemeralSecret;
use p256::EncodedPoint;
use rand::{rngs::OsRng, RngCore};
use sha2::Sha256;
use std::net::Ipv4Addr;
use std::time::{Duration, Instant};

/// How long a code can be used.
pub const LIFETIME: Duration = Duration::from_secs(120);
/// Wrong answers allowed before the code is thrown away.
pub const MAX_TRIES: u8 = 5;
/// What a code's text starts with. It is a web address, so a phone's camera opens it in any case: the
/// app when it is installed (it claims this address), the download page when it is not. The offer
/// follows the `#`, so it never travels to the website. The site is in the `site` folder of the
/// repository; change the address here if it is hosted somewhere else.
pub const LINK_BASE: &str = "https://materialmic.pages.dev/p#";

/// The older, app-only form of the same link; still read, no longer drawn.
pub const SCHEME: &str = "materialmic://p/";

/// The code on screen: its key, its secret and how long it still lives.
pub struct QrSession {
    pub secret: EphemeralSecret,
    pub pk: Vec<u8>,
    pub token: [u8; 16],
    created: Instant,
    tries: u8,
}

/// What came of checking what the phone sent.
#[derive(Debug, PartialEq, Eq)]
pub enum Check {
    Ok,
    Wrong,
    /// Too many wrong answers: this code is no longer valid.
    TooMany,
}

impl Default for QrSession {
    fn default() -> Self {
        Self::new()
    }
}

impl QrSession {
    pub fn new() -> Self {
        let secret = EphemeralSecret::random(&mut OsRng);
        let pk = EncodedPoint::from(secret.public_key()).as_bytes().to_vec();
        let mut token = [0u8; 16];
        OsRng.fill_bytes(&mut token);
        Self { secret, pk, token, created: Instant::now(), tries: 0 }
    }

    pub fn expired(&self) -> bool {
        self.created.elapsed() >= LIFETIME
    }

    pub fn secs_left(&self) -> u64 {
        LIFETIME.saturating_sub(self.created.elapsed()).as_secs()
    }

    pub fn fingerprint(&self) -> [u8; 16] {
        fingerprint(&self.pk)
    }

    /// Checks the phone's proof that it saw the code (and counts a wrong one).
    pub fn check(&mut self, pk_a: &[u8], n_a: &[u8], mac: &[u8]) -> Check {
        let mut m = Hmac::<Sha256>::new_from_slice(&self.token).expect("any key length");
        m.update(b"mm1 qr1");
        m.update(pk_a);
        m.update(n_a);
        if m.verify_slice(mac).is_ok() {
            return Check::Ok;
        }
        self.tries += 1;
        if self.tries >= MAX_TRIES { Check::TooMany } else { Check::Wrong }
    }
}

/// The first 16 bytes of the key's SHA-256: enough to know the key is the one in the code.
pub fn fingerprint(pk: &[u8]) -> [u8; 16] {
    crypto::sha256(pk)[..16].try_into().unwrap()
}

/// The phone's proof that it saw the code: a MAC under the secret that was in it.
pub fn request_mac(token: &[u8], pk_a: &[u8], n_a: &[u8]) -> [u8; 32] {
    let mut m = Hmac::<Sha256>::new_from_slice(token).expect("any key length");
    m.update(b"mm1 qr1");
    m.update(pk_a);
    m.update(n_a);
    m.finalize().into_bytes().into()
}

/// The pairing key and the transcript the PC's answer is signed over.
pub fn pairing_key(z: &[u8], pk_a: &[u8], pk_b: &[u8], n_a: &[u8], n_b: &[u8], token: &[u8]) -> ([u8; 32], Vec<u8>) {
    let mut transcript = Vec::new();
    for part in [pk_a, pk_b, n_a, n_b, token] {
        transcript.extend_from_slice(part);
    }
    let key: [u8; 32] = crypto::hkdf(z, &transcript, b"mm1 pairing key qr", 32).try_into().unwrap();
    (key, transcript)
}

/// The PC's proof that it has the key the code was made for.
pub fn reply_mac(key: &[u8; 32], transcript: &[u8]) -> [u8; 32] {
    let mut m = Hmac::<Sha256>::new_from_slice(key).expect("any key length");
    m.update(b"mm1 qr2");
    m.update(transcript);
    m.finalize().into_bytes().into()
}

/// What is inside a code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub pc_id: [u8; 16],
    pub port: u16,
    pub addrs: Vec<Ipv4Addr>,
    pub fp: [u8; 16],
    pub token: [u8; 16],
    pub name: String,
}

const VERSION: u8 = 1;
const MAX_NAME: usize = 16;
const MAX_ADDRS: usize = 2;

impl Offer {
    pub fn new(session: &QrSession, pc_id_hex: &str, name: &str, port: u16, mut addrs: Vec<Ipv4Addr>) -> Self {
        addrs.truncate(MAX_ADDRS);
        let mut pc_id = [0u8; 16];
        for (i, byte) in pc_id.iter_mut().enumerate() {
            *byte = pc_id_hex.get(i * 2..i * 2 + 2).and_then(|h| u8::from_str_radix(h, 16).ok()).unwrap_or(0);
        }
        let mut end = name.len().min(MAX_NAME);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        Self { pc_id, port, addrs, fp: session.fingerprint(), token: session.token, name: name[..end].to_string() }
    }

    /// The text of the code (a link: a camera app opens Material Mic with it).
    pub fn to_link(&self) -> String {
        let mut b = vec![VERSION];
        b.extend_from_slice(&self.pc_id);
        b.extend_from_slice(&self.port.to_be_bytes());
        b.push(self.addrs.len() as u8);
        for a in &self.addrs {
            b.extend_from_slice(&a.octets());
        }
        b.extend_from_slice(&self.fp);
        b.extend_from_slice(&self.token);
        b.extend_from_slice(self.name.as_bytes());
        format!("{LINK_BASE}{}", URL_SAFE_NO_PAD.encode(b))
    }

    pub fn parse(link: &str) -> Result<Self> {
        let link = link.trim();
        let Some(data) = link.strip_prefix(LINK_BASE).or_else(|| link.strip_prefix(SCHEME)) else { bail!("not a Material Mic code") };
        let b = URL_SAFE_NO_PAD.decode(data)?;
        if b.first() != Some(&VERSION) {
            bail!("code from another version");
        }
        if b.len() < 20 {
            bail!("code too short");
        }
        let count = b[19] as usize;
        let rest = 20 + count * 4;
        if count > MAX_ADDRS || b.len() < rest + 32 {
            bail!("code is damaged");
        }
        Ok(Self {
            pc_id: b[1..17].try_into().unwrap(),
            port: u16::from_be_bytes([b[17], b[18]]),
            addrs: (0..count).map(|i| Ipv4Addr::new(b[20 + i * 4], b[21 + i * 4], b[22 + i * 4], b[23 + i * 4])).collect(),
            fp: b[rest..rest + 16].try_into().unwrap(),
            token: b[rest + 16..rest + 32].try_into().unwrap(),
            name: String::from_utf8_lossy(&b[rest + 32..]).into_owned(),
        })
    }
}

/// This computer's addresses on private networks, the likeliest first (home networks before the rest).
pub fn local_ipv4s() -> Vec<Ipv4Addr> {
    let mut found: Vec<Ipv4Addr> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|i| match i.ip() {
            std::net::IpAddr::V4(a) if !i.is_loopback() && a.is_private() => Some(a),
            _ => None,
        })
        .collect();
    found.sort_by_key(|a| match a.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        _ => 2,
    });
    found.dedup();
    found.truncate(MAX_ADDRS);
    found
}

/// The squares of the code for `text` (width and rows, true = dark), with room kept for a picture
/// in the middle (error correction Q; the picture has to stay small, see `qr.rs`).
pub fn modules(text: &str) -> Option<(usize, Vec<bool>)> {
    use qrcode::{Color, EcLevel, QrCode};
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).ok()?;
    let width = code.width();
    Some((width, code.to_colors().into_iter().map(|c| c == Color::Dark).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer() -> (QrSession, Offer) {
        let s = QrSession::new();
        let o = Offer::new(&s, "00112233445566778899aabbccddeeff", "Meu PC com um nome bem longo demais", 51234, vec!["192.168.0.5".parse().unwrap(), "10.0.0.2".parse().unwrap()]);
        (s, o)
    }

    #[test]
    fn a_link_carries_everything_and_reads_back() {
        let (s, o) = offer();
        let link = o.to_link();
        assert!(link.starts_with(LINK_BASE));
        assert_eq!(Offer::parse(&link.replace(LINK_BASE, SCHEME)).unwrap(), o, "the app-only form is still read");
        assert!(link.len() < 140, "short enough for a small code: {}", link.len());
        let back = Offer::parse(&link).unwrap();
        assert_eq!(back, o);
        assert_eq!(back.fp, s.fingerprint());
        assert_eq!(back.token, s.token);
        assert!(back.name.len() <= 16 && "Meu PC com um nome bem longo demais".starts_with(&back.name));
        assert!(Offer::parse("https://example.com").is_err());
        assert!(Offer::parse("materialmic://p/AAAA").is_err());
        assert!(Offer::parse(&format!("{LINK_BASE}{}", "!")).is_err());
    }

    #[test]
    fn names_are_cut_on_a_character() {
        let s = QrSession::new();
        let o = Offer::new(&s, "00", &"ã".repeat(20), 1, vec![]);
        assert!(o.name.chars().all(|c| c == 'ã') && o.name.len() <= 16);
        assert_eq!(Offer::parse(&o.to_link()).unwrap().name, o.name);
    }

    #[test]
    fn only_the_phone_that_saw_the_code_passes_and_too_many_wrong_tries_end_it() {
        let (mut s, o) = offer();
        let (pk_a, n_a) = ([4u8; 65], [7u8; 16]);
        let good = request_mac(&o.token, &pk_a, &n_a);
        assert_eq!(s.check(&pk_a, &n_a, &good), Check::Ok);
        let bad = request_mac(&[0u8; 16], &pk_a, &n_a);
        for _ in 0..MAX_TRIES - 1 {
            assert_eq!(s.check(&pk_a, &n_a, &bad), Check::Wrong);
        }
        assert_eq!(s.check(&pk_a, &n_a, &bad), Check::TooMany);
        // A proof for other keys does not pass either.
        assert_eq!(QrSession::new().check(&[1u8; 65], &n_a, &good), Check::Wrong);
    }

    #[test]
    fn both_sides_get_the_same_key_and_the_reply_proves_the_pc_has_it() {
        use p256::PublicKey;
        let s = QrSession::new();
        let phone = EphemeralSecret::random(&mut OsRng);
        let pk_a = EncodedPoint::from(phone.public_key()).as_bytes().to_vec();
        let (n_a, n_b) = ([1u8; 16], [2u8; 16]);
        let z_pc = s.secret.diffie_hellman(&PublicKey::from_sec1_bytes(&pk_a).unwrap());
        let z_phone = phone.diffie_hellman(&PublicKey::from_sec1_bytes(&s.pk).unwrap());
        let (k1, t1) = pairing_key(z_pc.raw_secret_bytes(), &pk_a, &s.pk, &n_a, &n_b, &s.token);
        let (k2, t2) = pairing_key(z_phone.raw_secret_bytes(), &pk_a, &s.pk, &n_a, &n_b, &s.token);
        assert_eq!((k1, &t1), (k2, &t2));
        assert_eq!(reply_mac(&k1, &t1), reply_mac(&k2, &t2));
        // Another secret in the code gives another key: someone who did not see it cannot pair.
        let (k3, _) = pairing_key(z_phone.raw_secret_bytes(), &pk_a, &s.pk, &n_a, &n_b, &[9u8; 16]);
        assert_ne!(k1, k3);
    }

    #[test]
    fn the_code_has_squares_and_a_fresh_one_lasts_two_minutes() {
        let (s, o) = offer();
        let (w, m) = modules(&o.to_link()).unwrap();
        assert_eq!(m.len(), w * w);
        assert!(w <= 65, "a small code: {w}");
        assert!(!s.expired() && s.secs_left() >= 119);
    }
}

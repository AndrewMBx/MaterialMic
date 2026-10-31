//! Key derivation and AES-256-GCM, exactly as written in docs/PROTOCOL.md.

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use anyhow::{anyhow, Result};
use hkdf::Hkdf;
use sha2::{Digest, Sha256};

pub fn sha256(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// HKDF-SHA256 with the given salt, input key material and info.
pub fn hkdf(ikm: &[u8], salt: &[u8], info: &[u8], len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    Hkdf::<Sha256>::new(Some(salt), ikm)
        .expand(info, &mut out)
        .expect("valid HKDF length");
    out
}

pub struct SessionKeys {
    pub phone_to_pc: [u8; 32],
    pub pc_to_phone: [u8; 32],
    pub audio: [u8; 32],
}

pub fn session_keys(pairing_key: &[u8], n_phone: &[u8], n_pc: &[u8]) -> SessionKeys {
    let mut salt = Vec::with_capacity(n_phone.len() + n_pc.len());
    salt.extend_from_slice(n_phone);
    salt.extend_from_slice(n_pc);
    let get = |info: &str| -> [u8; 32] {
        hkdf(pairing_key, &salt, info.as_bytes(), 32).try_into().unwrap()
    };
    SessionKeys {
        phone_to_pc: get("mm1 phone-to-pc"),
        pc_to_phone: get("mm1 pc-to-phone"),
        audio: get("mm1 audio"),
    }
}

/// Pairing key and the 6-digit code both screens show.
pub fn pairing_secrets(z: &[u8], pk_a: &[u8], pk_b: &[u8], n_a: &[u8], n_b: &[u8]) -> ([u8; 32], String) {
    let mut transcript = Vec::new();
    for part in [pk_a, pk_b, n_a, n_b] {
        transcript.extend_from_slice(part);
    }
    let key: [u8; 32] = hkdf(z, &transcript, b"mm1 pairing key", 32).try_into().unwrap();
    let sas = hkdf(z, &transcript, b"mm1 sas", 4);
    let number = u32::from_be_bytes(sas.try_into().unwrap()) % 1_000_000;
    (key, format!("{number:06}"))
}

pub fn commitment(pk: &[u8], nonce: &[u8]) -> [u8; 32] {
    let mut data = pk.to_vec();
    data.extend_from_slice(nonce);
    sha256(&data)
}

/// One direction of the control channel: a key and a counter.
pub struct Sealer {
    cipher: Aes256Gcm,
    counter: u64,
}

impl Sealer {
    pub fn new(key: &[u8; 32]) -> Self {
        Self { cipher: Aes256Gcm::new(key.into()), counter: 0 }
    }

    fn nonce(counter: u64) -> [u8; 12] {
        let mut n = [0u8; 12];
        n[4..].copy_from_slice(&counter.to_be_bytes());
        n
    }

    pub fn seal(&mut self, plain: &[u8]) -> Result<Vec<u8>> {
        let nonce = Self::nonce(self.counter);
        self.counter += 1;
        self.cipher
            .encrypt(Nonce::from_slice(&nonce), plain)
            .map_err(|_| anyhow!("encryption failed"))
    }

    pub fn open(&mut self, data: &[u8]) -> Result<Vec<u8>> {
        let nonce = Self::nonce(self.counter);
        let out = self
            .cipher
            .decrypt(Nonce::from_slice(&nonce), data)
            .map_err(|_| anyhow!("could not decrypt a control frame"))?;
        self.counter += 1;
        Ok(out)
    }
}

/// Audio packets: the nonce is sid || counter and the header is authenticated.
pub struct AudioCipher {
    cipher: Aes256Gcm,
}

impl AudioCipher {
    pub fn new(key: &[u8; 32]) -> Self {
        Self { cipher: Aes256Gcm::new(key.into()) }
    }

    fn nonce(sid: u32, counter: u64) -> [u8; 12] {
        let mut n = [0u8; 12];
        n[..4].copy_from_slice(&sid.to_be_bytes());
        n[4..].copy_from_slice(&counter.to_be_bytes());
        n
    }

    pub fn seal(&self, sid: u32, counter: u64, header: &[u8], plain: &[u8]) -> Result<Vec<u8>> {
        let nonce = Self::nonce(sid, counter);
        self.cipher
            .encrypt(Nonce::from_slice(&nonce), Payload { msg: plain, aad: header })
            .map_err(|_| anyhow!("encryption failed"))
    }

    pub fn open(&self, sid: u32, counter: u64, header: &[u8], data: &[u8]) -> Result<Vec<u8>> {
        let nonce = Self::nonce(sid, counter);
        self.cipher
            .decrypt(Nonce::from_slice(&nonce), Payload { msg: data, aad: header })
            .map_err(|_| anyhow!("bad audio packet"))
    }
}

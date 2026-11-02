//! Waking a phone from the PC. A phone that is "ready" (its app keeps a small listener running)
//! announces itself as `_materialmic-phone._tcp`; the PC finds it that way and, to connect, asks
//! it to call back. The ask is signed with a key only a paired PC has. See docs/PROTOCOL.md.

use crate::crypto;
use crate::util::{b64, unb64};
use crate::wire::{read_json, write_json};
use anyhow::{bail, Result};
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::Sha256;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::sync::atomic::{AtomicU16, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum WakeState {
    #[default]
    Idle,
    /// Asking this phone (id) to connect.
    Trying(String),
    /// The last try with this phone (id) did not work.
    Failed(String),
}

#[derive(Default)]
pub struct Wake {
    /// Phones that announced themselves: id -> address.
    nearby: Mutex<HashMap<String, SocketAddr>>,
    state: Mutex<WakeState>,
    /// The port the receiver listens on, which the phone is told to call.
    control_port: AtomicU16,
}

/// The signature a phone checks: HMAC-SHA256 with a key made from the pairing key, over the
/// phone's challenge, both ids and the port.
pub fn wake_mac(pairing_key: &[u8], challenge: &[u8], pc_id: &str, phone_id: &str, port: u16) -> Vec<u8> {
    let key = crypto::hkdf(pairing_key, b"", b"mm1 wake", 32);
    let mut mac = Hmac::<Sha256>::new_from_slice(&key).expect("any key length works");
    mac.update(challenge);
    mac.update(pc_id.as_bytes());
    mac.update(phone_id.as_bytes());
    mac.update(&port.to_be_bytes());
    mac.finalize().into_bytes().to_vec()
}

impl Wake {
    pub fn set_control_port(&self, port: u16) {
        self.control_port.store(port, Ordering::Relaxed);
    }

    pub fn nearby(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.nearby.lock().unwrap().keys().cloned().collect();
        ids.sort();
        ids
    }

    pub fn state(&self) -> WakeState {
        self.state.lock().unwrap().clone()
    }

    /// Starts listening for phones that are ready, with the receiver's mDNS daemon.
    pub fn watch(self: &Arc<Self>, daemon: &mdns_sd::ServiceDaemon) {
        use mdns_sd::ServiceEvent;
        let Ok(events) = daemon.browse("_materialmic-phone._tcp.local.") else { return };
        let me = self.clone();
        thread::spawn(move || {
            while let Ok(event) = events.recv() {
                match event {
                    ServiceEvent::ServiceResolved(info) => {
                        let id = info
                            .get_property_val_str("id")
                            .map(str::to_string)
                            .unwrap_or_else(|| info.get_fullname().split('.').next().unwrap_or("").to_string());
                        let ip = info
                            .get_addresses_v4()
                            .into_iter()
                            .next()
                            .map(|a| IpAddr::V4(*a))
                            .or_else(|| info.get_addresses().iter().next().copied());
                        if let (false, Some(ip)) = (id.is_empty(), ip) {
                            me.nearby.lock().unwrap().insert(id, SocketAddr::new(ip, info.get_port()));
                        }
                    }
                    ServiceEvent::ServiceRemoved(_, fullname) => {
                        let id = fullname.split('.').next().unwrap_or("").to_string();
                        me.nearby.lock().unwrap().remove(&id);
                    }
                    _ => {}
                }
            }
        });
    }

    /// Asks a phone to connect, in the background. The phone must be ready (and paired).
    pub fn connect(self: &Arc<Self>, phone_id: String, pairing_key: [u8; 32], pc_id: String) {
        {
            let mut state = self.state.lock().unwrap();
            if matches!(*state, WakeState::Trying(_)) {
                return;
            }
            *state = WakeState::Trying(phone_id.clone());
        }
        let me = self.clone();
        thread::spawn(move || {
            let result = me.ask(&phone_id, &pairing_key, &pc_id);
            *me.state.lock().unwrap() = match result {
                Ok(()) => WakeState::Idle,
                Err(_) => WakeState::Failed(phone_id),
            };
        });
    }

    fn ask(&self, phone_id: &str, pairing_key: &[u8], pc_id: &str) -> Result<()> {
        // A phone that was just switched on may need a moment to be seen.
        let mut address = None;
        for _ in 0..8 {
            address = self.nearby.lock().unwrap().get(phone_id).copied();
            if address.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(500));
        }
        let Some(address) = address else { bail!("phone not found") };
        let mut conn = TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
        conn.set_read_timeout(Some(Duration::from_secs(4)))?;
        conn.set_write_timeout(Some(Duration::from_secs(4)))?;
        let challenge = read_json(&mut conn, None)?;
        if challenge["t"] != "challenge" {
            bail!("unexpected answer");
        }
        let n = unb64(challenge["n"].as_str().unwrap_or_default())?;
        let port = self.control_port.load(Ordering::Relaxed);
        let mac = wake_mac(pairing_key, &n, pc_id, phone_id, port);
        write_json(&mut conn, None, &json!({"t":"wake","pc":pc_id,"port":port,"mac":b64(&mac)}))?;
        let answer: Value = read_json(&mut conn, None)?;
        if answer["t"] != "ok" {
            bail!("phone refused: {}", answer["code"]);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signature_depends_on_everything_it_covers() {
        let key = [7u8; 32];
        let base = wake_mac(&key, b"challenge", "pc", "phone", 4000);
        assert_eq!(base, wake_mac(&key, b"challenge", "pc", "phone", 4000));
        assert_ne!(base, wake_mac(&key, b"other", "pc", "phone", 4000));
        assert_ne!(base, wake_mac(&key, b"challenge", "pc2", "phone", 4000));
        assert_ne!(base, wake_mac(&key, b"challenge", "pc", "phone2", 4000));
        assert_ne!(base, wake_mac(&key, b"challenge", "pc", "phone", 4001));
        assert_ne!(base, wake_mac(&[8u8; 32], b"challenge", "pc", "phone", 4000));
    }
}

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
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default, PartialEq)]
pub enum WakeState {
    #[default]
    Idle,
    /// Asking this phone (id) to connect.
    Trying(String),
    /// The last try with this phone (id) did not work.
    Failed(String),
}

/// How the PC stands with a phone it invited to pair (from the "add device" window).
#[derive(Clone, Debug, Default, PartialEq)]
pub enum InviteState {
    #[default]
    Idle,
    /// Waiting for the person to answer on this phone (id).
    Asking(String),
    /// The person said no on this phone (id).
    Declined(String),
    /// This phone (id) did not answer.
    Failed(String),
}

/// A phone that announced itself.
#[derive(Clone, Debug)]
struct Seen {
    addr: SocketAddr,
    name: String,
    /// It is on its "add a PC" screen and can be invited.
    pairing: bool,
}

#[derive(Default)]
pub struct Wake {
    /// Phones that announced themselves: id -> where and what.
    nearby: Mutex<HashMap<String, Seen>>,
    state: Mutex<WakeState>,
    invite_state: Mutex<InviteState>,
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

    /// Phones on their "add a PC" screen: (id, name), by name.
    pub fn pairable(&self) -> Vec<(String, String)> {
        let mut found: Vec<(String, String)> =
            self.nearby.lock().unwrap().iter().filter(|(_, s)| s.pairing).map(|(id, s)| (id.clone(), s.name.clone())).collect();
        found.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()).then(a.0.cmp(&b.0)));
        found
    }

    pub fn invite_state(&self) -> InviteState {
        self.invite_state.lock().unwrap().clone()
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
                            let seen = Seen {
                                addr: SocketAddr::new(ip, info.get_port()),
                                name: info.get_property_val_str("name").unwrap_or_default().to_string(),
                                pairing: info.get_property_val_str("pair") == Some("1"),
                            };
                            me.nearby.lock().unwrap().insert(id, seen);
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
    /// `known` is where the phone's listener was last reached: it is tried first, so waking does not
    /// wait for the network search.
    pub fn connect(self: &Arc<Self>, phone_id: String, pairing_key: [u8; 32], pc_id: String, known: Option<SocketAddr>) {
        {
            let mut state = self.state.lock().unwrap();
            if matches!(*state, WakeState::Trying(_)) {
                return;
            }
            *state = WakeState::Trying(phone_id.clone());
        }
        let me = self.clone();
        thread::spawn(move || {
            let result = me.ask(&phone_id, &pairing_key, &pc_id, known);
            *me.state.lock().unwrap() = match result {
                Ok(()) => WakeState::Idle,
                Err(_) => WakeState::Failed(phone_id),
            };
        });
    }

    fn ask(&self, phone_id: &str, pairing_key: &[u8], pc_id: &str, known: Option<SocketAddr>) -> Result<()> {
        let started = Instant::now();
        let log = |what: &str| crate::store::connection_log(&format!("Wake: {what} ({} ms)", started.elapsed().as_millis()));
        // Where it was last reached first: a phone that is still "ready" answers at once, and one
        // that is not refuses at once.
        if let Some(address) = known {
            match self.wake_at(address, Duration::from_millis(1200), phone_id, pairing_key, pc_id) {
                Ok(()) => {
                    log("asked the phone at its last address");
                    return Ok(());
                }
                Err(e) => log(&format!("the last address did not work: {e}")),
            }
        }
        // A phone that was just switched on may need a moment to be seen.
        let mut address = None;
        for _ in 0..8 {
            address = self.nearby.lock().unwrap().get(phone_id).map(|s| s.addr);
            if address.is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(250));
        }
        let Some(address) = address else {
            log("the phone is not on the network search");
            bail!("phone not found")
        };
        if Some(address) == known {
            bail!("phone did not answer");
        }
        let result = self.wake_at(address, Duration::from_secs(3), phone_id, pairing_key, pc_id);
        log(&match &result {
            Ok(()) => "asked the phone found by the network search".to_string(),
            Err(e) => format!("the phone found by the network search did not work: {e}"),
        });
        result
    }

    /// The signed request to call back, to the listener at `address`.
    fn wake_at(&self, address: SocketAddr, connect_timeout: Duration, phone_id: &str, pairing_key: &[u8], pc_id: &str) -> Result<()> {
        let mut conn = TcpStream::connect_timeout(&address, connect_timeout)?;
        conn.set_nodelay(true)?;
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

    /// Invites a phone that is open to pairing, in the background: the person picked it on the PC,
    /// so the PC says yes now (`store.invite`) and the phone only has to say yes too. When it does,
    /// it calls the PC and pairs.
    pub fn invite(self: &Arc<Self>, phone_id: String, pc_id: String, pc_name: String, store: Arc<crate::store::Store>) {
        {
            let mut state = self.invite_state.lock().unwrap();
            if matches!(*state, InviteState::Asking(_)) {
                return;
            }
            *state = InviteState::Asking(phone_id.clone());
        }
        let me = self.clone();
        thread::spawn(move || {
            store.invite(&phone_id);
            let result = me.send_invite(&phone_id, &pc_id, &pc_name);
            *me.invite_state.lock().unwrap() = match result {
                Ok(true) => InviteState::Idle,
                Ok(false) => InviteState::Declined(phone_id),
                Err(_) => InviteState::Failed(phone_id),
            };
        });
    }

    /// True if the person said yes on the phone.
    fn send_invite(&self, phone_id: &str, pc_id: &str, pc_name: &str) -> Result<bool> {
        let Some(address) = self.nearby.lock().unwrap().get(phone_id).map(|s| s.addr) else { bail!("phone not found") };
        let mut conn = TcpStream::connect_timeout(&address, Duration::from_secs(3))?;
        conn.set_write_timeout(Some(Duration::from_secs(4)))?;
        // The phone sends its challenge first (the same listener also wakes phones); it is not used.
        conn.set_read_timeout(Some(Duration::from_secs(4)))?;
        let hello = read_json(&mut conn, None)?;
        if hello["t"] != "challenge" {
            bail!("unexpected answer");
        }
        let port = self.control_port.load(Ordering::Relaxed);
        write_json(&mut conn, None, &json!({"t":"invite","pc":pc_id,"name":pc_name,"port":port}))?;
        // The person has a minute to answer on the phone.
        conn.set_read_timeout(Some(Duration::from_secs(70)))?;
        let answer: Value = read_json(&mut conn, None)?;
        Ok(answer["t"] == "ok")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A phone that answers an invitation: it sends a challenge, reads the invitation and says
    /// yes or no. Returns its address and what it was sent.
    fn fake_phone(answer: &'static str) -> (SocketAddr, thread::JoinHandle<Value>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            write_json(&mut conn, None, &json!({"t":"challenge","n":b64(&[1u8; 16])})).unwrap();
            let invite: Value = read_json(&mut conn, None).unwrap();
            write_json(&mut conn, None, &json!({"t": answer})).unwrap();
            invite
        });
        (address, handle)
    }

    fn wake_seeing(id: &str, addr: SocketAddr, pairing: bool) -> Wake {
        let wake = Wake::default();
        wake.set_control_port(4455);
        wake.nearby.lock().unwrap().insert(id.into(), Seen { addr, name: "Galaxy S20 FE".into(), pairing });
        wake
    }

    #[test]
    fn an_invitation_names_the_pc_and_its_port_and_the_phone_decides() {
        let (addr, phone) = fake_phone("ok");
        let wake = wake_seeing("phone-1", addr, true);
        assert!(wake.send_invite("phone-1", "pc-id", "Meu PC").unwrap());
        let invite = phone.join().unwrap();
        assert_eq!((invite["t"].as_str(), invite["pc"].as_str(), invite["name"].as_str(), invite["port"].as_u64()), (Some("invite"), Some("pc-id"), Some("Meu PC"), Some(4455)));

        let (addr, phone) = fake_phone("error");
        let wake = wake_seeing("phone-2", addr, true);
        assert!(!wake.send_invite("phone-2", "pc-id", "Meu PC").unwrap(), "a no is not an error");
        phone.join().unwrap();
        assert!(wake.send_invite("nobody", "pc-id", "Meu PC").is_err());
    }

    /// A phone that accepts a wake-up call: it sends a challenge and says yes to what it is sent.
    fn fake_ready_phone() -> (SocketAddr, thread::JoinHandle<Value>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            write_json(&mut conn, None, &json!({"t":"challenge","n":b64(&[9u8; 16])})).unwrap();
            let wake: Value = read_json(&mut conn, None).unwrap();
            write_json(&mut conn, None, &json!({"t":"ok"})).unwrap();
            wake
        });
        (address, handle)
    }

    #[test]
    fn a_phone_is_woken_at_its_last_address_without_waiting_for_the_network_search() {
        let (addr, phone) = fake_ready_phone();
        let wake = Wake::default();
        wake.set_control_port(4455);
        let started = Instant::now();
        // Nothing was found by the network search; the last address is enough.
        wake.ask("phone-1", &[7u8; 32], "pc-id", Some(addr)).unwrap();
        assert!(started.elapsed() < Duration::from_millis(900), "no waiting: {:?}", started.elapsed());
        let sent = phone.join().unwrap();
        assert_eq!((sent["t"].as_str(), sent["pc"].as_str(), sent["port"].as_u64()), (Some("wake"), Some("pc-id"), Some(4455)));
        let expected = b64(&wake_mac(&[7u8; 32], &[9u8; 16], "pc-id", "phone-1", 4455));
        assert_eq!(sent["mac"].as_str(), Some(expected.as_str()), "signed for this phone and this PC");
    }

    #[test]
    fn a_last_address_that_is_gone_falls_back_to_the_network_search() {
        // Nothing listens on the old address (refused at once); the search has the phone elsewhere.
        let dead = {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            l.local_addr().unwrap()
        };
        let (addr, phone) = fake_ready_phone();
        let wake = wake_seeing("phone-1", addr, false);
        wake.ask("phone-1", &[7u8; 32], "pc-id", Some(dead)).unwrap();
        phone.join().unwrap();
        // Neither works: a failure, not a hang.
        let wake = Wake::default();
        let started = Instant::now();
        assert!(wake.ask("phone-1", &[7u8; 32], "pc-id", Some(dead)).is_err());
        assert!(started.elapsed() < Duration::from_secs(4));
    }

    #[test]
    fn only_phones_on_their_add_screen_can_be_picked() {
        let addr: SocketAddr = "127.0.0.1:1".parse().unwrap();
        let wake = wake_seeing("b", addr, true);
        wake.nearby.lock().unwrap().insert("a".into(), Seen { addr, name: "Pixel".into(), pairing: true });
        wake.nearby.lock().unwrap().insert("c".into(), Seen { addr, name: "Ready only".into(), pairing: false });
        assert_eq!(wake.pairable(), vec![("b".to_string(), "Galaxy S20 FE".to_string()), ("a".to_string(), "Pixel".to_string())]);
        assert_eq!(wake.nearby().len(), 3, "all of them can still be woken");
    }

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

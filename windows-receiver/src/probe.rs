//! Says who and where this PC is to a phone on a USB tether, where the network announcement does not
//! reach: the phone asks each address of the tether's small network (see `docs/PROTOCOL.md`).

use crate::server::Server;
use serde_json::json;
use std::net::{IpAddr, UdpSocket};
use std::sync::Arc;

/// Fixed, because a phone that never met this PC has no way to learn another one.
pub const PROBE_PORT: u16 = 47801;
pub const QUESTION: &[u8] = b"materialmic?";

/// Answers on `socket` for as long as the program runs; `port` is where phones connect to.
pub fn answer(server: Arc<Server>, socket: UdpSocket, port: u16) {
    std::thread::spawn(move || {
        let mut buf = [0u8; 64];
        loop {
            let Ok((n, from)) = socket.recv_from(&mut buf) else {
                // An unreachable earlier answer can surface here (Windows): wait, do not spin.
                std::thread::sleep(std::time::Duration::from_millis(200));
                continue;
            };
            // Only to the local network.
            let local = match from.ip() {
                IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
                IpAddr::V6(_) => false,
            };
            if !local || &buf[..n] != QUESTION {
                continue;
            }
            let reply = json!({"id": server.store.pc_id(), "name": server.display_name(), "port": port});
            let _ = socket.send_to(reply.to_string().as_bytes(), from);
        }
    });
}

pub fn serve(server: Arc<Server>, port: u16) {
    match UdpSocket::bind(("0.0.0.0", PROBE_PORT)) {
        Ok(socket) => answer(server, socket, port),
        Err(e) => crate::store::connection_log(&format!("Phones on USB cannot find this PC by themselves: {e}.")),
    }
}

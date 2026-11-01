//! Material Mic receiver core: protocol, crypto, pairing, sessions and playback.
//! The wire format is described in `docs/PROTOCOL.md`.

pub mod accent;
pub mod app;
pub mod crypto;
pub mod denoise;
pub mod icon;
pub mod launch;
pub mod output;
pub mod playback;
pub mod server;
pub mod store;
#[cfg(windows)]
pub mod shell;
pub mod util;
pub mod web;
pub mod wire;

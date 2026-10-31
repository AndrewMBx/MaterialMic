//! Material Mic receiver core: protocol, crypto, pairing, sessions and playback.
//! The wire format is described in `docs/PROTOCOL.md`.

pub mod crypto;
pub mod denoise;
pub mod output;
pub mod playback;
pub mod server;
pub mod store;
pub mod util;
pub mod wire;

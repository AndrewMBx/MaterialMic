//! Control channel framing (`u16 length` + body) and the audio packet header.

use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::io::{Read, Write};

use crate::crypto::Sealer;

pub const MAX_FRAME: usize = 16_384;
/// The length's top bit marks a frame of audio on the control stream (Bluetooth, which has no UDP).
pub const AUDIO_FRAME: u16 = 0x8000;

pub fn write_frame(out: &mut impl Write, body: &[u8]) -> Result<()> {
    if body.len() > MAX_FRAME {
        bail!("frame too large");
    }
    out.write_all(&(body.len() as u16).to_be_bytes())?;
    out.write_all(body)?;
    out.flush()?;
    Ok(())
}

pub fn read_frame(input: &mut impl Read) -> Result<Vec<u8>> {
    let mut len = [0u8; 2];
    input.read_exact(&mut len).context("connection closed")?;
    let len = u16::from_be_bytes(len) as usize;
    if len > MAX_FRAME {
        bail!("frame too large");
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body)?;
    Ok(body)
}

/// The next frame of a stream that also carries audio: `true` with the datagram, `false` with a control body.
pub fn read_mixed(input: &mut impl Read) -> Result<(bool, Vec<u8>)> {
    let mut len = [0u8; 2];
    input.read_exact(&mut len).context("connection closed")?;
    let len = u16::from_be_bytes(len);
    let audio = len & AUDIO_FRAME != 0;
    let len = (len & !AUDIO_FRAME) as usize;
    if len > MAX_FRAME {
        bail!("frame too large");
    }
    let mut body = vec![0u8; len];
    input.read_exact(&mut body)?;
    Ok((audio, body))
}

pub fn write_json(out: &mut impl Write, sealer: Option<&mut Sealer>, value: &Value) -> Result<()> {
    let plain = serde_json::to_vec(value)?;
    match sealer {
        Some(s) => write_frame(out, &s.seal(&plain)?),
        None => write_frame(out, &plain),
    }
}

pub fn read_json(input: &mut impl Read, opener: Option<&mut Sealer>) -> Result<Value> {
    let body = read_frame(input)?;
    let plain = match opener {
        Some(o) => o.open(&body)?,
        None => body,
    };
    Ok(serde_json::from_slice(&plain)?)
}

pub const AUDIO_HEADER_LEN: usize = 14;
pub const AUDIO_VERSION: u8 = 1;
pub const KIND_AUDIO: u8 = 0;

pub fn audio_header(sid: u32, counter: u64) -> [u8; AUDIO_HEADER_LEN] {
    let mut h = [0u8; AUDIO_HEADER_LEN];
    h[0] = AUDIO_VERSION;
    h[1] = KIND_AUDIO;
    h[2..6].copy_from_slice(&sid.to_be_bytes());
    h[6..14].copy_from_slice(&counter.to_be_bytes());
    h
}

/// Returns (sid, counter) if the header is valid.
pub fn parse_audio_header(packet: &[u8]) -> Option<(u32, u64)> {
    if packet.len() < AUDIO_HEADER_LEN + 16 || packet[0] != AUDIO_VERSION || packet[1] != KIND_AUDIO {
        return None;
    }
    let sid = u32::from_be_bytes(packet[2..6].try_into().ok()?);
    let counter = u64::from_be_bytes(packet[6..14].try_into().ok()?);
    Some((sid, counter))
}

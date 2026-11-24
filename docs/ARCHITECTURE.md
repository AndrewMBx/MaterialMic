# Architecture

How Material Mic is put together today (`0.0.x`). The wire format is in [`PROTOCOL.md`](PROTOCOL.md).

## Components

```
 Android app                          Windows receiver                     Windows apps
┌───────────────────┐   Wi-Fi (LAN)  ┌──────────────────────┐   virtual   ┌─────────────┐
│ capture (mic)     │ ─────────────▶ │ decrypt, jitter buf. │   cable     │ Discord,    │
│ Opus encode       │  encrypted UDP │ Opus decode          │ ──────────▶ │ OBS, games  │
│ foreground service│ ◀───────────── │ voice: RNNoise, EQ,  │ (VB-CABLE)  │ ...         │
│ M3 Expressive UI  │ TCP: control   │ gate, compressor     │             └─────────────┘
└───────────────────┘                │ tray app, native UI  │
                                     └──────────────────────┘
```

## Android app (`android/`)

- Kotlin and Jetpack Compose, Material 3 Expressive.
- Microphone capture with `AudioRecord` (48 kHz) in a foreground service of type `microphone`, so it
  continues with the screen off. Opus encoding with `MediaCodec`.
- Finds the PC with mDNS (`_materialmic._tcp`), and listens (`_materialmic-phone._tcp`) for the PC's
  request to connect when *Ready for the PC* is on, so the PC can start a session from its side.
- Settings and the voice (noise cleaning, equalizer, gate, compressor) live on the phone and are kept in
  sync with the PC.

## Windows receiver (`windows-receiver/`)

- One Rust program: a tray app with a native Win32 window drawn in software (`tiny-skia`), no web view.
- Receives and decrypts the audio, runs a jitter buffer, decodes Opus, applies the voice chain (RNNoise
  noise suppression, equalizer, gate, compressor, automatic volume), and plays it with WASAPI (`cpal`)
  on a chosen output device. The output is supervised and restarts itself if it stops.
- Optionally, in the `-Strong` build only, DeepFilterNet3 replaces RNNoise (`--features deep`).
- Announces itself with mDNS and keeps its port between runs, so the phone's remembered address stays
  valid; it can also wake a paired phone that is *Ready for the PC*.
- The installer is the same program with the receiver inside (see `src/setup.rs`).

## Connection and privacy

| Transport | State |
| --- | --- |
| Wi-Fi (same local network) | Works: mDNS discovery, TCP for control, UDP for audio |
| USB | Not built yet (idea: `adb reverse`, so no IP is needed) |
| Bluetooth | Not built yet (higher latency, but needs no shared network) |

- First connection: a QR code from the PC (or a 6-digit code compared on both screens) pairs them with
  a P-256 key exchange. Control messages and audio are encrypted with AES-256-GCM using keys derived from
  it. The phone remembers the PC and reconnects automatically on the same network.
- Connecting over the internet is out of scope; it would need a relay.

## Virtual microphone

Windows only loads drivers signed through Microsoft, and a new audio driver needs a paid EV code-signing
certificate. So the receiver plays into **VB-CABLE**, a signed virtual audio cable by VB-Audio, and apps
use its "CABLE Output" as a microphone. It is not bundled: the installer and the app download the official
package when it is missing. A dedicated Material Mic driver is a possible future step, not a current goal
(see [`../driver/README.md`](../driver/README.md)).

## What other phone-as-mic apps get wrong, and what is done about it

| Pain point | Answer |
| --- | --- |
| Typing the IP every time | mDNS discovery, QR pairing, automatic reconnection (from either side) |
| Drops, "connected but silent" | Heartbeats, reconnection, a supervised audio output, clear status on both sides |
| Delay and gaps | Jitter buffer, small frames, a low-latency mode |
| Paid volume or quality options, ads | Everything is free, no ads |
| Three separate installs | One phone app and one PC installer |
| Dated interface | Material 3 Expressive |
| Heavy PC client | A 4 MB native program that idles at almost no processor use |

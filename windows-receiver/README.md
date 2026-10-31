# windows-receiver/

The Material Mic receiver for Windows, written in Rust. It receives the phone's audio and
plays it on an output device. Pick the **CABLE Input** device from
[VB-CABLE](https://vb-audio.com/Cable/) (installed separately) and apps will see
**CABLE Output** as a microphone.

## Status (0.0.5)

A console program, enough to pair, stream and test:

```
materialmic-receiver [--output "CABLE Input"]
```

- Announces itself on the network so the phone finds it without typing an address.
- First time: shows a 6-digit code; type `y` if the phone shows the same one.
- Commands to change the phone's settings from the PC: `mute`, `unmute`, `vol 1.5`,
  `echo on`, `noise off`, `gain on`, plus `state`, `stats`, `quit`.

A tray app with the same controls comes later. The wire format is in
[`../docs/PROTOCOL.md`](../docs/PROTOCOL.md).

## Build and test

```
cargo test            # a fake phone pairs and streams Opus over loopback
cargo build --release
```

Builds on GitHub: the **Receiver CI** workflow runs the tests on Linux and builds the Windows
`.exe` (download it from the run's *Artifacts*). Building needs CMake (for libopus).

# windows-receiver/

The Material Mic receiver for Windows, written in Rust. It receives the phone's audio and
plays it on an output device. Pick the **CABLE Input** device from
[VB-CABLE](https://vb-audio.com/Cable/) (installed separately) and apps will see
**CABLE Output** as a microphone.

## What it is

A tray app. Run `MaterialMic-Receiver.exe` (or install it with `MaterialMic-Setup.exe`): a window opens
and an icon stays in the tray. Left-click the icon to reopen the window; right-click opens a Material
menu. Closing the window leaves the receiver running in the tray.

The window is native: plain Win32 plus a small software drawing layer (`gfx.rs`, on `tiny-skia`), with
no web view, no browser and no GPU. It has no standard frame: the title bar is drawn by the app, while
Windows still handles dragging, resizing, snapping and the shadow. The window exists only while it is
open, and nothing is redrawn while nothing changes, so the tray and the audio stay small (the whole
program is about 4 MB). Light and dark follow Windows, and the colors follow its accent color.

It shows and changes everything the phone has, in sync (mute, volume, level meters, microphone, echo,
noise suppression, gain, stereo, compact or low-latency sending), plus:

- **Pairing**: by QR code (the phone's camera or the app opens it) or by comparing a 6-digit code. The
  empty screen lists the paired phones with a Connect button that calls the phone (it must have *Ready
  for the PC* on).
- **Voice**: noise suppression (RNNoise), equalizer, noise gate, compressor and automatic volume, with
  ready-made settings you can rename and your own saved ones (for each part, or for everything).
- **Output for apps**: the device the audio is played on (default "CABLE Input" from VB-CABLE); the
  installer and the app offer to download VB-CABLE when it is missing. The output restarts by itself if
  it stops.
- **Listen on the PC**: also plays on your headphones or speakers, with its own device and volume.
- **Preferences**: a global shortcut to mute the phone (default Ctrl + Alt + M), a small sound when
  muting or unmuting, start with Windows, language.
- **Installer**: `MaterialMic-Setup.exe` is the same program with the receiver inside; it installs for
  the current user (no administrator rights), adds the Start menu entry and the *Installed apps* entry,
  and doubles as `Uninstall.exe`.

Build variants: the usual build has RNNoise only. `cargo build --release --features deep` adds the
experimental *Strong isolation* (DeepFilterNet3, about 25 MB more); CI publishes it as `MaterialMic-Receiver-Strong.exe`, which the installer downloads when asked.

Running the program a second time just brings the existing window up.

Options:

```
materialmic-receiver [--minimized] [--console] [--output "CABLE Input"] [--demo]
```

- `--minimized`: start in the tray without opening the window.
- `--console`: print messages and accept text commands (`mute`, `unmute`, `vol 1.5`,
  `echo on`, `noise off`, `gain on`, `state`, `stats`, `quit`), for debugging.
- `--demo`: show the window with a made-up phone (also `--demo-disconnected`, `--demo-pairing`).

The wire format is in [`../docs/PROTOCOL.md`](../docs/PROTOCOL.md).

## Build and test

```
cargo test            # a fake phone pairs and streams Opus over loopback; the window's buttons
cargo build --release
```

Builds on GitHub: the **Receiver CI** workflow runs the tests on Linux and builds the Windows
`.exe` (download it from the run's *Artifacts*). Building needs CMake (for libopus).

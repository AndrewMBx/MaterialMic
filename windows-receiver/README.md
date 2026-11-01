# windows-receiver/

The Material Mic receiver for Windows, written in Rust. It receives the phone's audio and
plays it on an output device. Pick the **CABLE Input** device from
[VB-CABLE](https://vb-audio.com/Cable/) (installed separately) and apps will see
**CABLE Output** as a microphone.

## Status (0.0.6)

A tray app. Run `materialmic-receiver.exe`: a window opens (its own window, using the WebView2 that Windows 10 and 11 already include; if
that is missing, your default browser) and an icon stays in the tray. Left-click the icon to reopen the window; the right-click
menu has Open, Mute/unmute the phone and Quit.

The window has three pages like the phone (Home, Microphone, Settings), takes its colors from the
Windows accent color (light and dark follow Windows), and shows and changes everything the phone has, in sync (mute, volume, level meters,
microphone, echo, noise suppression, gain, stereo, compact or low-latency sending), plus:

- **Output for apps**: the device the audio is played on (default "CABLE Input").
- **Listen on the PC**: also plays on your headphones or speakers, with its own device and volume.
- **Pairing**: the first time, the window shows a 6-digit code; tap *Same* if the phone shows
  the same one. Paired phones are listed and can be forgotten.

The window is a small web page served only on this PC (`127.0.0.1`, port 47615 or any free
one), protected by a random token. Running the program a second time just opens the window.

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
cargo test            # a fake phone pairs and streams Opus over loopback; the window's API
cargo build --release
```

Builds on GitHub: the **Receiver CI** workflow runs the tests on Linux and builds the Windows
`.exe` (download it from the run's *Artifacts*). Building needs CMake (for libopus).

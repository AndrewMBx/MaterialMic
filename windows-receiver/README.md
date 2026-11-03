# windows-receiver/

The Material Mic receiver for Windows, written in Rust. It receives the phone's audio and
plays it on an output device. Pick the **CABLE Input** device from
[VB-CABLE](https://vb-audio.com/Cable/) (installed separately) and apps will see
**CABLE Output** as a microphone.

## Status (0.0.16)

A tray app. Run `materialmic-receiver.exe`: a window opens and an icon stays in the tray.
Left-click the icon to reopen the window; right-click opens a Material menu (who is connected,
Mute with its shortcut, Listen on the PC, Noise suppression, Open, Preferences, Quit). Closing the
window leaves the receiver running in the tray.

The window is native: plain Win32 plus a small software drawing layer (`gfx.rs`), with no web
view, no browser and no GPU. It has no standard frame: the title bar is drawn by the app (round
minimize / maximize / close buttons with hover animations), while Windows still handles dragging,
resizing, snapping and the shadow. It exists only while it is open, so the tray and the audio stay
small. The screen is made for the PC: everything on one page that still fits a small window. It
takes its colors from the Windows accent color (light and dark follow Windows), uses ClearType-style
text when Windows does, and shows and changes everything the phone has, in sync (mute, volume,
level meters, microphone, echo, noise suppression, gain, stereo, compact or low-latency sending),
plus:

- **Output for apps**: the device the audio is played on (default "CABLE Input"); a notice with a
  download button appears if VB-CABLE is not installed.
- **Listen on the PC**: also plays on your headphones or speakers, with its own device and volume.
- **Pairing**: the first time, the window shows a 6-digit code; tap *Same* if the phone shows
  the same one. The empty screen lists the paired phones (most used first) with a Connect button that calls the
  phone (it must have *Ready for the PC* on); the *Phones* button also lists them, to forget one.
- **Preferences** (the sliders button): a global shortcut to mute the phone (default
  Ctrl + Alt + M, changeable), a small sound when muting or unmuting, and start with Windows.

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

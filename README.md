# Material Mic

Turn your Android phone into a wireless microphone for your Windows PC, with a
[Material 3 Expressive](https://m3.material.io/) interface and fixes for the things
that make existing phone-as-mic apps annoying.

> **Status: 0.0.x, pre-alpha.** The Android app can capture the microphone and lets you
> pick the input and toggle echo/noise processing, but it does not send audio to the PC
> yet. The PC receiver has not been started. Design notes are in
> [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md).

## Goals

- **No typing IP addresses.** The PC and phone find each other on the local network,
  pair once with a QR code, and reconnect on their own afterwards.
- **Wi-Fi, USB and Bluetooth** as transports.
- **Stable.** Automatic reconnection, a foreground service that survives the screen
  turning off, and a jitter buffer to avoid pops and gaps.
- **Free basics.** Volume, noise suppression and quality settings, with no ads.
- **One simple install** instead of separate app, client and driver steps.
- **Private.** Audio is encrypted between phone and PC. No accounts, no cloud.
- **Open source** under Apache-2.0.

## Repository layout

| Folder | What it will contain |
| --- | --- |
| `android/` | The phone app (Kotlin, Jetpack Compose, Material 3 Expressive) |
| `windows-receiver/` | The PC app that receives audio and feeds a virtual microphone |
| `driver/` | Notes and experiments for a dedicated virtual microphone driver |
| `docs/` | Architecture and design notes |

## Virtual microphone on Windows

Windows only loads drivers signed through Microsoft, so a brand-new audio driver needs a
paid EV code-signing certificate. To avoid that for now, the receiver sends audio to a
virtual audio device that is already signed:

1. **VB-CABLE** (default). Free from [vb-audio.com](https://vb-audio.com/Cable/). This
   project does not bundle or redistribute it: the receiver has an **Install** button that
   downloads the official package from vb-audio.com and opens VB-Audio's own installer
   (if the download fails, it opens the download page instead).
2. **Virtual Mic Driver** from [VirtualDrivers/Virtual-Audio-Driver](https://github.com/VirtualDrivers/Virtual-Audio-Driver)
   (experimental, may require Windows test-signing mode, and it is not yet known how
   to feed audio into it).

A dedicated "Material Mic" driver is a possible future step, not a current goal.

## Versioning

Versions below 0.1.0 (`0.0.x`) are used until the first usable release.

## License

Apache License 2.0. See [`LICENSE`](LICENSE).

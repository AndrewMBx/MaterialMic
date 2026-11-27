<p align="center">
  <img src="docs/img/banner.webp" alt="Material Mic: your Android phone as a wireless microphone for Windows" width="100%">
</p>

<p align="center">
  <a href="https://github.com/AndrewMBx/MaterialMic/releases/latest"><img alt="Download" src="https://img.shields.io/badge/Download-latest-6750A4?style=for-the-badge&logo=github&logoColor=white"></a>
  <a href="https://ko-fi.com/andrewmb"><img alt="Support on Ko-fi" src="https://img.shields.io/badge/Ko--fi-Support-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white"></a>
  <a href="https://materialmic.pages.dev"><img alt="Website" src="https://img.shields.io/badge/Website-materialmic.pages.dev-EADDFF?style=for-the-badge&labelColor=EADDFF&color=EADDFF&logoColor=1D192B" ></a>
</p>

<p align="center">
  <img alt="License: Apache-2.0" src="https://img.shields.io/github/license/AndrewMBx/MaterialMic?color=6750a4">
  <img alt="Platforms: Android and Windows" src="https://img.shields.io/badge/platform-Android%2011%2B%20%C2%B7%20Windows%2010%2F11-6750a4">
  <img alt="Made with Rust and Kotlin" src="https://img.shields.io/badge/made%20with-Rust%20%2B%20Kotlin-6750a4">
  <img alt="GitHub stars" src="https://img.shields.io/github/stars/AndrewMBx/MaterialMic?style=flat&color=6750a4">
  <img alt="Downloads" src="https://img.shields.io/github/downloads/AndrewMBx/MaterialMic/total?color=6750a4">
</p>

<h1 align="center"><img src="docs/img/icon.png" alt="" height="64" align="absmiddle"> Material Mic</h1>

<p align="center">
  Use your Android phone as a wireless microphone for your Windows PC.<br>
  Free, open source, no ads, no account, with a <a href="https://m3.material.io/">Material 3 Expressive</a> interface on both sides.
</p>

<p align="center">
  <a href="#what-it-does">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#privacy-and-security">Privacy</a> ·
  <a href="#build-it-yourself">Build</a> ·
  <a href="https://github.com/AndrewMBx/MaterialMic/releases">Downloads</a>
</p>

> **Status: early beta (`0.x`).** It works day to day, but it is young: expect rough edges, and please
> report what you find in the [issues](https://github.com/AndrewMBx/MaterialMic/issues).

<p align="center">
  <img src="docs/img/pc-home-dark.png" alt="The Windows app, connected to a phone" width="420">
  <img src="docs/img/pc-audio-light.png" alt="The Windows app, audio page" width="420">
</p>

## What it does

- **No IP addresses.** The PC and the phone find each other on your Wi-Fi. You pair once (scan a
  QR code, or compare a 6-digit code) and they reconnect by themselves afterwards.
- **Connect from either side.** Tap the phone, or click the phone's name on the PC (the phone only
  needs *Ready for the PC* on; it does not record until the PC asks).
- **Private.** Audio and settings are encrypted between the phone and the PC with keys only they
  share. Nothing goes through a server; there is no cloud and no account.
- **Light.** The PC app is one small native `.exe` (about 4 MB, drawn in software, no web view, no
  GPU) that sits in the tray and uses little memory and almost no processor while idle.
- **A good voice, for free.** Noise suppression (RNNoise), equalizer, compressor, noise gate,
  automatic volume, volume and stereo, with ready-made voices and your own saved settings. Phone and
  PC show the same controls and stay in sync.
- **Handy.** Mute from the phone, the tray or a global shortcut (default Ctrl + Alt + M), listen to
  yourself on the PC, start with Windows, light and dark themes that follow Windows' accent color,
  Portuguese and English.
- **Steady.** A foreground service that keeps the phone sending with the screen off, a jitter
  buffer, automatic reconnection, and an audio output that recovers by itself.

Not there yet: USB and Bluetooth connections (Wi-Fi only for now), iPhone, macOS and Linux.

## Install

**You need:** Windows 10 or 11 (64-bit), an Android 11+ phone, and both on the same Wi-Fi network.

1. **PC:** download and run **`MaterialMic-Setup.exe`** from the
   [latest release](https://github.com/AndrewMBx/MaterialMic/releases). It installs for your user (no
   administrator rights), adds a Start menu entry and offers to set up the virtual microphone (below).
   `MaterialMic-Receiver.exe` is the same app without an installer, if you prefer to just run it.
2. **Phone:** download and install **`MaterialMic.apk`** from the same page (Android will ask you
   to allow installs from your browser or file manager).
3. **Pair:** on the phone, tap *Scan QR code* and point it at the QR code in the PC app (*Add device*).
   Done. Pick *Material Mic* ("CABLE Output") as the microphone in Discord, OBS, games...

Both programs are not signed with a paid certificate yet, so Windows SmartScreen may say the
publisher is unknown (*More info → Run anyway*) and Android may warn about an unknown source.
The code and the builds are public, and every build is made by
[GitHub Actions](https://github.com/AndrewMBx/MaterialMic/actions) from this repository.

### The virtual microphone: VB-CABLE

Windows only accepts audio drivers signed through Microsoft, so Material Mic plays the phone's
audio into a virtual audio cable that is already signed, and apps listen to its other end as a
microphone. It uses **VB-CABLE** by [VB-Audio Software](https://vb-audio.com/Cable/):

- It is **donationware**: free to use, and VB-Audio asks you to support it if you find it useful.
  **Professional or commercial use needs a license from VB-Audio.**
- Material Mic does not include it. When it is missing, the installer and the app offer to download
  the official package from vb-audio.com and open VB-Audio's own installer. (Windows asks for
  administrator rights for that one step, because it installs a driver, and may ask to restart.)
- VB-CABLE and the VB-Audio name belong to VB-Audio Software. Material Mic is not affiliated with it.

### Strong isolation (experimental)

The installer has a switch, *Stronger noise removal*. When it is on, the installer downloads
`MaterialMic-Receiver-Strong.exe` from the release, checks it and installs it instead of the light
receiver. It is the same app with an extra noise-cleaning model,
[DeepFilterNet3](https://github.com/Rikorose/DeepFilterNet), which copes better with noise that changes
(keys, music, a TV) and uses more processor. It adds about 25 MB, which is why it is not in the installer
itself. Run the installer again to switch it on or off; updates keep your choice.

## Privacy and security

Pairing uses a P-256 key exchange, and the audio and the control messages use AES-256-GCM. A pairing
shows a 6-digit code to compare on both screens (or a one-time QR code) so nobody can sit in the
middle. The audio and the pairing never leave your local network; the apps only go to the internet to look for a
new version on GitHub (the PC app can be set not to) and, when you ask for them, to download VB-CABLE or the
stronger noise removal. Details are in [`docs/PROTOCOL.md`](docs/PROTOCOL.md).

## Build it yourself

| Folder | What is in it |
| --- | --- |
| [`android/`](android/README.md) | The phone app (Kotlin, Jetpack Compose, Material 3 Expressive) |
| [`windows-receiver/`](windows-receiver/README.md) | The PC app and installer (Rust) |
| [`site/`](site/README.md) | The website (plain HTML, no build) |
| [`docs/`](docs/) | [Architecture](docs/ARCHITECTURE.md) and the [protocol](docs/PROTOCOL.md) |
| `driver/` | Notes about a possible own virtual microphone driver (not a goal now) |

The Windows program is built and tested by GitHub Actions; see the folder's README for the commands.

## Contributing

Bug reports, ideas and pull requests are welcome. Please open an issue first for bigger changes.

## License

Apache License 2.0, see [`LICENSE`](LICENSE). The projects Material Mic builds on (RNNoise, Opus,
DeepFilterNet, Inter, Jetpack Compose and others) and their licenses are listed in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

## Star history

<a href="https://star-history.com/#AndrewMBx/MaterialMic&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=AndrewMBx/MaterialMic&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=AndrewMBx/MaterialMic&type=Date" />
    <img alt="Star history chart" src="https://api.star-history.com/svg?repos=AndrewMBx/MaterialMic&type=Date" width="100%" />
  </picture>
</a>

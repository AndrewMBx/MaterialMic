<p align="center">
  <img src="docs/img/banner.webp" alt="Material Mic: your Android phone as a wireless microphone for Windows" width="100%">
</p>

<p align="center">
  Free · open source · no ads · no account · Material 3 Expressive on both sides
</p>

<p align="center">
  <a href="https://github.com/AndrewMBx/MaterialMic/releases/latest"><img alt="Download" src="https://img.shields.io/badge/Download-latest%20release-6750A4?style=for-the-badge&logo=github&logoColor=white"></a>
  <a href="https://materialmic.pages.dev"><img alt="Website" src="https://img.shields.io/badge/Website-materialmic.pages.dev-EADDFF?style=for-the-badge&labelColor=EADDFF&color=EADDFF&logoColor=1D192B"></a>
  <a href="https://ko-fi.com/andrewmb"><img alt="Support on Ko-fi" src="https://img.shields.io/badge/Ko--fi-Support-FF5E5B?style=for-the-badge&logo=ko-fi&logoColor=white"></a>
</p>

<p align="center">
  <img alt="Android 11+" src="https://img.shields.io/badge/Android-11%2B-6750a4">
  <img alt="Windows 10 and 11" src="https://img.shields.io/badge/Windows-10%20%7C%2011-6750a4">
  <img alt="License: Apache-2.0" src="https://img.shields.io/github/license/AndrewMBx/MaterialMic?color=6750a4">
  <img alt="Downloads" src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2FAndrewMBx%2FMaterialMic%2Fstats%2Fdownloads.json&query=%24.total&label=downloads&color=6750a4">
  <img alt="GitHub stars" src="https://img.shields.io/github/stars/AndrewMBx/MaterialMic?style=flat&color=6750a4">
</p>

<p align="center">
  <img src="docs/img/pc-home-dark.png" alt="The Windows app, connected to a phone" width="49%">
  <img src="docs/img/pc-audio-light.png" alt="The Windows app, audio page" width="49%">
</p>

> **Early beta (`0.x`).** It works day to day, but it is young. Found a rough edge?
> [Tell us](https://github.com/AndrewMBx/MaterialMic/issues/new/choose).

## Get started in 3 steps

1. **On the PC**, run **[`MaterialMic-Setup.exe`](https://github.com/AndrewMBx/MaterialMic/releases/latest)**.
   Windows 10 or 11 (64-bit), no administrator rights.
2. **On the phone**, install **[`MaterialMic.apk`](https://github.com/AndrewMBx/MaterialMic/releases/latest)**.
   Android 11 or newer; it asks once to allow installs from your browser.
3. **Pair**: in the phone app tap *Scan QR code* and point it at the PC app.
   Then pick **CABLE Output** as the microphone in Discord, OBS, games…

Both devices must be on the same Wi-Fi. You pair only once; after that they find each other by themselves.

<details>
<summary><b>Windows or Android warns about an "unknown publisher"?</b></summary>

<br>

The apps are not signed with a paid certificate yet, so Windows SmartScreen may say the publisher is
unknown (*More info → Run anyway*) and Android may warn about an unknown source. The code is public and
every build is made by [GitHub Actions](https://github.com/AndrewMBx/MaterialMic/actions) from this
repository.

</details>

## Why Material Mic

- 📶 **No IP addresses.** The phone and the PC find each other on your Wi-Fi. Pair once, reconnect by themselves.
- 🔒 **Private.** Audio is encrypted between the two. No server, no cloud, no account.
- 🪶 **Light.** The PC app is one native `.exe` of about 4 MB: no web view, little memory, almost no processor while idle.
- 🎙️ **A good voice.** Noise suppression, equalizer, compressor, noise gate and more, with ready-made voices. Phone and PC show the same controls.
- 🔇 **Handy.** Mute from the phone, the tray or a global shortcut. Listen to yourself, start with Windows, light and dark themes.
- 🔋 **Steady.** Keeps sending with the screen off and reconnects by itself.

Not there yet: USB and Bluetooth connections (Wi-Fi only for now), iPhone, macOS and Linux.

## Good to know

<details>
<summary><b>The virtual microphone (VB-CABLE)</b></summary>

<br>

Windows only accepts audio drivers signed through Microsoft, so Material Mic plays the phone's audio
into a virtual audio cable that is already signed, and apps listen to its other end as a microphone.
It uses **VB-CABLE** by [VB-Audio Software](https://vb-audio.com/Cable/):

- It is **donationware**: free to use, and VB-Audio asks you to support it if you find it useful.
  **Professional or commercial use needs a license from VB-Audio.**
- Material Mic does not include it. When it is missing, the installer and the app offer to download the
  official package from vb-audio.com and open VB-Audio's own installer. (Windows asks for administrator
  rights for that one step, because it installs a driver, and may ask to restart.)
- VB-CABLE and the VB-Audio name belong to VB-Audio Software. Material Mic is not affiliated with it.

</details>

<details>
<summary><b>Stronger noise removal (experimental)</b></summary>

<br>

The installer has a switch, *Stronger noise removal*. When it is on, the installer downloads
`MaterialMic-Receiver-Strong.exe` from the release, checks it and installs it instead of the light
receiver. It is the same app with an extra noise-cleaning model,
[DeepFilterNet3](https://github.com/Rikorose/DeepFilterNet), which copes better with noise that changes
(keys, music, a TV) and uses more processor. It adds about 25 MB, which is why it is not in the installer
itself. Run the installer again to switch it on or off; updates keep your choice.

</details>

<details>
<summary><b>The other files on the release page</b></summary>

<br>

| File | What it is |
| --- | --- |
| `MaterialMic-Setup.exe` | The Windows installer. **This is the one to get.** |
| `MaterialMic.apk` | The Android app. **This is the one to get.** |
| `MaterialMic-Receiver.exe` | The Windows app without an installer, if you prefer to just run it. |
| `MaterialMic-Receiver-Strong.exe` | The Windows app with the stronger noise removal. |
| `SHA256SUMS.txt` | Fingerprints of the files. The apps use it to check an update by themselves; you can ignore it. |

</details>

<details>
<summary><b>Privacy and security</b></summary>

<br>

Pairing uses a P-256 key exchange, and the audio and the control messages use AES-256-GCM. A pairing
shows a 6-digit code to compare on both screens (or a one-time QR code) so nobody can sit in the middle.
The audio and the pairing never leave your local network; the apps only go to the internet to look for a
new version on GitHub (the PC app can be set not to) and, when you ask for them, to download VB-CABLE or
the stronger noise removal. Details are in [`docs/PROTOCOL.md`](docs/PROTOCOL.md).

</details>

## Build it yourself

| Folder | What is in it |
| --- | --- |
| [`android/`](android/README.md) | The phone app (Kotlin, Jetpack Compose, Material 3 Expressive) |
| [`windows-receiver/`](windows-receiver/README.md) | The PC app and installer (Rust) |
| [`site/`](site/README.md) | The website (plain HTML, no build) |
| [`docs/`](docs/) | [Architecture](docs/ARCHITECTURE.md) and the [protocol](docs/PROTOCOL.md) |

The Windows program is built and tested by GitHub Actions; each folder's README has the commands.
Bug reports, ideas and pull requests are welcome; please open an issue first for bigger changes.

## License

Apache License 2.0, see [`LICENSE`](LICENSE). The projects Material Mic builds on (RNNoise, Opus,
DeepFilterNet, Inter, Jetpack Compose and others) and their licenses are listed in
[`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

<p align="center">
  Made by <a href="https://yoursit.ee/andrewmb">AndrewMB</a> with ❤️
</p>

<a href="https://star-history.com/#AndrewMBx/MaterialMic&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=AndrewMBx/MaterialMic&type=Date&theme=dark" />
    <source media="(prefers-color-scheme: light)" srcset="https://api.star-history.com/svg?repos=AndrewMBx/MaterialMic&type=Date" />
    <img alt="Star history chart" src="https://api.star-history.com/svg?repos=AndrewMBx/MaterialMic&type=Date" width="100%" />
  </picture>
</a>

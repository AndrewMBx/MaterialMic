# Third-party notices

Material Mic is licensed under Apache-2.0 (see `LICENSE`). It uses the following projects. Thank
you to their authors.

## Noise suppression: RNNoise

The receiver's noise suppression is **RNNoise**, a small recurrent neural network for removing
noise from speech, by **Jean-Marc Valin** (Xiph.Org / Mozilla; he also created the Opus codec).
It runs through [`nnnoiseless`](https://github.com/jneem/nnnoiseless), a Rust port by Joe Neeman,
including the trained model.

- RNNoise: <https://gitlab.xiph.org/xiph/rnnoise> and <https://jmvalin.ca/demo/rnnoise/>
- License: BSD 3-Clause (Copyright (c) 2017, Mozilla; 2007-2017, Jean-Marc Valin; Xiph.Org
  Foundation and other contributors).
- J.-M. Valin, "A Hybrid DSP/Deep Learning Approach to Real-Time Full-Band Speech Enhancement",
  IEEE MMSP, 2018.

## Noise suppression, experimental "strong isolation": DeepFilterNet3

The optional **strong isolation** uses **DeepFilterNet3** by **Hendrik Schröter** and contributors,
a low-complexity speech enhancement network based on deep filtering, running through
[`deep-filter-rt`](https://crates.io/crates/deep-filter-rt) (the real-time inference of upstream's
`libDF`, with the DeepFilterNet3 model embedded, by Thomas Heck) and [`tract`](https://github.com/sonos/tract)
(Sonos, MIT or Apache-2.0).

- DeepFilterNet: <https://github.com/Rikorose/DeepFilterNet>
- License: MIT or Apache-2.0, for the code and the model weights.
- H. Schröter et al., "DeepFilterNet: Perceptually Motivated Real-Time Speech Enhancement", Interspeech, 2023.

## Opus

Audio is compressed with **Opus** (libopus; Xiph.Org, Skype/Microsoft, Broadcom, Mozilla and
others), BSD 3-Clause. On Android it uses the system `MediaCodec`; on Windows `audiopus` links
libopus. <https://opus-codec.org/>

## Font: Inter

The receiver's text is set in **Inter** (Regular and SemiBold, subset), Copyright 2016-2023 The
Inter Project Authors, SIL Open Font License 1.1. License text:
`windows-receiver/assets/fonts/LICENSE-Inter.txt`. <https://rsms.me/inter/>

## Android libraries and icons

- **Jetpack Compose, Material 3 (Material Design 3 Expressive), AndroidX and Kotlin coroutines**, by Google
  and JetBrains, Apache-2.0.
- **Material icons** by Google (Apache-2.0): several of the phone app's icons (for example check, add,
  delete, edit and back) are Google's Material icons as vector drawables.
  <https://github.com/google/material-design-icons>
- **JmDNS** (mDNS discovery on the phone), Apache-2.0. <https://github.com/jmdns/jmdns>
- **Google code scanner** (`com.google.android.gms:play-services-code-scanner`, ML Kit), used to read the
  pairing QR code. This one is **not open source**: it is a Google Play services component under Google's
  own terms (<https://developers.google.com/ml-kit/terms>), downloaded by Play services, not bundled in the
  APK. Phones without Google Play services cannot use the in-app scanner (they can still pair by comparing
  the 6-digit code, or open the QR code with the camera app).

"Material Design" and "Material You" are Google's names for its design system. Material Mic follows
that design language, is not made or endorsed by Google, and "Material" in its name refers to it.

## Rust libraries (receiver)

Used under their own licenses, all permissive (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense or CC0):
`tiny-skia` (software 2D drawing, BSD-3-Clause), `ab_glyph` (font outlines), `windows-sys` (Windows API),
`cpal` (audio output), `mdns-sd` (device discovery), `audiopus` (Opus, ISC; libopus is BSD-3-Clause),
`nnnoiseless` (BSD-3-Clause), `miniz_oxide` (squeezes the installer's payload), `p256`, `hkdf`, `aes-gcm`,
`sha2`, `hmac`, `serde`, `serde_json`, `anyhow`, `rand`, `qrcode`, `if-addrs`, and, only in the "-Strong"
build, `deep-filter-rt`, `tract` and `ndarray`. Their full license texts are in their own repositories and in
the crates downloaded by Cargo. The list was checked with `cargo metadata`: there is no GPL, LGPL or other
copyleft license among them.

## VB-CABLE

The virtual microphone on Windows is **VB-CABLE** by **VB-Audio Software**
(<https://vb-audio.com/Cable/>). It is **donationware**: free to use, and VB-Audio asks for support if you find
it useful; **professional or commercial use needs a license from VB-Audio**
(<https://vb-audio.com/Services/licensing.htm>). It is not part of this project and is not included in
Material Mic's files: when asked, the installer and the receiver download the official package from
vb-audio.com and open VB-Audio's own installer. VB-CABLE and VB-Audio are names and products of VB-Audio
Software; Material Mic is not affiliated with them.

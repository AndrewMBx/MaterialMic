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

## Rust libraries (receiver)

Used under their own licenses (MIT, Apache-2.0 or BSD): `tiny-skia` (software 2D drawing),
`ab_glyph` (font outlines), `windows-sys` (Windows API), `cpal` (audio output), `mdns-sd`
(device discovery), `audiopus`, `nnnoiseless`, `deep-filter-rt`, `tract`, `ndarray`, `p256`, `hkdf`, `aes-gcm`, `serde`, `serde_json`,
`anyhow`, `rand`. Their full license texts are in their own repositories and in the crates
downloaded by Cargo.

## Android libraries

Jetpack Compose, Material 3 (Material Design 3 Expressive) and AndroidX, by Google, Apache-2.0.

## VB-CABLE

The virtual microphone on Windows is **VB-CABLE** by VB-Audio Software. It is not part of this
project and is installed separately by the user: <https://vb-audio.com/Cable/>.

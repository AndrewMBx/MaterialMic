# Architecture (draft, 0.0.x)

This is a design sketch, not a specification. Anything marked **TBD** is undecided.

## Components

```
 Android app                         Windows receiver                    Windows apps
┌──────────────────┐   Wi-Fi/USB/BT  ┌─────────────────────┐  virtual   ┌────────────┐
│ capture (mic)    │ ──────────────▶ │ receive + decrypt   │  device    │ Discord,   │
│ Opus encode      │   encrypted     │ jitter buffer       │ ─────────▶ │ OBS, games │
│ foreground svc   │   audio frames  │ Opus decode         │            │ ...        │
│ M3 Expressive UI │                 │ output backend      │            └────────────┘
└──────────────────┘                 └─────────────────────┘
```

## Android app

- Kotlin + Jetpack Compose, Material 3 Expressive theme (check the current
  `androidx.compose.material3` release for the Expressive APIs before pinning a version).
- Microphone capture with `AudioRecord`, 48 kHz mono, in a foreground service of
  type `microphone` so capture continues with the screen off.
- Opus encoding, 20 ms frames (library choice **TBD**).
- Settings: gain, noise suppression, quality. All free.

## Connection

| Transport | Idea |
| --- | --- |
| Wi-Fi | UDP audio frames on the local network. Discovery via mDNS/NSD (service name **TBD**), so no IP typing. |
| USB | `adb reverse` or equivalent so no IP is needed. Requires USB debugging (**TBD**: look at AOA as an alternative). |
| Bluetooth | RFCOMM stream. Higher latency, but needs no shared network. |

### Pairing and privacy

- First connection: the PC shows a QR code holding the PC address, port and a one-time
  secret. The phone scans it.
- The shared secret derives a session key; audio frames are authenticated and encrypted
  (algorithm **TBD**, an AEAD such as AES-GCM or ChaCha20-Poly1305).
- The phone remembers the PC and reconnects automatically on the same network.
- Connecting over the open internet is out of scope for now; it would need a relay.

## Windows receiver

- Tray application: lists paired phones, shows status, level meter and settings.
- Stack **TBD** (candidates: .NET with WinUI or WinForms, or Tauri). Whatever is chosen
  must be able to open a WASAPI render stream on a chosen device.
- **Output backends**, selectable by the user:
  1. **VB-CABLE** (default). The receiver plays decoded audio into the "CABLE Input"
     render device; apps pick "CABLE Output" as their microphone. Not bundled.
  2. **Virtual Mic Driver** (experimental). Depends on whether audio can be fed into the
     virtual microphone. The stock driver documentation does not describe a way to do
     it, so this is research, not a promise.

## Driver

No driver is built in this project yet. See [`../driver/README.md`](../driver/README.md).

## Known pain points in existing apps, and the planned answer

| Pain point | Plan |
| --- | --- |
| Typing the IP every time | mDNS discovery, QR pairing, auto-reconnect |
| Drops, "connected but silent" | Heartbeats, reconnect with backoff, clear status in both apps |
| Delay and gaps | Jitter buffer, small fixed frame size, USB as the low-latency option |
| Paid volume / quality options and ads | All settings free, no ads |
| Three separate installs | One phone app plus one PC app |
| Dated interface | Material 3 Expressive |
| Battery drain | Foreground service tuned for low power, quality presets |

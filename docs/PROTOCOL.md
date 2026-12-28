# Material Mic protocol, version 1

One phone talks to one PC. The phone streams audio; both sides can change the settings
and stay in sync. Everything is encrypted with keys that only a paired phone and PC share.

All numbers are big-endian. `b64` is standard Base64. JSON is UTF-8.

## Roles and ports

- **PC (receiver)** listens on a TCP port (control) and a UDP port (audio), and announces
  itself with mDNS as `_materialmic._tcp.local.`. TXT records: `v=1`, `id=<pc id, 32 hex>`,
  `name=<computer name>`.
- **Phone (sender)** finds the PC with mDNS (Android `NsdManager`), connects over TCP, and
  sends audio over UDP to the port the PC names in `ready`.

Each device has a random 16-byte id, shown as 32 lowercase hex characters, created on first run.

## Control channel (TCP)

Frame: `u16 length` + `body`. Maximum body: 16 384 bytes.

- Before keys exist (pairing and `hello`/`welcome`), `body` is JSON.
- After `welcome`, `body` is `AES-256-GCM(key, nonce, plaintext = JSON)` followed by the
  16-byte tag, no additional data. The nonce is `00 00 00 00` + `u64 counter`, counted
  separately for each direction starting at 0. A frame that fails to decrypt closes the
  connection.

### Pairing (once per phone, needs the person to confirm a code)

Keys: P-256 (secp256r1). Public keys are 65-byte uncompressed points (`04 || X || Y`).
The shared secret `Z` is the 32-byte X coordinate of the ECDH result. Nonces are 16 random bytes.

1. phone → PC `{"t":"pair1","v":1,"id":…,"name":…,"commit":b64(SHA-256(pkA || nA))}`
2. PC → phone `{"t":"pair2","id":…,"name":…,"pk":b64(pkB),"n":b64(nB)}`
3. phone → PC `{"t":"pair3","pk":b64(pkA),"n":b64(nA)}`. The PC checks the commitment from step 1.
4. Both compute `transcript = pkA || pkB || nA || nB`, then:
   - `pairing_key = HKDF-SHA256(ikm = Z, salt = transcript, info = "mm1 pairing key", 32 bytes)`
   - `sas = u32(HKDF-SHA256(ikm = Z, salt = transcript, info = "mm1 sas", 4 bytes)) mod 1 000 000`,
     shown as 6 digits with leading zeros.
5. Each screen shows the code. If they match, the person confirms on both devices, and each side
   sends `{"t":"pair_ok"}` (or `{"t":"pair_no"}`). A side stores the other device's id,
   name and `pairing_key` once it has both sent and received `pair_ok`.

The phone commits to its key before it sees the PC's, so a device in the middle cannot pick keys
that make both codes match.

### Pairing by QR code (second way, no code to compare)

The PC (Add device) makes a *QR session*: a throwaway P-256 key, a 16-byte one-time `token`, valid for
120 seconds and 5 wrong tries. It shows a link as a QR code, so the phone's camera app (or the app's own
scanner) opens the Material Mic app on it:

`https://materialmic.pages.dev/p#` + base64url (no padding) of
`ver(1) || pc_id(16) || port(u16 BE) || n(1) || n × IPv4(4) || fp(16) || token(16) || name(UTF-8, rest)`
(at most 2 addresses and 16 bytes of name, so the code stays small). It is a web address on purpose: the
app claims it (Android App Links), so the camera opens the app directly; without the app the browser
opens a page that leads to the download. The offer is after the `#`, so it never reaches the website.
`materialmic://p/` + the same bytes is the app-only form, still read.
`fp` is the first 16 bytes of SHA-256 of the PC's throwaway public key. The phone tries the addresses in
turn and checks the key it receives against `fp`.

1. phone → PC `{"t":"pairq","id":…,"name":…,"pk":b64(pkA),"n":b64(nA),"mac":b64(HMAC-SHA256(token, "mm1 qr1" || pkA || nA))}`.
   The PC answers `{"t":"error","code":"qr_none"|"qr_expired"|"qr_wrong"}` if it has no code open, the code
   timed out or ran out of tries, or the mac is wrong. A code works once.
2. PC → phone `{"t":"pairq_wait"}`. Nothing is asked on the PC: the code on its screen was the yes.
3. PC → phone `{"t":"pairq2","id":…,"name":…,"pk":b64(pkB),"n":b64(nB),"mac":b64(HMAC-SHA256(key, "mm1 qr2" || transcript))}`
   with `transcript = pkA || pkB || nA || nB`,
   `key = HKDF-SHA256(ikm = Z, salt = pkA || pkB || nA || nB || token, info = "mm1 pairing key qr", 32 bytes)`.
4. The phone checks `SHA-256(pkB)[..16] == fp` and the mac, then sends `{"t":"pair_ok"}`; both store `key`.

The token proves the phone saw the screen (that is the PC's yes) and the fingerprint proves the PC is the
one that showed it, so no digits are compared and nobody confirms anything. The pairing key is the same kind as in the code flow: sessions work as below.

### Pairing from the PC (the PC finds the phone)

A phone on its "add a PC" screen announces itself like a ready phone (see *Waking the phone*), with the
extra TXT record `pair=1` and `name` = the device's own name (its user-visible name, not the model code).
The PC's "add device" window lists those phones; picking one is the PC's yes:

1. PC connects to the phone's port. The phone sends `{"t":"challenge",…}` (as for waking; unused here).
2. PC → phone `{"t":"invite","pc":<pc id>,"name":<pc name>,"port":<control port>}`. The PC remembers the
   phone's id for 120 seconds.
3. The phone asks its person "pair with <pc name>?" (and should check that the invitation comes from the
   address of a PC it saw with that id). It answers `{"t":"ok"}` on yes, `{"t":"error","code":"declined"}`
   on no, then on yes connects to `port` and runs the ordinary pairing (`pair1`…`pair3`).
4. Because the phone was picked, the PC does not ask again and answers `pair_ok` at once.

### Pairing without the code on screen

The ordinary pairing no longer shows the 6 digits to either person: the PC shows the phone's name and
the person allows or refuses there; the phone only waits. (The digits are still derived, `pairing_secrets`,
and a client may still show them.) What it gives up: someone on the same network who sits between the two
during that one moment is not caught by a comparison, so the PC's yes is what protects it.

### Session (every connection after pairing)

1. phone → PC `{"t":"hello","v":1,"id":<phone id>,"n":b64(nA)}`; it may also carry `"wake":<port>`
   (the port of its "ready" listener, when it is listening), which the PC keeps with the address
   the connection came from, to wake the phone later without searching the network
2. PC → phone `{"t":"welcome","id":<pc id>,"n":b64(nB)}`, or `{"t":"error","code":"unknown_device"}`
3. Both derive keys from `prk = HKDF-Extract(salt = nA || nB, ikm = pairing_key)`, then
   `HKDF-Expand(prk, info, 32)` with these `info` strings:
   `"mm1 phone-to-pc"`, `"mm1 pc-to-phone"` (control keys) and `"mm1 audio"` (audio key).
   From here on every frame is encrypted. A correct first frame proves the other side has the key.
4. phone → PC `{"t":"stream","codec":"opus"|"pcm16","channels":1|2,"rate":48000,"frame_ms":20}`
   (`channels` is optional and defaults to 1; 2 means stereo, left and right interleaved)
5. PC → phone `{"t":"ready","udp":<port>,"sid":<u32>}`

### USB (Android's USB tethering)

Nothing changes in the protocol: the tether is an IP network between the two. It is not a `Network` on the
phone and mDNS does not reach over it reliably, so when a USB tether interface is up (`rndis*`, `ncm*`,
`usb*`) the phone knocks on every address of its subnet at the PC's last known port (learnt when pairing by QR code or on an earlier connection), and
takes the one whose `welcome` carries the paired PC's id. Its sockets must not be bound to the Wi-Fi
network. Windows may treat the tether as a public network: the firewall has to allow the program there.

To list a PC it never met, the phone sends the UDP datagram `materialmic?` to port 47801 of every
address of the tether's subnet; the receiver answers with `{"id":…,"name":…,"port":…}`. Pairing is then
the usual one (`pair1`), confirmed on the PC. The same pairing works over Bluetooth with a bonded computer.

### Bluetooth (RFCOMM)

The PC registers an RFCOMM service named `MaterialMic` with the UUID
`b17d2dd0-d981-4109-923a-c72238214b71`. The phone, already paired with the PC in the app **and** bonded
with it in the system's Bluetooth settings, connects to that service. The control channel, the handshake
and every message are the same as over TCP, with two differences:

- `stream` carries `"link":"bt"` (codec `opus`); `ready` answers with `"udp":0`.
- Audio goes on the same stream: a frame whose `u16 length` has the top bit (`0x8000`) set. The other 15
  bits are the length, and the body is exactly what would have been the UDP datagram (header and sealed
  audio). These frames do not use the control channel's nonce counter.

### Messages while connected

| Message | From | Meaning |
| --- | --- | --- |
| `{"t":"state", …}` | phone | The full state: sent after `ready` and whenever something changes. |
| `{"t":"set", …}` | PC | Change only the fields present. The phone applies them and replies with `state`. |
| `{"t":"link","delay_ms":…,"lost":…,"jitter":…}` | PC | How the link is doing (the delay the PC keeps, packets lost, jitter in ms): about once a second. The phone shows it on Home. |
| `{"t":"fx_all", …}` | phone | The phone's whole audio treatment settings (the fields of `fx`): sent on connecting, and when a ready-made voice is chosen. The settings live on the phone; the PC only does the treatment. |
| `{"t":"fx_get"}` | phone | For a phone with no settings saved yet: asks the PC to tell its own. |
| `{"t":"fx", …}` | PC | The audio treatment as the PC has it: sent once the phone has sent `fx_all`, `fx_get` or `fx_set`, and whenever it changes (on the PC's own screen or by the phone). The phone keeps it. |
| `{"t":"fx_set","k":…,"v":…}` | phone | Change one thing of the treatment (see below). |
| `{"t":"ping"}` / `{"t":"pong"}` | phone / PC | Every 3 s. No message for 10 s means the link is dead. |
| `{"t":"bye"}` | either | Closing on purpose. |

`state` fields: `muted` (bool), `pc_volume` (bool: the PC applies the volume, also below 100%, after the noise suppression; false or
absent: the phone applies it below 100% and the PC only adds above), `muted_at` (milliseconds since 1970 of the last change of the mute, on
the phone or asked by the PC; 0 if never), `volume` (number, 1.0 = unchanged, 0 to 2),
`echo`, `noise`, `gain` (bool, whether the effect is on), `can` (`{"echo":bool,"gain":bool,"stereo":bool}`,
what the phone offers), `mic` (id or `null` for automatic), `mics` (`[{"id":int,"label":text}]`),
`stereo` (bool, use both built-in microphones as left and right), `low_latency` (bool, send raw audio
instead of Opus).
`bitrate` (int, Opus bitrate in kbps for the whole stream, 0 = automatic, 32 kbps per channel).
`set` accepts `muted`, `volume`, `echo`, `noise`, `gain`, `mic`, `stereo`, `low_latency`, `bitrate`.

`A `set` that carries `muted` may also carry `at`: when the PC changed the mute while no phone was
connected (sent right after `ready`). The phone applies it only if `at` is later than its own
`muted_at`, so the last change wins wherever it was made. Without `at` it applies at once.

`fx` fields: `on` (the whole treatment), `strength` (0 to 1, how much of the noise suppression is kept), `hp` and `hp_hz`
(rumble filter, 40 to 300 Hz), `gate` and `gate_db` (-80 to -10), `comp` and `comp_amt` (0 to 1), `eq` (the five gains of the
simple equalizer in dB, or `null` when the PC's bands were made in the equalizer page) and `voice` (the ready-made voice in use,
0 to 3, or -1), `eq_on`, `gate_auto` and `gate_margin` (the automatic gate's margin in dB). `fx_set` carries `k` (one of those names, or `eq_flat`), `v` (the new value) and, for `eq`, `i` (the band, 0 to
4); `voice` with -1 takes the voice back. The PC keeps every value in range and ignores what it does not know. Old phones
ignore `fx`; old PCs ignore `fx_set`.

Since 0.1.1 `fx` and `fx_all` also carry everything the PC's advanced page has: `bands` (up to 8 of
`{"kind":"Bell"|"LowShelf"|"HighShelf"|"HighPass"|"LowPass"|"Notch","hz":…,"gain":…,"q":…,"on":…}`; in `fx_all` they win over
`eq`), `gate_attack`, `gate_hold`, `gate_release` (ms), `gate_range` (dB), `comp_threshold` (dB), `comp_ratio`, `comp_attack`,
`comp_release` (ms) and `comp_makeup` (dB, or `null` to work it out; when `comp_ratio` is in `fx_all`, `comp_amt` is ignored).
`fx_set` accepts those names, `eq_on`, `gate_auto`, `gate_margin`, `band` (`i` and the band as `v`; adding or removing bands is an
`fx_all`), and for the saved settings `save`, `update`, `delete` and `rename` (`part`: `Eq`, `Gate`, `Comp` or
`All`; `i`; the new name as `v`). A PC whose `fx` has no `bands` is an older one.

`noise` is noise suppression done **by the PC** (RNNoise), not by the phone: the phone only keeps
the setting and the PC cleans the audio when it is on. `echo` and `gain` use the phone's own
effects. The phone also reports `level` (`[left, right]`, 0 to 1) in `state` while capturing,
at most 5 times a second, so the PC can show a meter.

## Audio (UDP)

One datagram per frame (20 ms, 48 kHz, mono), from the phone to the PC.

```
byte 0      version (1)
byte 1      kind (0 = audio)
bytes 2-5   sid, from `ready`
bytes 6-13  counter, starts at 0, +1 per frame
bytes 14-   AES-256-GCM(audio key, nonce = sid || counter, aad = bytes 0-13, plaintext = payload) + 16-byte tag
```

Payload is one Opus packet (`opus`) or little-endian 16-bit samples (`pcm16`: used if the phone
cannot encode Opus, or when low latency is on). Raw packets are short (at most 1 KiB) so they fit in
one network packet: 10 ms mono, 5 ms stereo. Each datagram has its own counter value. Stereo
samples are interleaved left, right. The PC drops packets that fail authentication, are older than the
frame it is playing, or repeat a counter. A missing counter makes the PC conceal one frame.

## Waking the phone from the PC (optional)

A phone that has "Ready for the PC" turned on announces `_materialmic-phone._tcp.local.` with
mDNS: instance name = the phone id, port = a TCP port that only answers wake-up calls, TXT
`v=1`, `id`, `name`. A paired PC can ask it to connect, without anyone touching the phone:

1. PC connects to that port. The phone sends (plaintext JSON, same framing as the control
   channel) `{"t":"challenge","n":<16 random bytes, base64>}`.
2. PC answers `{"t":"wake","pc":<pc id>,"port":<its control port>,"mac":<base64>}` where
   `mac = HMAC-SHA256(wake key, challenge || pc id || phone id || port as 2 bytes big-endian)` and
   `wake key = HKDF-SHA256(pairing key, salt = empty, info = "mm1 wake", 32 bytes)`.
3. If the PC is paired and the mac is right, the phone answers `{"t":"ok"}`, starts capturing and
   opens the normal control connection to the address the call came from, at `port`. Otherwise it
   answers `{"t":"error","code":"denied"}`.

Both sides keep their port between runs (the PC in its settings, the phone in its preferences,
when the port is free), so an address remembered from the last connection (`ip:port`) is usually
still right after either program restarted. The PC tries the remembered address of the phone's
listener first and falls back to the mDNS search; the phone does the same with the PC's.

`bye` may carry `"why":"user"` when the person pressed Disconnect on the PC; the phone then stops
and does not reconnect by itself. A plain `bye` (the PC is closing) lets the phone try again later.

The phone may stop sending audio while it is muted for a long time. Counters continue where they
stopped, so the PC sees a pause, not loss.

The challenge makes every call single-use, so a recorded call cannot be replayed. The call
carries no audio and no secret. When the PC later says `bye`, a phone that was woken this way goes
back to waiting.

## Open points

- USB (`adb reverse`) and Bluetooth carry the same frames; only the transport changes.
- Batching two frames per datagram to save phone radio wake-ups.

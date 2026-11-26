# android/

The Material Mic phone app: Kotlin, Jetpack Compose and Material 3 Expressive.

## What it does

- Captures the microphone in a foreground service (`microphone` type), so it keeps going with the
  screen off, and sends it to the PC over Wi-Fi, encrypted (see [`../docs/PROTOCOL.md`](../docs/PROTOCOL.md)).
- Finds the PC on the network (mDNS) and pairs with a QR code or a 6-digit code; reconnects by itself.
- *Ready for the PC*: waits without recording and starts when a paired PC asks to connect.
- Input selection (automatic, built-in, wired/USB/Bluetooth microphones), capture mode and microphone
  direction; echo cancellation, noise suppression and automatic gain where the phone offers them.
- The voice (noise cleaning, equalizer, gate, compressor, even volume) with ready-made and saved
  settings, kept on the phone and in sync with the PC.
- A level meter, a floating dock to move between pages, and a Background page that asks Android to let
  Material Mic run unrestricted. Portuguese and English.

Needs Android 11 (API 30) or newer. USB and Bluetooth connections do not exist yet. See
[`../docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md).

## Open it in Android Studio

1. Open the `android/` folder (not the repository root) as the project.
2. Let Gradle sync. The wrapper downloads Gradle 9.6.0; JDK 17 or newer is needed
   (Android Studio's bundled JDK works). The Android Gradle Plugin 9.4 needs a recent
   Android Studio; if it asks you to update, do that first.
3. Run the `app` configuration on a phone with USB debugging on.

## Updating

Builds are signed with one fixed key, so a new APK installs over the old one and keeps your settings.
(For now that key is the standard Android debug key kept in `app/debug.keystore`; a private release
key is planned, and moving to it will need one uninstall and reinstall.)

## Builds on GitHub

Every push to `main` that touches `android/` runs the **Android CI** workflow, which builds the APK and
publishes it as `MaterialMic.apk` on the test-build page (the `nightly` pre-release).

## Versions

Android Gradle Plugin 9.4.0, Gradle 9.6.0, Kotlin 2.3.0, Material 3 1.5.0-beta02
(the Expressive APIs are internal in the stable 1.4.0), `compileSdk` 37, `minSdk` 30.
Compose libraries are pulled in at the versions Material 3 requires.

# android/

The Material Mic phone app: Kotlin, Jetpack Compose and Material 3 Expressive.

## Status (0.0.12)

What exists:

- Foreground service (`microphone` type) that keeps capturing with the screen off.
- Input selection: automatic (an external microphone if connected, otherwise the
  built-in one), or a specific device. Lists wired and USB microphones too.
- Capture mode (Android audio source) and an experimental microphone direction, which
  can help on phones with several built-in microphones.
- Toggles for echo cancellation, noise suppression and automatic gain; the ones the
  phone does not offer are hidden, with a note.
- *Ready for the PC*: waits without recording and starts when a paired PC asks to connect.
- A level meter, a floating dock to move between pages, and a Background page that
  asks Android to let only Material Mic run unrestricted and shows whether it did.

Sending audio to the PC works over Wi-Fi (see [`../docs/PROTOCOL.md`](../docs/PROTOCOL.md)).
USB and Bluetooth do not exist yet. See [`../docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md).

## Open it in Android Studio

1. Open the `android/` folder (not the repository root) as the project.
2. Let Gradle sync. The wrapper downloads Gradle 9.6.0; JDK 17 or newer is needed
   (Android Studio's bundled JDK works). The Android Gradle Plugin 9.4 needs a recent
   Android Studio; if it asks you to update, do that first.
3. Run the `app` configuration on a phone with USB debugging on.

If the sync or build fails, copy the error message and send it along.

## Updating

From 0.0.4 on, builds are signed with the same key, so you can install a new APK over the
old one. Do not uninstall in between if you want to keep your settings.

## Builds on GitHub

Every push to `main` that touches `android/` runs the **Android CI** workflow, which
builds the debug APK. Download it from the run's *Artifacts* section.

## Versions

Android Gradle Plugin 9.4.0, Gradle 9.6.0, Kotlin 2.3.0, Material 3 1.5.0-beta02
(the Expressive APIs are internal in the stable 1.4.0), `compileSdk` 37, `minSdk` 30.
Compose libraries are pulled in at the versions Material 3 requires.

# android/

The Material Mic phone app: Kotlin, Jetpack Compose and Material 3 Expressive.

## Status (0.0.2)

What exists:

- Foreground service (`microphone` type) that keeps capturing with the screen off.
- Input selection: automatic (an external microphone if connected, otherwise the
  built-in one), or a specific device. Lists wired and USB microphones too.
- Capture mode (Android audio source) and an experimental microphone direction, which
  can help on phones with several built-in microphones.
- Toggles for echo cancellation, noise suppression and automatic gain, with a note when
  the phone does not offer them.
- A level meter and a shortcut to the battery settings.

What does not exist yet: sending audio to the PC (discovery, pairing, transports,
Opus). See [`../docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md).

## Open it in Android Studio

1. Open the `android/` folder (not the repository root) as the project.
2. Let Gradle sync. The wrapper downloads Gradle 8.14.3; JDK 17 or newer is needed
   (Android Studio's bundled JDK works).
3. Run the `app` configuration on a phone with USB debugging on.

If the sync or build fails, copy the error message; the project was written without
being compiled locally, so small fixes are expected.

## Builds on GitHub

Every push to `main` that touches `android/` runs the **Android CI** workflow, which
builds the debug APK. Download it from the run's *Artifacts* section.

## Versions

Android Gradle Plugin 8.13.0, Kotlin 2.2.20, Compose BOM 2025.09.00 (Material 3 1.4.0),
`compileSdk` 36, `minSdk` 30.

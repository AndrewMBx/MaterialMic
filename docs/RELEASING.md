# Releasing

## The short version

```
scripts/release.sh 0.1.0
```

That is all. Before it, write what changed under `## [Unreleased]` in `CHANGELOG.md`. The script puts the
version in the phone app and the Windows app (they share one number), turns the notes into the section of
that version, commits, tags `v0.1.0` and pushes. GitHub then builds everything and publishes the release.
`scripts/release.sh 0.1.0 --dry-run` shows what it would do without changing anything.

## What a release has

Every release is one page on GitHub with the downloads on top, then *What's new*, then the other files:

| File | What it is |
| --- | --- |
| `MaterialMic-Setup.exe` | **Windows installer** (the one most people want). It has the switch for the stronger noise removal. |
| `MaterialMic.apk` | **Android app**. |
| `MaterialMic-Receiver.exe` | The Windows app without the installer (runs from any folder). |
| `MaterialMic-Receiver-Strong.exe` | The Windows app with the experimental stronger noise removal. The installer and *Audio > Cleaning* fetch it from the release; nobody has to pick it by hand. |
| `SHA256SUMS.txt` | Checksums of the files above. The apps check them before installing anything they download. |

The file names never contain the version, so these links always give the newest release:

- `https://github.com/AndrewMBx/MaterialMic/releases/latest/download/MaterialMic-Setup.exe`
- `https://github.com/AndrewMBx/MaterialMic/releases/latest/download/MaterialMic.apk`

GitHub's "latest" ignores pre-releases (`0.0.x` and anything with a `-`, like `0.2.0-rc1`, are marked
pre-release), and so do the update checks in both apps.

## Branches and test builds

- **`main`** is where the work lives and what people see on GitHub.
- Every push to `main` or `dev` builds and tests, and updates **one** test page on GitHub, the pre-release called
  *Test build (newest from main, not a release)* (tag `nightly`). It holds the newest Windows installer, the
  Windows receivers and the Android APKs, to try a change on a real PC and phone. It is not a release and is
  replaced all the time. A release is always a page named *Material Mic X.Y.Z*.
- A release is a tag on `main`. Releases are never deleted or replaced. Bigger or riskier work can live in a
  `feature/...` branch and be merged when it is ready.

## What the script does, step by step

If you ever need to do it by hand:

1. Same version in `android/app/build.gradle.kts` (`versionName`, and `versionCode` + 1) and in
   `windows-receiver/Cargo.toml` (and the package entry in `Cargo.lock`).
2. `## [0.1.0] - date` section in `CHANGELOG.md` (it becomes the notes).
3. `git commit`, `git tag -a v0.1.0 -m "Material Mic 0.1.0"`, `git push origin main v0.1.0`.

The workflow (`.github/workflows/release.yml`) refuses to publish if the tag, the Android version, the
Windows version and the changelog do not agree, or if one of the files was not built.

## Android signing key

Update-over-update installs only work if every release is signed with the same key, so keep it safe and
never lose it (a lost key means everybody has to uninstall and reinstall).

1. Make it once, on your computer:
   `keytool -genkeypair -v -keystore materialmic-release.jks -alias materialmic -keyalg RSA -keysize 4096 -validity 36500`
2. Store the file somewhere private and backed up (not in the repository).
3. Add these repository secrets (*Settings, Secrets and variables, Actions*): `ANDROID_KEYSTORE_BASE64`
   (`base64 -w0 materialmic-release.jks`), `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`,
   `ANDROID_KEY_PASSWORD`.
4. Put the new certificate's SHA-256 (`keytool -list -v -keystore materialmic-release.jks`) in
   `site/.well-known/assetlinks.json`, so the QR links keep opening the app.

The Android CI signs the nightly APK with the same key (pushes to `main` and `dev` only), so an install can
change between the releases and the nightly.

Without the secrets, the release workflow still works but signs with the public debug key and warns.

## Windows signing

The Windows files are not signed with a certificate yet, so SmartScreen warns about an unknown publisher
until the program has a reputation. Free code signing for open source exists (for example the SignPath
Foundation); it can be added to the release workflow later.

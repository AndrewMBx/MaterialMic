# Releasing

## Branches

- **`main`** is what is released: the code of the newest version, and what people see on GitHub.
- **`dev`** is where the work happens. Every push to `dev` builds and tests, and replaces two test
  pre-releases, `nightly-windows` and `nightly-android` (for trying a change; not releases).
- To release, merge `dev` into `main` (a pull request is fine), then tag the merge (below). Releases are
  never deleted or replaced; the nightly ones are.
- Bigger or riskier changes can live on their own branch (`feature/...`) and be merged into `dev`.

## Making a release

A release is a git tag. Pushing a tag like `v0.1.0` runs
[`.github/workflows/release.yml`](../.github/workflows/release.yml), which builds the phone app and the
Windows files and publishes them together in one GitHub release.

## Steps

1. Set the same version in `android/app/build.gradle.kts` (`versionName`, and raise `versionCode`) and in
   `windows-receiver/Cargo.toml` (and `Cargo.lock`). The workflow stops if they differ from the tag.
2. Add a `## [0.1.0] - date` section to `CHANGELOG.md`: it becomes the release notes.
3. Tag and push: `git tag v0.1.0 && git push origin v0.1.0`.
4. The release has `MaterialMic-Setup.exe`, `MaterialMic-Receiver.exe`, `MaterialMic-Receiver-Strong.exe` (what the installer downloads when *Stronger noise removal* is on),
   `MaterialMic.apk` and `SHA256SUMS.txt`. Versions `0.0.x` and anything with a `-` (for example
   `0.2.0-rc1`) are marked pre-release.

The file names never contain the version, so these links always give the newest full release:
`https://github.com/AndrewMBx/MaterialMic/releases/latest/download/MaterialMic-Setup.exe` (and
`MaterialMic.apk`). GitHub's "latest" ignores pre-releases.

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

Without the secrets, the release workflow still works but signs with the public debug key and warns.

## Windows signing

The Windows files are not signed with a certificate yet, so SmartScreen warns about an unknown publisher
until the program has a reputation. Free code signing for open source exists (for example the SignPath
Foundation); it can be added to the release workflow later.

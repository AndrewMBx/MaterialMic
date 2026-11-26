#!/usr/bin/env bash
# Puts the files of a build from main into the ONE test-build page ("nightly" pre-release).
#   .github/scripts/test-build.sh <file>...
# The Windows and the Android build both call it, so the page has the files of both. It is not a
# release: the real ones are the v0.x.y pages.
set -euo pipefail
tag=nightly
title="Test build (newest from main, not a release)"
notes=$(cat <<'TXT'
**This is a test build, not a release.** It is the newest work from the `main` branch and is replaced by every change, so it may be unfinished. To just use Material Mic, get the [latest release](../../releases/latest) instead.

| File | What it is |
| --- | --- |
| `MaterialMic-Setup.exe` | Windows installer of this build |
| `MaterialMic.apk` | Android app of this build |
| `MaterialMic-debug.apk` | Android app of this build as a separate "debug" app (can sit beside the other one) |
| `MaterialMic-Receiver.exe` | Windows app without the installer |
| `MaterialMic-Receiver-Strong.exe` | Windows app with the experimental stronger noise removal |
| `SHA256SUMS.txt` | Checksums of the Windows files |
TXT
)
# Whoever gets here first makes the page (the other build may be doing the same right now).
if ! gh release view "$tag" >/dev/null 2>&1; then
  gh release create "$tag" --prerelease --target "$GITHUB_SHA" --title "$title" --notes "$notes" || true
fi
gh release view "$tag" >/dev/null
gh release edit "$tag" --prerelease --title "$title" --notes "$notes" >/dev/null
# The page points at the newest commit.
gh api -X PATCH "repos/$GITHUB_REPOSITORY/git/refs/tags/$tag" -f sha="$GITHUB_SHA" -F force=true >/dev/null 2>&1 || true
gh release upload "$tag" "$@" --clobber

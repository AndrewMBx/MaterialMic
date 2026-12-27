#!/usr/bin/env bash
# Makes a release in one go:  scripts/release.sh 0.1.0
#
#   1. checks that you are on main (or dev, for a release candidate), up to date and clean
#   2. puts the version in the Android app, the Windows app and CHANGELOG.md
#      (the notes you wrote under "## [Unreleased]" become the section of this version)
#   3. commits, tags v0.1.0 and pushes: GitHub builds and publishes the release
#
# Both apps share one version number. Use  --dry-run  to see what would change without touching anything.
set -euo pipefail
cd "$(dirname "$0")/.."

dry=0
version=""
for arg in "$@"; do
  case "$arg" in
    --dry-run) dry=1 ;;
    -*) echo "unknown option $arg"; exit 2 ;;
    *) version="${arg#v}" ;;
  esac
done
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$ ]] || { echo "usage: scripts/release.sh X.Y.Z [--dry-run]"; exit 2; }

gradle=android/app/build.gradle.kts
cargo=windows-receiver/Cargo.toml
lock=windows-receiver/Cargo.lock
today=$(date +%F)

say() { printf '  %s\n' "$*"; }
fail() { echo "error: $*" >&2; exit 1; }

# 1. The place to release from: main, or dev for a release candidate (X.Y.Z-rcN).
branch=$(git rev-parse --abbrev-ref HEAD)
case "$branch" in
  main) ;;
  dev) [[ "$version" == *-* ]] || fail "only release candidates (like 0.1.1-rc1) come out of dev" ;;
  *) fail "switch to the main branch first (or dev, for a release candidate)" ;;
esac
[ -z "$(git status --porcelain)" ] || fail "there are changes that are not committed"
git fetch -q origin "$branch"
[ "$(git rev-parse HEAD)" = "$(git rev-parse "origin/$branch")" ] || fail "$branch is not the same as origin/$branch (pull or push first)"
git rev-parse -q --verify "refs/tags/v$version" >/dev/null && fail "v$version already exists"

# 2. The notes.
if grep -q "^## \[$version\]" CHANGELOG.md; then
  have_notes=1
elif [ -n "$(awk '/^## \[Unreleased\]/{on=1; next} /^## \[/{on=0} on && NF' CHANGELOG.md)" ]; then
  have_notes=0
else
  fail "write what changed under \"## [Unreleased]\" in CHANGELOG.md first"
fi

old_android=$(grep -m1 versionName "$gradle" | sed 's/.*"\(.*\)".*/\1/')
old_code=$(grep -m1 versionCode "$gradle" | sed 's/[^0-9]//g')
old_windows=$(grep -m1 '^version' "$cargo" | sed 's/.*"\(.*\)".*/\1/')
echo "Version $version  (Android $old_android -> $version, code $old_code -> $((old_code + 1)); Windows $old_windows -> $version)"
[ "$have_notes" = 1 ] && say "CHANGELOG already has a section for $version" || say "CHANGELOG: [Unreleased] becomes [$version] - $today"
if [ "$dry" = 1 ]; then echo "dry run: nothing changed"; exit 0; fi

sed -i "s/versionName = \".*\"/versionName = \"$version\"/; s/versionCode = [0-9]*/versionCode = $((old_code + 1))/" "$gradle"
sed -i "0,/^version = \".*\"/s//version = \"$version\"/" "$cargo"
# The lock file names the package too.
awk -v v="$version" '/^name = "materialmic-receiver"$/ {print; getline; sub(/"[^"]*"/, "\"" v "\""); print; next} {print}' "$lock" > "$lock.tmp" && mv "$lock.tmp" "$lock"
if [ "$have_notes" = 0 ]; then
  sed -i "s/^## \[Unreleased\].*/## [Unreleased]\n\n## [$version] - $today/" CHANGELOG.md
fi

# 3. Send it.
git add "$gradle" "$cargo" "$lock" CHANGELOG.md
git commit -q -m "Release $version"
git tag -a "v$version" -m "Material Mic $version"
git push origin "$branch" "v$version"
echo "Pushed v$version. Follow it at https://github.com/AndrewMBx/MaterialMic/actions"

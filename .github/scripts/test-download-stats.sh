#!/usr/bin/env bash
# Tests of download-stats.sh with made-up answers of GitHub's releases API. Usage: test-download-stats.sh
set -euo pipefail
script="$(cd "$(dirname "$0")" && pwd)/download-stats.sh"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
check() { # name expected actual
  if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: expected $2, got $3"; fail=1; fi
}
# release <tag> <draft> <id of the installer> <its count> <id of the apk> <its count>
release() {
  jq -n --arg t "$1" --argjson d "$2" --argjson si "$3" --argjson sc "$4" --argjson ai "$5" --argjson ac "$6" '
    { tag_name: $t, draft: $d, assets: [
      { id: $si, name: "MaterialMic-Setup.exe", download_count: $sc },
      { id: $ai, name: "MaterialMic.apk", download_count: $ac },
      { id: ($si + 1000), name: "MaterialMic-Receiver.exe", download_count: 99 },
      { id: ($si + 2000), name: "SHA256SUMS.txt", download_count: 99 } ] }'
}
run() { # a list of releases (JSON objects on stdin) -> the stats folder is $work/s
  jq -s . > "$work/in.json"
  MM_RELEASES_JSON="$work/in.json" bash "$script" "$work/s" > /dev/null
}
read_n() { jq -r "$1" "$work/s/downloads.json"; }
mkdir -p "$work/s"

# 1. The first look with nothing before starts at 0, whatever the counters say (the maker's own downloads).
{ release v1 false 1 5 2 7; } | run
check "starts at 0 windows" 0 "$(read_n .windows)"
check "starts at 0 android" 0 "$(read_n .android)"

# 2. What grows is added, and the files that are not the installer or the app are never counted.
{ release v1 false 1 8 2 8; } | run
check "growth windows" 3 "$(read_n .windows)"
check "growth android" 1 "$(read_n .android)"
check "total" 4 "$(read_n .total)"

# 3. A new release counts from 0, all of its counter.
{ release v1 false 1 8 2 8; release v2 false 11 2 12 1; } | run
check "new release windows" 5 "$(read_n .windows)"
check "new release android" 2 "$(read_n .android)"

# 4. An old release deleted loses nothing.
{ release v2 false 11 2 12 1; } | run
check "deleted keeps windows" 5 "$(read_n .windows)"
check "deleted keeps android" 2 "$(read_n .android)"

# 5. A list that comes back incomplete once, then complete again, counts nothing twice.
{ release v1 false 1 8 2 8; release v2 false 11 3 12 1; } | run
check "comeback windows" 6 "$(read_n .windows)"
check "comeback android" 2 "$(read_n .android)"
{ release v2 false 11 3 12 1; } | run
check "nothing new" 6 "$(read_n .windows)"

# 6. A counter that goes down adds nothing, and is not counted again when it comes back up.
{ release v2 false 11 1 12 1; } | run
check "down adds nothing" 6 "$(read_n .windows)"
{ release v2 false 11 3 12 1; } | run
check "back up adds nothing" 6 "$(read_n .windows)"

# 7. Drafts do not count.
{ release v3 true 21 50 22 50; } | run
check "draft" 6 "$(read_n .windows)"

# 8. The nightly build is apart: its files (with the debug app) go in its own totals, not in the total.
jq -n '{ tag_name: "nightly", draft: false, assets: [
  { id: 31, name: "MaterialMic-Setup.exe", download_count: 0 },
  { id: 32, name: "MaterialMic.apk", download_count: 0 },
  { id: 33, name: "MaterialMic-debug.apk", download_count: 0 } ] }' > "$work/n0.json"
{ release v2 false 11 3 12 1; cat "$work/n0.json"; } | run
jq -n '{ tag_name: "nightly", draft: false, assets: [
  { id: 31, name: "MaterialMic-Setup.exe", download_count: 2 },
  { id: 32, name: "MaterialMic.apk", download_count: 1 },
  { id: 33, name: "MaterialMic-debug.apk", download_count: 1 } ] }' > "$work/n1.json"
{ release v2 false 11 3 12 1; cat "$work/n1.json"; } | run
check "nightly windows" 2 "$(read_n .nightly.windows)"
check "nightly android" 2 "$(read_n .nightly.android)"
check "nightly not in total" 8 "$(read_n .total)"

# 9. A hand-made number to take away (the maker's own downloads) comes off what is shown, never below 0.
echo '{"windows":1,"android":50}' > "$work/s/baseline.json"
{ release v2 false 11 3 12 1; } | run
check "baseline windows" 5 "$(read_n .windows)"
check "baseline android floor" 0 "$(read_n .android)"

# 10. Moving from the old way (sum of counters, baseline taken away, nightly.json): what was shown is kept and what
# grew since the last look is added.
rm -rf "$work/o"; mkdir "$work/o"
echo '{"updated":"2026-12-07","windows":2,"android":2,"total":4,"nightly":{"windows":1,"android":3},"history":[{"d":"2026-12-07","w":2,"a":2,"nw":1,"na":3}]}' > "$work/o/downloads.json"
echo '{"windows":8,"android":8}' > "$work/o/baseline.json"
echo '{"windows":1,"android":3,"seen":{"31":0,"32":0,"33":0}}' > "$work/o/nightly.json"
# counters at the last look added up to 8+2 = 10 (windows) and 10 (android); now 12 and 11.
{ release v1 false 1 7 2 6; release v2 false 11 5 12 5; } | { jq -s . > "$work/in.json"; MM_RELEASES_JSON="$work/in.json" bash "$script" "$work/o" > /dev/null; }
check "migration windows" 4 "$(jq -r .windows "$work/o/downloads.json")"
check "migration android" 3 "$(jq -r .android "$work/o/downloads.json")"
check "migration nightly kept" 1 "$(jq -r .nightly.windows "$work/o/downloads.json")"
check "migration baseline cleared" 0 "$(jq -r .windows "$work/o/baseline.json")"
test ! -f "$work/o/nightly.json" && echo "ok   old nightly.json gone" || { echo "FAIL old nightly.json still there"; fail=1; }

# 11. A wrong answer from GitHub (not a list) writes nothing.
echo '{"message":"Bad credentials"}' > "$work/bad.json"
before=$(cat "$work/s/downloads.json")
if MM_RELEASES_JSON="$work/bad.json" bash "$script" "$work/s" > /dev/null 2>&1; then echo "FAIL a bad answer was accepted"; fail=1; else echo "ok   bad answer refused"; fi
check "bad answer changes nothing" "$before" "$(cat "$work/s/downloads.json")"

exit $fail

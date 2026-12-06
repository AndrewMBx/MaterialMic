#!/usr/bin/env bash
# Writes the download numbers (by Windows and Android) of the public releases into downloads.json, with a
# history of one line per day. Usage: download-stats.sh <folder holding baseline.json and downloads.json>
#
# GitHub counts every download of every file, whoever it is (the person who makes the app included) and also
# the updaters' downloads. baseline.json holds what to take away (the first run sets it to the numbers of
# that day, so the numbers start at 0 when the app goes public); edit it by hand to change that.
# The nightly test build is kept apart (nightly.json, see below) and not in the total, and neither is anything the apps fetch by themselves: only the files a
# person downloads to install (the Windows installer and the Android app). The receiver and the strong receiver
# (fetched by the installer's switch, by "install strong" and by the update without the installer) and
# SHA256SUMS.txt (fetched along with each of them) would make one install count two or three times.
set -euo pipefail
dir="${1:?folder}"
repo="${GITHUB_REPOSITORY:-AndrewMBx/MaterialMic}"
cd "$dir"

gh api --paginate "repos/$repo/releases?per_page=100" | jq -s 'add // []' > releases.json
sum() { jq --arg file "$1" '[.[] | select(.tag_name != "nightly" and .draft == false) | .assets[] | select(.name == $file) | .download_count] | add // 0' releases.json; }
win_total=$(sum MaterialMic-Setup.exe)
and_total=$(sum MaterialMic.apk)

# The nightly test build is rebuilt on every push: its files are new each time (a new id, a count back at 0). So
# each file is followed by its id: what counts is how much its count grew since the last look, added to a running
# total kept in nightly.json (downloads between the last look and a rebuild are lost: up to six hours of them). The
# first run only takes note of the counts, so the totals start at 0.
first=false; [ -f nightly.json ] || first=true
[ -f nightly.json ] || echo '{"windows":0,"android":0,"seen":{}}' > nightly.json
jq '[ .[] | select(.tag_name == "nightly") | .assets[] | select(.name | IN("MaterialMic-Setup.exe", "MaterialMic.apk", "MaterialMic-debug.apk")) ]' releases.json > nightly-files.json
jq --argjson first "$first" --slurpfile files nightly-files.json '
  reduce $files[0][] as $f (. + {next: {}};
    ($f.id | tostring) as $id
    | ($f.download_count - (.seen[$id] // (if $first then $f.download_count else 0 end))) as $grew
    | (if $f.name == "MaterialMic-Setup.exe" then "windows" else "android" end) as $k
    | .[$k] += $grew
    | .next[$id] = $f.download_count)
  | .seen = .next | del(.next)' nightly.json > nightly.json.new
mv nightly.json.new nightly.json
rm -f releases.json nightly-files.json
nwin=$(jq .windows nightly.json); nand=$(jq .android nightly.json)

[ -f baseline.json ] || printf '{"windows":%s,"android":%s}\n' "$win_total" "$and_total" > baseline.json
win=$(( win_total - $(jq .windows baseline.json) ))
and=$(( and_total - $(jq .android baseline.json) ))
[ "$win" -ge 0 ] || win=0
[ "$and" -ge 0 ] || and=0

today=$(date -u +%F)
old='[]'
[ -f downloads.json ] && old=$(jq '.history // []' downloads.json)
jq -n --arg d "$today" --argjson w "$win" --argjson a "$and" --argjson nw "$nwin" --argjson na "$nand" --argjson old "$old" '
  { updated: $d, windows: $w, android: $a, total: ($w + $a), nightly: {windows: $nw, android: $na},
    history: ((($old | map(select(.d != $d))) + [{d: $d, w: $w, a: $a, nw: $nw, na: $na}]) | sort_by(.d)) }' > downloads.json.new
mv downloads.json.new downloads.json
cat downloads.json

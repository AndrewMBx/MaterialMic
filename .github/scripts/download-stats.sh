#!/usr/bin/env bash
# Writes the download numbers (by Windows and Android) of the public releases into downloads.json, with a
# history of one line per day. Usage: download-stats.sh <folder holding baseline.json and downloads.json>
#
# GitHub counts every download of every file, whoever it is (the person who makes the app included) and also
# the updaters' downloads. baseline.json holds what to take away (the first run sets it to the numbers of
# that day, so the numbers start at 0 when the app goes public); edit it by hand to change that.
# The nightly test build is not counted, and neither is anything the apps fetch by themselves: only the files a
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
rm -f releases.json

[ -f baseline.json ] || printf '{"windows":%s,"android":%s}\n' "$win_total" "$and_total" > baseline.json
win=$(( win_total - $(jq .windows baseline.json) ))
and=$(( and_total - $(jq .android baseline.json) ))
[ "$win" -ge 0 ] || win=0
[ "$and" -ge 0 ] || and=0

today=$(date -u +%F)
old='[]'
[ -f downloads.json ] && old=$(jq '.history // []' downloads.json)
jq -n --arg d "$today" --argjson w "$win" --argjson a "$and" --argjson old "$old" '
  { updated: $d, windows: $w, android: $a, total: ($w + $a),
    history: ((($old | map(select(.d != $d))) + [{d: $d, w: $w, a: $a}]) | sort_by(.d)) }' > downloads.json.new
mv downloads.json.new downloads.json
cat downloads.json

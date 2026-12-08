#!/usr/bin/env bash
# Writes the download numbers (Windows and Android) of the public releases into downloads.json, with a history of one
# line per day. Usage: download-stats.sh <folder with the numbers (the `stats` branch)>
#
# What GitHub gives is one counter per file of each release. Adding the counters up (what this did before) loses
# downloads whenever a release is deleted (the old test versions), a file is rebuilt, or a count is looked at late.
# So instead of adding counters up, this keeps a LEDGER (ledger.json): for every file it remembers how far its counter
# was at the last look (`seen`, by the file's id) and adds only what grew since. The totals therefore only ever go up:
#   - a release or tag that is deleted later keeps what it had already counted (run this once, by hand or wait for
#     the next hour, before deleting a release, so its latest downloads are in);
#   - a file that appears is counted from 0 (its whole counter is new);
#   - a counter that goes down (it should not) adds nothing and is not remembered, so it cannot be counted twice;
#   - ids of files that are gone are kept, so a list that comes back incomplete once does not count a file twice.
#
# Only the files a person downloads to install count: the Windows installer and the Android app (the receiver, the
# strong receiver and SHA256SUMS.txt are fetched by the installer and the updater and would count one install two or
# three times). The nightly test build is apart (its own totals) and not in the total.
#
# GitHub counts every download of those files, whoever makes it: the maker's own, the updaters', and also the robots
# that fetch every file of a new public release (antivirus and malware scanners). It does not say who, so those cannot
# be told apart here. baseline.json is for a number to take away by hand (default 0), for example the maker's own.
#
# MM_RELEASES_JSON (a file with the answer of the releases API) is for the tests; it replaces the call to GitHub.
set -euo pipefail
dir="${1:?folder}"
repo="${GITHUB_REPOSITORY:-AndrewMBx/MaterialMic}"
cd "$dir"

if [ -n "${MM_RELEASES_JSON:-}" ]; then
  cp "$MM_RELEASES_JSON" releases.json
else
  gh api --paginate "repos/$repo/releases?per_page=100" | jq -s 'add // []' > releases.json
fi
# An answer that is not a list means the call went wrong: stop, so nothing is written from it.
jq -e 'type == "array"' releases.json > /dev/null

# The files that count, each with the group it is in (the nightly test build or a real release) and the system.
jq '[ .[] | select(.draft == false) | . as $r | .assets[]
      | select(if $r.tag_name == "nightly"
               then (.name | IN("MaterialMic-Setup.exe", "MaterialMic.apk", "MaterialMic-debug.apk"))
               else (.name | IN("MaterialMic-Setup.exe", "MaterialMic.apk")) end)
      | { id: (.id | tostring), count: .download_count,
          group: (if $r.tag_name == "nightly" then "nightly" else "release" end),
          kind: (if .name == "MaterialMic-Setup.exe" then "windows" else "android" end) } ]' releases.json > files.json

if [ ! -f ledger.json ]; then
  # First time with the ledger. What was counted before is kept, and what grew since the last look is added to it
  # (the old way added the counters up and took the baseline away, so the sum at the last look is known).
  if [ -f downloads.json ] || [ -f nightly.json ]; then
    [ -f baseline.json ] || echo '{"windows":0,"android":0}' > baseline.json
    [ -f nightly.json ] || echo '{"windows":0,"android":0,"seen":{}}' > nightly.json
    old_w=$(jq '.windows // 0' downloads.json 2> /dev/null || echo 0)
    old_a=$(jq '.android // 0' downloads.json 2> /dev/null || echo 0)
    jq -n --argjson ow "$old_w" --argjson oa "$old_a" --slurpfile base baseline.json --slurpfile nightly nightly.json --slurpfile files files.json '
      def total($k): [ $files[0][] | select(.group == "release" and .kind == $k) | .count ] | add // 0;
      def grew($now; $then): if $now > $then then $now - $then else 0 end;
      { windows: ($ow + grew(total("windows"); $ow + $base[0].windows)),
        android: ($oa + grew(total("android"); $oa + $base[0].android)),
        nightly: { windows: $nightly[0].windows, android: $nightly[0].android },
        seen: ($nightly[0].seen + ([ $files[0][] | select(.group == "release") | { key: .id, value: .count } ] | from_entries)) }' > ledger.json
    # What was taken away is already out of the totals.
    echo '{"windows":0,"android":0}' > baseline.json
  else
    # Nothing before: the numbers start at 0 with what is there now.
    jq -n --slurpfile files files.json '
      { windows: 0, android: 0, nightly: { windows: 0, android: 0 },
        seen: ([ $files[0][] | { key: .id, value: .count } ] | from_entries) }' > ledger.json
    echo '{"windows":0,"android":0}' > baseline.json
  fi
fi

jq --slurpfile files files.json '
  reduce $files[0][] as $x (.;
    (.seen[$x.id] // 0) as $before
    | (if $x.count > $before then $x.count - $before else 0 end) as $grew
    | (if $x.group == "nightly" then .nightly[$x.kind] += $grew else .[$x.kind] += $grew end)
    | .seen[$x.id] = (if $x.count > $before then $x.count else $before end))' ledger.json > ledger.json.new
mv ledger.json.new ledger.json
rm -f releases.json files.json
[ -f baseline.json ] || echo '{"windows":0,"android":0}' > baseline.json

win=$(( $(jq .windows ledger.json) - $(jq .windows baseline.json) ))
and=$(( $(jq .android ledger.json) - $(jq .android baseline.json) ))
[ "$win" -ge 0 ] || win=0
[ "$and" -ge 0 ] || and=0
nwin=$(jq .nightly.windows ledger.json)
nand=$(jq .nightly.android ledger.json)

today=$(date -u +%F)
old='[]'
[ -f downloads.json ] && old=$(jq '.history // []' downloads.json)
jq -n --arg d "$today" --argjson w "$win" --argjson a "$and" --argjson nw "$nwin" --argjson na "$nand" --argjson old "$old" '
  { updated: $d, windows: $w, android: $a, total: ($w + $a), nightly: {windows: $nw, android: $na},
    history: ((($old | map(select(.d != $d))) + [{d: $d, w: $w, a: $a, nw: $nw, na: $na}]) | sort_by(.d)) }' > downloads.json.new
mv downloads.json.new downloads.json
# The old nightly.json is replaced by the ledger.
rm -f nightly.json
cat downloads.json

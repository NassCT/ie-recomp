#!/usr/bin/env bash
# Sends each file given to VirusTotal (API v3) and writes a Markdown « VirusTotal » section for the
# release text: one line per file, with its result and the link to its public report
# (https://www.virustotal.com/gui/file/<sha256>). Roadmap 2.7, decision 0008.
#
#   VIRUSTOTAL_API_KEY=... .github/scripts/virustotal.sh <out.md> <file>...
#   .github/scripts/virustotal.sh --dry-run <out.md> <file>...   (no key, no network: links only)
#
# Without a key (and without --dry-run) it prints a notice, writes nothing and exits 0. It never
# fails because of VirusTotal: a file that cannot be sent or whose analysis is not finished in
# time is listed with its link and « not checked » / « analysis pending ».
#
# The free API key allows 4 requests a minute and 500 a day: every request waits VT_INTERVAL
# seconds after the previous one (default 16), and a 429 answer waits a minute and tries again.
# VT_POLL_SECONDS (default 900) bounds the wait for the analyses.
set -uo pipefail

API=${VT_API:-https://www.virustotal.com/api/v3}  # VT_API: a stand-in server for tests
GUI=https://www.virustotal.com/gui/file
MARKER='<!-- virustotal -->'
SMALL=$((32 * 1024 * 1024))   # above: a one-time upload URL
LARGE=$((650 * 1024 * 1024))  # VirusTotal's limit with that URL
INTERVAL=${VT_INTERVAL:-16}
POLL_SECONDS=${VT_POLL_SECONDS:-900}

dry=false
if [ "${1:-}" = --dry-run ]; then dry=true; shift; fi
if [ $# -lt 2 ]; then
  echo "usage: $0 [--dry-run] <out.md> <file>..." >&2
  exit 2
fi
out=$1; shift

notice() { echo "::notice title=VirusTotal::$*"; }
warn() { echo "::warning title=VirusTotal::$*" >&2; }  # stderr: vt runs inside $(...)

if ! $dry && [ -z "${VIRUSTOTAL_API_KEY:-}" ]; then
  notice "no VIRUSTOTAL_API_KEY secret: the files are not sent to VirusTotal (docs/signing.md)"
  exit 0
fi
for tool in curl jq sha256sum; do
  command -v "$tool" >/dev/null || { warn "$tool is missing: skipped"; exit 0; }
done

# The time of the last request, in a file: vt runs in subshells ($(...)).
stamp=$(mktemp)
trap 'rm -f "$stamp"' EXIT
echo 0 >"$stamp"
# vt <curl arguments>: one API request, spaced for the free key's limit; prints the answer.
vt() {
  local last now wait body code tries=0
  while :; do
    last=$(cat "$stamp"); now=$(date +%s); wait=$((last + INTERVAL - now))
    if [ "$last" -gt 0 ] && [ "$wait" -gt 0 ]; then sleep "$wait"; fi
    date +%s >"$stamp"
    body=$(curl -sS --max-time 600 --retry 2 -H "x-apikey: $VIRUSTOTAL_API_KEY" -w '\n%{http_code}' "$@") || body=$'\n000'
    code=${body##*$'\n'}; body=${body%$'\n'*}
    if [ "$code" = 429 ] && [ "$tries" -lt 3 ]; then tries=$((tries + 1)); sleep 60; continue; fi
    if [ "${code:0:1}" != 2 ]; then
      warn "HTTP $code: $(jq -r '.error.message? // empty' <<<"$body" 2>/dev/null | head -c 200)"
      return 1
    fi
    printf '%s' "$body"
    return 0
  done
}

names=() sums=() ids=() results=()
for f in "$@"; do
  [ -f "$f" ] || { warn "$f: not a file, skipped"; continue; }
  name=$(basename -- "$f")
  sum=$(sha256sum -- "$f" | cut -d' ' -f1)
  size=$(wc -c <"$f" | tr -d ' ')
  id="" result="not checked"
  if $dry; then
    result="not sent (dry run)"
  elif [ "$size" -gt "$LARGE" ]; then
    result="too large for VirusTotal"
  else
    url=$API/files
    if [ "$size" -gt "$SMALL" ]; then
      url=$(vt "$API/files/upload_url" | jq -r '.data // empty') || url=""
    fi
    if [ -n "$url" ]; then
      echo "Sending $name ($size bytes, sha256 $sum)"
      id=$(vt -X POST -F "file=@$f" "$url" | jq -r '.data.id // empty') || id=""
    fi
    if [ -n "$id" ]; then result="analysis pending"; else warn "$name could not be sent"; fi
  fi
  names+=("$name") sums+=("$sum") ids+=("$id") results+=("$result")
done

# The analyses, in turn, until they are all finished or the time is up.
deadline=$(($(date +%s) + POLL_SECONDS))
pending=1
while ! $dry && [ "$pending" -gt 0 ] && [ "$(date +%s)" -lt "$deadline" ]; do
  pending=0
  for i in "${!ids[@]}"; do
    [ -n "${ids[$i]}" ] || continue
    a=$(vt "$API/analyses/${ids[$i]}") || { pending=$((pending + 1)); continue; }
    if [ "$(jq -r '.data.attributes.status' <<<"$a")" != completed ]; then
      pending=$((pending + 1)); continue
    fi
    results[i]=$(jq -r '.data.attributes.stats
      | "\(.malicious // 0) malicious, \(.suspicious // 0) suspicious, \(.undetected // 0) undetected (of \([.[]] | add) engines)"' <<<"$a")
    echo "${names[$i]}: ${results[$i]}"
    ids[i]=""
  done
done

{
  echo "$MARKER"
  echo "## VirusTotal"
  echo
  echo "Every file of this release was sent to [VirusTotal](https://www.virustotal.com) when it was published. A new, unsigned program can be flagged by a few engines by mistake: the report lists them. How the Windows files are signed: [Code signing policy](https://github.com/NassCT/ie-recomp#code-signing-policy)."
  echo
  echo "| File | Result | Report |"
  echo "| --- | --- | --- |"
  for i in "${!names[@]}"; do
    echo "| \`${names[$i]}\` | ${results[$i]} | [${sums[$i]:0:12}…]($GUI/${sums[$i]}) |"
  done
} >"$out"
cat "$out"

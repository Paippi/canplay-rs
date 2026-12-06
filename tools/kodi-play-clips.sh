#!/usr/bin/env bash
# Play test clips from examples/make-clips on Kodi one by one, and record what you see
# in their CHECKLIST.md. Run it on any computer that can reach Kodi over the network.
#
#   tools/kodi-play-clips.sh <local clips dir> <clips dir as Kodi sees it>
#   tools/kodi-play-clips.sh clips smb://server/videos/clips
#
# Kodi setup: Settings > Services > Control > "Allow remote control via HTTP" (port 8080),
# and add the clips folder as a video source (Videos > Files > Add videos), because Kodi's
# remote interface only opens files inside its sources.
# Environment: KODI_HOST (default raspberrypi:8080), KODI_AUTH (user:password, default "kodi:").
#
# For each clip without a result, the clip starts on the TV and you're asked for the result.
# While a clip plays: o = decoder info (like the o key), d = debug overlay with dropped
# frames, r = replay. Clips that already have a result are skipped, so you can stop and resume.

set -euo pipefail

CLIPS=${1:?usage: $0 <local clips dir> <clips dir as Kodi sees it>}
REMOTE=${2:?usage: $0 <local clips dir> <clips dir as Kodi sees it>}
HOST=${KODI_HOST:-raspberrypi:8080}
AUTH=${KODI_AUTH:-kodi:}
CHECKLIST="$CLIPS/CHECKLIST.md"
[[ -f "$CHECKLIST" ]] || { echo "no $CHECKLIST, run make-clips first" >&2; exit 1; }

# Call a JSON-RPC method. Kodi reports errors inside an HTTP 200 response, so the body is
# checked too; errors are printed and make the call fail.
rpc() {
  local response
  response=$(curl -sf -u "$AUTH" -H 'Content-Type: application/json' \
    -d "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"$1\",\"params\":${2:-{\}}}" \
    "http://$HOST/jsonrpc") || return 1
  if [[ "$response" == *'"error"'* ]]; then
    echo "  Kodi: $1 failed: $response" >&2
    return 1
  fi
}
play() {
  rpc Player.Open "{\"item\":{\"file\":\"$REMOTE/$1\"}}" ||
    echo "  (Kodi only opens files inside its sources: add $REMOTE as a video source in Kodi)" >&2
}
action() { rpc Input.ExecuteAction "{\"action\":\"$1\"}" || true; }

rpc JSONRPC.Ping || { echo "can't reach Kodi at $HOST (check KODI_HOST, KODI_AUTH and the HTTP control setting)" >&2; exit 1; }

# Rows look like: | `file` | tests | canplay expects | Result | Notes |
mapfile -t files < <(grep -o '^| `[^`]*`' "$CHECKLIST" | cut -d'`' -f2)
first=1
for f in "${files[@]}"; do
  row=$(grep -F "| \`$f\` |" "$CHECKLIST")
  [[ "$row" == *"|  |  |" ]] || continue   # already has a result

  echo
  echo "▶ $f"
  echo "  tests:  $(cut -d'|' -f3 <<<"$row" | xargs)"
  echo "  expect: $(cut -d'|' -f4 <<<"$row" | xargs)"
  play "$f"
  if (( first )); then sleep 2; action playerprocessinfo; first=0; fi

  while true; do
    read -rp "  result [ok / stutters / no picture / no sound / no subtitles / fails to open] (o, d, r): " result
    case "$result" in
      o) action playerprocessinfo ;;
      d) action playerdebug ;;
      r) play "$f" ;;
      *) break ;;
    esac
  done
  read -rp "  notes (optional): " notes
  rpc Player.Stop '{"playerid":1}' || true

  awk -v f="$f" -v r="${result:-ok}" -v n="$notes" '
    index($0, "| `" f "` |") == 1 && /\|  \|  \|$/ { sub(/\|  \|  \|$/, "| " r " | " n " |") }
    { print }' "$CHECKLIST" > "$CHECKLIST.tmp" && mv "$CHECKLIST.tmp" "$CHECKLIST"
done

echo
echo "All clips have a result. Send $CHECKLIST to update the catalog entry."

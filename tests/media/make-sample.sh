#!/usr/bin/env bash
# Generate sample videos for manual testing (e.g. `cargo run --example inspect`).
#
#   tests/media/make-sample.sh              # create the sample files in tests/media/
#   tests/media/make-sample.sh --fixtures   # also refresh tests/fixtures/*.json from them
#
# Needs ffmpeg with libx265. The generated files are git-ignored; this script is
# the source of truth for what they contain.

set -euo pipefail

MEDIA="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
FIXTURES="$MEDIA/../fixtures"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

[[ "$(ffmpeg -hide_banner -encoders 2>/dev/null)" == *libx265* ]] \
  || { echo "ffmpeg without libx265, can't build the HEVC sample" >&2; exit 1; }

printf '1\n00:00:00,500 --> 00:00:01,500\nHello\n' > "$TMP/sub.srt"

# movie.mkv: a release with a misleading track setup
#   #0 HEVC 10-bit 1920x800 24 fps
#   #1 audio fin 5.1  "Finnish Dub"  flagged default   <- the dub
#   #2 audio jpn stereo                              <- the original
#   #3 sub eng  "English Forced"  flagged forced
#   #4 sub eng  "English SDH"     flagged hearing_impaired
#   #5 sub eng  "English"                            <- expected pick for `en`
#   #6 sub fin                    flagged default
# movie.en.sdh.srt: external SDH sidecar (loses to the embedded full track)
ffmpeg -v error -y \
  -f lavfi -i testsrc=d=2:r=24:s=1920x800 \
  -f lavfi -i sine=d=2 \
  -f lavfi -i sine=d=2:frequency=600 \
  -i "$TMP/sub.srt" -i "$TMP/sub.srt" -i "$TMP/sub.srt" -i "$TMP/sub.srt" \
  -map 0 -map 1 -map 2 -map 3 -map 4 -map 5 -map 6 \
  -c:v libx265 -x265-params log-level=error -pix_fmt yuv420p10le \
  -c:a aac -ac:a:0 6 -c:s srt \
  -metadata:s:a:0 language=fin -metadata:s:a:0 title="Finnish Dub" -disposition:a:0 default \
  -metadata:s:a:1 language=jpn -disposition:a:1 0 \
  -metadata:s:s:0 language=eng -metadata:s:s:0 title="English Forced" -disposition:s:0 forced \
  -metadata:s:s:1 language=eng -metadata:s:s:1 title="English SDH" -disposition:s:1 hearing_impaired \
  -metadata:s:s:2 language=eng -metadata:s:s:2 title="English" -disposition:s:2 0 \
  -metadata:s:s:3 language=fin -disposition:s:3 default \
  "$MEDIA/movie.mkv"
cp "$TMP/sub.srt" "$MEDIA/movie.en.sdh.srt"
echo "created $MEDIA/movie.mkv, movie.en.sdh.srt"

if [[ "${1:-}" == "--fixtures" ]]; then
  ffprobe -v error -show_format -show_streams -of json "$MEDIA/movie.mkv" \
    > "$FIXTURES/anime_style_mkv.json"
  echo "refreshed $FIXTURES/anime_style_mkv.json (run cargo test)"
fi

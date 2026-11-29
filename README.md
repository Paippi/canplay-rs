# canplay

Can this video play on your device as it is? canplay probes video files, picks
the right audio and subtitle tracks, and (coming soon) checks them against
device profiles.

- **probe**: typed `ffprobe` output (lenient about the many ways files are
  tagged)
- **select**: the main video stream, the original-language audio track
  (skipping dubs, commentary and audio description) and the preferred subtitle
  track, embedded or external
- **sidecar**: recognises `Movie.en.srt`, `Movie.eng.forced.ass`,
  `Movie.sdh.en.srt` ...
- **lang**: `en`, `eng`, `en-US` are all English; `ger` and `deu` are both
  German

Every pick comes with a human-readable reason, so tools can log *why* a track
was chosen.

```
cargo run --example inspect -- Movie.mkv en
```

The selection logic never touches files, so it can be tested against saved
ffprobe output (`tests/fixtures/`). Disable the default `ffprobe` feature to
use only the pure parts.

Planned: device profiles and a compatibility check ("can this file play on a
Raspberry Pi 3 as it is, and if not, why?").

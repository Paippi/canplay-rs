# canplay

Can this video play on your device as it is? canplay probes video files, picks
the right audio and subtitle tracks, and checks them against device profiles.

- **probe**: typed `ffprobe` output (lenient about the many ways files are
  tagged)
- **select**: the main video stream, the original-language audio track
  (skipping dubs, commentary and audio description) and the preferred subtitle
  track, embedded or external
- **sidecar**: recognises `Movie.en.srt`, `Movie.eng.forced.ass`,
  `Movie.sdh.en.srt` ...
- **lang**: `en`, `eng`, `en-US` are all English; `ger` and `deu` are both
  German
- **profile**: what a device and its player can play (containers, codecs, levels,
  resolutions, audio channels, subtitle formats), written in TOML
- **check**: compares a file and its chosen tracks with a profile, and says whether it
  plays as it is and, if not, what has to change for each stream
- **catalog**: built-in profiles with their sources, e.g. `raspberry-pi-3+kodi`

Every pick comes with a human-readable reason, so tools can log *why* a track
was chosen.

```
cargo run --example inspect -- Movie.mkv --device raspberry-pi-3+kodi en
```

The selection logic never touches files, so it can be tested against saved
ffprobe output (`tests/fixtures/`). Disable the default `ffprobe` feature to
use only the pure parts.

[makeplay](https://github.com/Paippi/makeplay-rs) uses canplay to keep a video
library playable on a device, converting only what the device can't play.

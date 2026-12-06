# Raspberry Pi 3 test results, 2026-12-06

- **Device:** Raspberry Pi 3 Model B Plus Rev 1.4
- **OS:** Raspberry Pi OS (Debian), kernel 6.12.115+rpt-rpi-v8, aarch64
- **Player:** Kodi 20.5
- **Clips:** `cargo run --example make-clips -- --device raspberry-pi-3` (20-second clips),
  played with `tools/kodi-play-clips.sh`. The profile at the time had `max_level = "4.2"`.

| Clip | Tests | canplay expects | Result | Notes |
|---|---|---|---|---|
| `video-h264-high-1920x1080p30.mkv` | h264 mode limit; H.264 profile High | compatible | ok |  |
| `video-h264-high-1920x1080p60.mkv` | h264 frame rate above the mode | transcode: 1920x1080 at 60.000 fps exceeds the device's limits | stutters | 28 skipped frames, visibly stutters |
| `video-h264-high-1280x720p60.mkv` | h264 mode limit | compatible | ok |  |
| `video-h264-high-3840x2160p30.mkv` | h264 resolution above every mode | transcode: video level 5.1 is above 4.2; 3840x2160 at 30.000 fps exceeds the device's limits | no picture |  |
| `video-h264-high-L4.2-1920x1080p30.mkv` | H.264 level 4.2 (the maximum) | compatible | ok |  |
| `video-h264-high-L5.0-1920x1080p30.mkv` | H.264 level 5.0 (above the maximum) | transcode: video level 5.0 is above 4.2 | ok |  |
| `video-h264-baseline-1920x1080p30.mkv` | H.264 profile Constrained Baseline | compatible | ok |  |
| `video-h264-main-1920x1080p30.mkv` | H.264 profile Main | compatible | ok |  |
| `video-h264-high10-10bit-1920x1080p30.mkv` | h264 10-bit (above max_bit_depth 8) | transcode: h264 profile High 10 is not supported; 10-bit video, device supports 8-bit | stutters | really bad stutter |
| `video-mpeg4-1920x1080p30.mkv` | mpeg4 mode limit | compatible | ok |  |
| `video-mpeg4-1920x1080p60.mkv` | mpeg4 frame rate above the mode | transcode: 1920x1080 at 60.000 fps exceeds the device's limits | stutters | hardware decoded but too slow: looks fairly smooth, yet the video falls behind and the audio ends when the video shows 16 s of 20 (about 48 fps) |
| `video-mpeg4-3840x2160p30.mkv` | mpeg4 resolution above every mode | transcode: 3840x2160 at 30.000 fps exceeds the device's limits | no picture |  |
| `video-hevc-1920x1080p30.mkv` | hevc, not in the profile | transcode: video codec hevc is not supported | stutters | software decoded |
| `audio-aac-6ch.mkv` | audio aac 6 channels | compatible | ok |  |
| `audio-mp3-2ch.mkv` | audio mp3 2 channels | compatible | ok |  |
| `audio-mp2-2ch.mkv` | audio mp2 2 channels | compatible | ok |  |
| `audio-ac3-6ch.mkv` | audio ac3 6 channels | compatible | ok |  |
| `audio-eac3-6ch.mkv` | audio eac3 6 channels | compatible | ok |  |
| `audio-dts-6ch.mkv` | audio dts 6 channels | compatible | ok |  |
| `audio-flac-6ch.mkv` | audio flac 6 channels | compatible | ok |  |
| `audio-opus-6ch.mkv` | audio opus 6 channels | compatible | ok |  |
| `audio-vorbis-6ch.mkv` | audio vorbis 6 channels | compatible | ok |  |
| `audio-pcm-6ch.mkv` | audio pcm 6 channels | compatible | ok |  |
| `subtitle-subrip.mkv` | soft subtitles subrip | compatible | ok |  |
| `subtitle-ass.mkv` | soft subtitles ass | compatible | ok |  |
| `subtitle-mov_text.mp4` | soft subtitles mov_text | compatible | ok |  |
| `container-mp4.mp4` | container mp4 | compatible | ok |  |
| `container-mkv.mkv` | container matroska | compatible | ok |  |
| `container-ts.ts` | container mpegts | compatible | ok |  |
| `container-avi.avi` | container avi | compatible | ok |  |

Not generated: PGS and DVD subtitles (bitmap formats).

Kodi's player info showed hardware decoding ("(HW)") for the H.264 and MPEG-4 clips, and
software decoding for HEVC.

## Reference frame follow-up

The level 5.0 clip above playing fine turned out to be misleading: x264's `veryfast`
preset uses a single reference frame, so the clip carried the level 5.0 label without
using what level 5.0 allows. Clips using the most reference frames each level allows
(`-refs`, checked in x264's embedded settings) were made by hand and played the same way:

| Clip | Tests | Result | Notes |
|---|---|---|---|
| `video-h264-high-L5.0-1920x1080p30.mkv` (rechecked) | level 5.0 label, 1 reference frame | ok | hardware decoded, ~30 fps |
| `video-h264-high-L5.0-ref13-1920x1080p30.mkv` | level 5.0, 13 reference frames | no picture | mostly green with flickering garbage; frame rate normal |
| `video-h264-high-L5.1-ref16-1920x1080p30.mkv` | level 5.1, 16 reference frames | no picture | sound only, Kodi's menu stays on screen |
| `video-h264-high-L4.2-ref4-1920x1080p30.mkv` | level 4.2, 4 reference frames (its 1080p maximum) | ok |  |
| `video-h264-high-L4.2-ref9-1280x720p30.mkv` | level 4.2, 9 reference frames (its 720p maximum) | ok |  |
| `video-h264-high-L4.2-ref9-1280x720p60.mkv` | level 4.2, 9 reference frames at 720p60 (both limits at once) | ok | no visible stutter; Kodi's GUI render speed showed ~36 fps, as with the 1-reference-frame 720p60 clip |

## Outcome

Every clip expected to play did, and every clip beyond the profile's limits failed. The
level 5.0 label alone plays, but level 5.0's reference frames don't, and since ffprobe
doesn't report the reference frame count, `max_level` stays at 4.2. `make-clips` now
generates its level clips with the most reference frames the level allows.

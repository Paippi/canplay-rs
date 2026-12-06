# 0010. Compatibility check: verdicts, actions and player assumptions

- **Status:** Accepted; subtitle files loaded by the player are covered by ADR-0013
- **Date:** 2026-12-05

## Context

The conversion system needs to know, per file and device, whether to link the file as it
is, repackage it, or re-encode it, and these differ hugely in cost: a remux takes seconds,
re-encoding only the audio takes minutes, re-encoding the video can take hours. A
codec-only check would also call a file compatible when the device plays it the wrong
way, for example with a default dub instead of the original audio (ADR-0005), or without
the subtitles the user wants (ADR-0006).

## Decision

`check(probe, selection, device, options)` returns a `Report` with:

- a **verdict**: `Compatible`, `Remux` (all streams copied, the file repackaged) or
  `Transcode`,
- an **action per stream**: video and audio `Copy` or `Transcode` separately, so an
  audio-only re-encode is visible; subtitles `AsIs`, `Soft` (mux in or flag default) or
  `Burn`,
- every **issue** found, each with the fix it needs (`Remux`, `TranscodeAudio`,
  `TranscodeVideo`) and a log-friendly description. The verdict is the most expensive fix
  among them.

**Playing the selection is part of compatibility.** The player is assumed to play the
audio track flagged default (else the first audio track) and to show the subtitle track
flagged default. If those aren't the selected tracks, the file needs a remux.

**Subtitles** are burned in (video transcode) when burning is requested in
`CheckOptions`, the device has no soft subtitle support, or the selected format isn't in
its soft list. Otherwise an embedded track that isn't flagged default, or an external
sidecar, needs a remux.

**Unknown values pass.** When a file doesn't report a value that a limit applies to
(stream bitrate, codec profile, level, resolution), that limit isn't held against it;
`Report::notes` lists what couldn't be checked. An unknown *codec* is the exception and
counts as unsupported, since nothing can be assumed about it.

Other mappings: an unsupported or unknown container is a remux; an overall bitrate above
the device limit is a video transcode.

## Alternatives considered

- **A boolean "compatible":** hides the difference between seconds and hours of work.
- **Strict handling of unknown values:** MKV files often lack per-stream bitrates, so
  most of them would be re-encoded needlessly. A wrong guess here shows up as playback
  trouble on one file, which the notes help diagnose.
- **Modelling players that load sidecar files by themselves** (Kodi, VLC): would turn
  some remuxes into links, but depends on player settings. Not modelled yet; can be added
  as a profile option.

## Consequences

- Callers can plan cheaply: copy what can be copied, re-encode only what must be.
- The remux target container and the encoder settings stay with the caller (ADR-0002).
- The default-flag assumption is wrong for players configured to prefer a language;
  such users can pre-select that language, but the check may then report remuxes their
  player wouldn't need.
- Soft subtitle support is per format, not per container: SRT in an MP4 needs converting
  to `mov_text` during the remux, which is left to the caller.

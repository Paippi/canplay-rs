# 0013. Players that load subtitle files by themselves

- **Status:** Accepted
- **Date:** 2026-12-06

## Context

ADR-0010 treats an external subtitle file (`Movie.en.srt`) as something that must be
muxed into the video (a remux), and lists players that load such files by themselves as
not yet modelled. Kodi does load them: files named after the video, with an optional
language (`Movie.en.srt`), in several formats. Treating them as a remux makes tools
copy entire videos just to add a few kilobytes of text.

## Decision

Device profiles get `subtitles.sidecars`: the subtitle formats the player loads from a
file next to the video. When the selected subtitle is an external file in one of those
formats, `check` reports the new `SubtitleAction::Sidecar` and no issue: the file plays
as it is, provided the subtitle file stays next to it. Burning on request still takes
precedence. Formats not listed are muxed in as before.

The Raspberry Pi 3 entry lists SRT and ASS for Kodi, sourced from the Kodi wiki and not
yet tested on the device; `make-clips` generates a clip with a subtitle file next to it
for each listed format.

## Alternatives considered

- **A single "loads subtitle files" flag:** players differ in which formats they load.
- **Assuming every player loads them:** many TVs' built-in players don't.

## Consequences

- Tools can keep subtitle files next to the video instead of copying it.
- Whether the player *shows* a loaded file without the viewer turning subtitles on
  depends on player settings; the sidecar clips' checklist rows ask for this.
- `SubtitleAction` has a new variant, so code matching on it must handle it.

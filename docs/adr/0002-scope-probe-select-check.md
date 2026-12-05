# 0002. Scope: probe, select and check, no conversion

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

canplay started as the media logic of a video conversion system (a coordinator server
and workers that transcode videos for devices such as a Raspberry Pi 3). Conversion
involves process management, temporary files, progress reporting, subtitle extraction
and burn-in, and encoder settings. Those depend heavily on how the calling program works.

## Decision

canplay only answers questions about a file:

1. **probe:** what does the file contain?
2. **select:** which tracks should be played?
3. **check:** can a given device play the file as it is, and if not, why not?

It never converts, remuxes or writes media files. Running ffmpeg, encoder settings
(CRF, preset), job handling and output paths belong to the programs using canplay.

## Alternatives considered

- **Include encode planning and execution:** would make canplay a transcoding framework,
  with far more dependencies and opinions, and less reusable.

## Consequences

- The library stays small, with few dependencies, and is useful to tools that never convert
  anything (media library scanners, players, "will this play?" checkers).
- The conversion system implements encoding itself, using canplay's answers as input.

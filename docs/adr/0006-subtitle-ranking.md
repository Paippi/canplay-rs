# 0006. Rank subtitles by language, then variant, then source

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

A file can have several subtitle tracks in one language: full, SDH (with sound
descriptions) and forced-only (foreign dialogue and signs only). External sidecar files
(`Movie.en.srt`) may also exist, and an automatic subtitle downloader may add them
for every video. Some embedded formats (closed captions inside the video stream) can't
be rendered.

## Decision

For each language in `subtitle_languages`, in order, candidates are the renderable
embedded tracks and the sidecars in that language. The best candidate is chosen by:

1. **variant**, in the order of `subtitle_variants` (default full, SDH, forced);
   variants not listed are never picked,
2. **source**: with `prefer_external_subtitles` (default true), a sidecar beats an
   embedded track of the same variant,
3. **file order** for any remaining tie.

The next language is tried only if no candidate exists. Variants of embedded tracks come
from disposition flags and titles; variants of sidecars from tokens in the file name
(`forced`, `sdh`, `cc`, `hi`).

## Alternatives considered

- **External always wins** (the behaviour of the original shell script): right when
  sidecars are added by hand, but an automatic downloader's SDH file would then override
  a release's proper full subtitles.

## Consequences

- An embedded full track beats an external SDH or forced file.
- Users who add sidecars by hand to fix a file can force them with
  `SubtitlePreference::External`; an "always external" mode can be added if needed.
- A sidecar named without variant tokens counts as full, even if it's really SDH.

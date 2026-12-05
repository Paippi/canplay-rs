# 0005. Guess the original audio track from flags, titles and order

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

Users usually want the original-language audio, not a dub. Containers can flag a track
as *original*, but few files do. The *default* flag is set more often, but some regional
releases make their local dub the default. Nothing in a file reliably states the
production language.

## Decision

With `AudioPreference::Original` (the default), the first matching rule wins:

1. the only audio track,
2. a track flagged *original*,
3. the default track, unless it's an extra,
4. the first track that isn't an extra,
5. the first track.

An *extra* is a track flagged dub, commentary, visual impaired or descriptions, or whose
title has a word starting with `dub`, `comment` or `descri`, or the word `ad`.

Callers can instead ask for a language (`AudioPreference::Language`) or an exact stream
(`AudioPreference::Index`). If the request can't be met, selection falls back to the
rules above and adds a note.

## Alternatives considered

- **ffmpeg's default (most channels):** picks a 5.1 dub over a stereo original.
- **Looking up the original language online (e.g. TMDb):** needs matchable file names,
  an API key and network access; out of scope for a library (see ADR-0002). Callers can
  do it and pass the result as `AudioPreference::Language`.

## Consequences

- Correct for most releases. The known failure is an unflagged, untitled dub marked
  default, which can't be detected from the file alone; the reason in the log reveals it.
- Title matching is English-centric with some overlap (Finnish "dubattu", Swedish
  "dubbad"). Other languages' terms (German "Synchron", French "VF") need to be added.

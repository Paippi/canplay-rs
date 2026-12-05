# 0007. Normalise language codes to ISO 639-2/T

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

Files and file names tag languages as ISO 639-1 (`en`), ISO 639-2/B (`ger`),
ISO 639-2/T (`deu`), with regions (`en-US`) and in varying case. Users write
preferences in whichever style they know.

## Decision

Language codes are compared after normalising them: lower-case, region removed, and
mapped to the ISO 639-2/T code through a built-in table of common languages. Codes not
in the table are compared as given. `und`, `zxx`, `mis`, `mul` and `qaa` mean "no
language". Picks report the normalised code.

## Alternatives considered

- **Exact string matching:** misses `en` vs `eng` vs `en-US`.
- **A complete ISO 639 crate:** a larger dependency for little gain; the table is easy
  to extend.

## Consequences

- `en`, `eng` and `en-US` all match; so do `ger` and `deu`.
- Rare languages outside the table only match when spelled the same way. The table is
  also how sidecar file names are recognised (`Movie.fi.srt`), so a missing language
  there means its sidecars are ignored.

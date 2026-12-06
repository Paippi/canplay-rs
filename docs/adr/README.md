# Architecture decision records

Each file records one architectural decision: the situation, what was decided and
what follows from it. Records are numbered and never rewritten after they're accepted.
To change a decision, add a new record that supersedes the old one, and update the
old record's status to `Superseded by ADR-NNNN`.

To add one, copy [`template.md`](template.md) to `NNNN-short-title.md` using the next
free number, and add it to the list below.

| ADR | Title | Status |
|-----|-------|--------|
| [0001](0001-record-architecture-decisions.md) | Record architecture decisions | Accepted |
| [0002](0002-scope-probe-select-check.md) | Scope: probe, select and check, no conversion | Accepted |
| [0003](0003-run-ffprobe-as-a-process.md) | Run ffprobe as a process instead of using FFmpeg bindings | Accepted |
| [0004](0004-pure-selection-over-probe-data.md) | Selection is pure logic over probe data | Accepted |
| [0005](0005-original-audio-heuristic.md) | Guess the original audio track from flags, titles and order | Accepted |
| [0006](0006-subtitle-ranking.md) | Rank subtitles by language, then variant, then source | Accepted |
| [0007](0007-normalise-language-codes.md) | Normalise language codes to ISO 639-2/T | Accepted |
| [0008](0008-generated-sample-media.md) | Generate sample media with a script instead of committing it | Accepted |
| [0009](0009-device-profiles-describe-capabilities-only.md) | Device profiles describe capabilities only | Accepted |
| [0010](0010-compatibility-check-verdicts.md) | Compatibility check: verdicts, actions and player assumptions | Accepted |
| [0011](0011-device-catalog.md) | Built-in device catalog: curated entries for a device and its player | Accepted, ids per 0014 |
| [0012](0012-verify-profiles-with-generated-clips.md) | Verify device profiles with clips generated from the profile | Accepted |
| [0013](0013-players-loading-subtitle-files.md) | Players that load subtitle files by themselves | Accepted |
| [0014](0014-catalog-ids-name-device-and-player.md) | Catalog ids name the device and the player | Accepted |
| [0015](0015-split-devices-and-players.md) | Separate device, player and pairing entries in the catalog | Proposed |

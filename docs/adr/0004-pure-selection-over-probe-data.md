# 0004. Selection is pure logic over probe data

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

Track selection rules are heuristics that will be refined as real-world files break
them. Refining them safely needs many test cases, and test cases built from real video
files are large and need FFmpeg to run.

## Decision

Selection (and the compatibility check) are pure functions over a `Probe` value and plain
data such as sidecar file names. They never read files, run processes or look at the
file system. Every pick carries a reason that can be shown to the user.

Tests use saved ffprobe JSON from tricky files in `tests/fixtures/`.

## Alternatives considered

- **Selection that probes and lists directories itself:** simpler to call, but untestable
  without real media and harder to use from programs that get probe data elsewhere
  (over a network, from a cache).

## Consequences

- A misbehaving file becomes a regression test by saving its ffprobe output.
- Callers do the I/O: run the probe, list the folder for sidecars, then call `select`.
- Reasons make wrong picks easy to spot in logs.

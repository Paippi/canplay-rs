# 0003. Run ffprobe as a process instead of using FFmpeg bindings

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

Reading a file's streams needs FFmpeg's demuxers. Rust can use them through bindings
(e.g. `ffmpeg-next`) or by running the `ffprobe` program and parsing its JSON output.

## Decision

canplay runs `ffprobe -show_format -show_streams -of json` and deserialises the output.
Running ffprobe is behind the default `ffprobe` feature; the parsing and all logic work
without it, from JSON obtained any way.

## Alternatives considered

- **FFmpeg bindings:** need FFmpeg development headers to build, tie the crate to specific
  FFmpeg versions, and are much harder to build on some platforms. Probing is not
  performance-critical, so the speed advantage doesn't matter.

## Consequences

- Builds need no C toolchain or FFmpeg headers; only the `ffprobe` binary at run time.
- ffprobe works on URLs too, so a file can be probed over HTTP without downloading it.
- The JSON format varies a little between FFmpeg versions and containers, so parsing is
  lenient: numbers may be strings, flags are 0/1, tags differ in case, values may be missing.

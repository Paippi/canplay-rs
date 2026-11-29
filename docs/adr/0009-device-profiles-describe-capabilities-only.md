# 0009. Device profiles describe capabilities only

- **Status:** Accepted
- **Date:** 2026-11-29

## Context

The compatibility check needs to know what a device can play. A "profile" in the
conversion system mixes two things: what the device supports (codecs, levels, resolution
and frame-rate limits) and how the owner wants files encoded (CRF, preset, subtitle
burn-in). Profiles will be written by hand in TOML on a server and sent to workers as JSON.

## Decision

`profile::DeviceProfile` describes only device capabilities: containers, video codecs
(each with allowed profiles, maximum level, bit depth, resolution/frame-rate modes and
bitrate), audio codecs with channel limits, soft subtitle formats, and an overall bitrate
limit. Encoding preferences are not part of it (ADR-0002); subtitle language and variant
preferences stay in `SelectOptions`.

Profiles are plain serde types with `deny_unknown_fields`. Codecs and containers are
enums with aliases (`h265`, `mkv`, `srt`). Levels accept `"4.1"` or `4.1`, bitrates a
number or a suffix such as `"10M"`. Frame-rate limits are per resolution mode, because
devices differ by resolution (a Raspberry Pi 3 decodes 720p60 but not 1080p60).

## Alternatives considered

- **One profile type including encoding settings:** couples the library to one way of
  converting, and prevents a shared device catalog, since everyone's encoding
  preferences differ.
- **Codec names as free strings:** typos would only show up as "unsupported" at check time.

## Consequences

- Mistakes in profile files fail when loading, with the offending key or value named.
- A built-in catalog of devices can be added later without touching anyone's preferences.
- Codecs canplay doesn't know need a new enum variant (a minor release).
- ffprobe can't distinguish MP4 from MOV or Matroska from WebM by format name, so each
  pair is one container.

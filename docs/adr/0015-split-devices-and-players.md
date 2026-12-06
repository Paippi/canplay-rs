# 0015. Separate device, player and pairing entries in the catalog

- **Status:** Proposed
- **Date:** 2026-12-06

## Context

A catalog entry mixes facts from two sources. From the **hardware**: hardware video
decoders (codecs, profiles, levels, resolution and frame-rate modes) and how much the
CPU can decode in software. From the **player**: the containers it opens, the audio it
decodes in software, the subtitle formats it shows and the subtitle files it loads. The
same Raspberry Pi 3 with another player keeps the first and changes the second, and
players change between versions (a version may start loading subtitle files).

## Proposal

Three kinds of entries, combined into one `DeviceProfile` for `check` (which doesn't
change):

- `catalog/devices/<device>.toml`: hardware decoders and CPU class.
- `catalog/players/<player>.toml`: containers, software audio decoding, subtitle support,
  and whether the player uses the hardware decoders on a platform.
- `catalog/pairings/<device>+<player>.toml` (optional): facts true only of the
  combination (Kodi on a Pi 3 has no usable software HEVC since Kodi 19), and where
  device test results are recorded, since tests are run with a player.

Combining is not an intersection: video comes from the device's decoders (if the player
uses them), audio from the player's software decoders, containers and subtitles from
the player; the pairing applies last, then the user's overrides.

**Versions** are ranges on individual capabilities rather than copies of entries:

```toml
sidecars = [{ format = "subrip", since = "6.0" }]
```

Configurations name a version (`player = "kodi@20.5"`); without one, only what every
known version supports is used, since a wrong "unsupported" costs a conversion while a
wrong "supported" costs a file that doesn't play. Detection could read the version from
the player (Kodi reports it over JSON-RPC).

Combination ids (`raspberry-pi-3+kodi`, ADR-0014) resolve to device + player + pairing.

## When

When a second player or device is added: real data will show where the line between
device and player facts falls.

## Consequences (if accepted)

- New players and devices combine without copying entries.
- Test results attach to the pairing and version they were made with.
- A resolver and a more complex catalog format, and more entries to keep correct.

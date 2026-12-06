# 0014. Catalog ids name the device and the player

- **Status:** Accepted
- **Date:** 2026-12-06

## Context

Catalog entries describe a device together with a player (ADR-0011): the Raspberry Pi 3
entry's audio codecs and subtitle formats come from Kodi, not from the Pi. Its id,
`raspberry-pi-3`, names only the device. Splitting device and player facts into separate
entries (ADR-0015, proposed) would make `raspberry-pi-3` mean the hardware alone, and
every configuration using it would silently change meaning or break.

## Decision

Catalog ids name the device and the player, joined by `+`: the Raspberry Pi 3 entry
becomes `raspberry-pi-3+kodi` (file `catalog/raspberry-pi-3+kodi.toml`). Ids for a device
alone or a player alone are reserved for the split.

## Alternatives considered

- **Keep `raspberry-pi-3` and later treat it as "Pi 3 with Kodi":** a hidden default that
  surprises anyone using another player.
- **Rename only when splitting:** breaks configurations then, when there may be more users.

## Consequences

- A breaking change now (in 0.3.0), while the catalog has one entry and few users.
- After a split, `raspberry-pi-3+kodi` keeps working, resolved from its parts.
- `+` is allowed in ids; the catalog tests check the format.

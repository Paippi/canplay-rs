# 0011. Built-in device catalog: curated entries for a device and its player

- **Status:** Accepted; ids name the device and the player since ADR-0014
- **Date:** 2026-12-05

## Context

Writing a device profile by hand is tedious and error-prone: leaving out one codec
(AC-3 on a Raspberry Pi 3, say) makes files that play fine look like they need converting.
No machine-readable database of device capabilities exists to import. What plays also
depends on the player as much as the hardware: Kodi on a Pi 3 decodes most audio formats
in software, which no hardware specification lists. Jellyfin's client profiles are a
useful reference but GPL-licensed, so they can't be copied into this Apache-2.0 crate.

## Decision

canplay ships a catalog of curated profiles behind the `catalog` feature (on by default).

- Each entry is a TOML file in `catalog/`, named after its id (lower-case kebab-case,
  e.g. `raspberry-pi-3`), compiled into the crate with `include_str!` and parsed on first
  use.
- An entry describes **a device with a named player** (`player = "Kodi 19+ ..."`), plus
  `sources` for its limits and `notes` explaining what was left out and why. The device
  capabilities themselves are a nested `[profile]` table, the ordinary `DeviceProfile`
  (ADR-0009).
- Entries are **conservative**: a limit goes only as high as its sources support, and
  features that need extras (a codec licence, a specific player version) are left out and
  named in the notes. Users raise limits in their own copy of the profile.
- Tests check that every file is registered, parses, matches its id, has sources, and
  has no empty modes, duplicate codecs or levels on codecs that don't use them.

API: `catalog::get(id)`, `catalog::all()`, `catalog::ids()`.

## Alternatives considered

- **Generating entries from on-device detection:** reports hardware decoders, not what the
  player does in software, and needs the device at hand. Useful later for drafting new
  entries, not as the source of truth.
- **Importing Jellyfin's profiles:** license-incompatible.
- **Entries as Rust code:** harder to read and contribute to than TOML, and couldn't be
  reused as examples of profile files.
- **JSON instead of TOML:** avoids the `toml` dependency, but entries need comments.

## Consequences

- `device = "raspberry-pi-3"` replaces a hand-written profile for most users.
- The catalog is only as good as its sources; wrong entries cause needless conversions or
  unplayable files, so changes need sources, and verification with test clips on real
  devices is the next step.
- The `catalog` feature adds `toml` as a dependency; programs that only need the types
  (such as the conversion server) disable it.
- Overriding single values from an entry currently means cloning its profile and editing
  the copy; a declarative override syntax can be added when a config format needs one.

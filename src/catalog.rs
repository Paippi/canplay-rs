//! Built-in device profiles (feature `catalog`).
//!
//! Each entry describes a device together with the player it's usually used with,
//! because what plays depends on both: Kodi on a Raspberry Pi 3 decodes AC-3 in
//! software, which no hardware specification would show. Entries are conservative,
//! and every entry lists the sources its limits come from.
//!
//! ```
//! let pi = canplay::catalog::get("raspberry-pi-3+kodi").unwrap();
//! println!("{} with {}", pi.name, pi.player);
//!
//! // Adjust a copy for your own setup
//! let mut profile = pi.profile.clone();
//! profile.max_bitrate = Some("30M".parse().unwrap());
//! ```
//!
//! The entries live in the crate's `catalog/` folder as TOML files.

use crate::profile::DeviceProfile;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// A device profile with its provenance.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogEntry {
    /// Stable identifier naming the device and the player, e.g. `"raspberry-pi-3+kodi"`.
    /// Matches the file name.
    pub id: String,
    /// Device name, e.g. `"Raspberry Pi 3"`.
    pub name: String,
    /// The player the entry was written for, e.g. `"Kodi 19+"`.
    pub player: String,
    /// Where the limits come from: documentation URLs or test descriptions.
    pub sources: Vec<String>,
    /// Caveats and reasons for leaving things out.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    pub profile: DeviceProfile,
}

/// The raw entries: (id, TOML). Every file in `catalog/` must be listed here; a test checks it.
const ENTRIES: &[(&str, &str)] = &[(
    "raspberry-pi-3+kodi",
    include_str!("../catalog/raspberry-pi-3+kodi.toml"),
)];

/// All entries, sorted by id.
pub fn all() -> &'static [CatalogEntry] {
    static PARSED: OnceLock<Vec<CatalogEntry>> = OnceLock::new();
    PARSED.get_or_init(|| {
        let mut entries: Vec<CatalogEntry> = ENTRIES
            .iter()
            .map(|(id, toml)| {
                // Can't fail for shipped entries: the tests parse every one of them.
                toml::from_str(toml)
                    .unwrap_or_else(|e| panic!("catalog entry {id} is invalid: {e}"))
            })
            .collect();
        entries.sort_by(|a, b| a.id.cmp(&b.id));
        entries
    })
}

/// Look up an entry by id.
pub fn get(id: &str) -> Option<&'static CatalogEntry> {
    all().iter().find(|e| e.id == id)
}

/// All ids, sorted.
pub fn ids() -> impl Iterator<Item = &'static str> {
    all().iter().map(|e| e.id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::VideoCodec;

    #[test]
    fn every_file_is_registered() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/catalog");
        let mut files: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter_map(|f| f.strip_suffix(".toml").map(str::to_owned))
            .collect();
        files.sort();
        let mut registered: Vec<&str> = ENTRIES.iter().map(|(id, _)| *id).collect();
        registered.sort();
        assert_eq!(files, registered, "catalog/ and ENTRIES are out of sync");
    }

    #[test]
    fn entries_are_valid() {
        for (id, toml) in ENTRIES {
            let e: CatalogEntry = toml::from_str(toml).unwrap_or_else(|err| panic!("{id}: {err}"));
            assert_eq!(e.id, *id, "id must match the file name");
            assert!(
                e.id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '+'),
                "{id}: ids are lower-case kebab-case, device and player joined by +"
            );
            assert!(!e.sources.is_empty(), "{id}: every entry needs sources");
            let p = &e.profile;
            assert!(!p.containers.is_empty(), "{id}: no containers");
            assert!(
                !p.video.is_empty() && !p.audio.is_empty(),
                "{id}: no video or audio codecs"
            );
            for v in &p.video {
                assert!(
                    v.max_level.is_none() || matches!(v.codec, VideoCodec::H264 | VideoCodec::Hevc),
                    "{id}: levels are only checked for H.264 and HEVC"
                );
                for m in &v.modes {
                    assert!(
                        m.max_width > 0 && m.max_height > 0 && m.max_fps > 0.0,
                        "{id}: empty mode"
                    );
                }
            }
            for (i, v) in p.video.iter().enumerate() {
                assert!(
                    !p.video[..i].iter().any(|o| o.codec == v.codec),
                    "{id}: {} listed twice",
                    v.codec
                );
            }
            for (i, a) in p.audio.iter().enumerate() {
                assert!(
                    !p.audio[..i].iter().any(|o| o.codec == a.codec),
                    "{id}: {} listed twice",
                    a.codec
                );
            }
        }
    }

    #[test]
    fn lookup() {
        assert!(get("raspberry-pi-3+kodi").is_some());
        assert!(get("nonexistent").is_none());
        assert!(ids().any(|i| i == "raspberry-pi-3+kodi"));
    }
}

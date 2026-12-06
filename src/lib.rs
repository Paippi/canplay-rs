//! # canplay
//!
//! Find out what a video file contains and which of its tracks should be played.
//!
//! - [`probe`]: run `ffprobe` (feature `ffprobe`) or parse its JSON into typed structs.
//! - [`select`]: pick the main video stream, the original-language audio track and the
//!   preferred subtitle track (embedded or an external sidecar file).
//! - [`sidecar`]: recognise external subtitle files such as `Movie.en.srt` or `Movie.eng.forced.ass`.
//! - [`lang`]: normalise language codes (`en`, `eng`, `en-US` are all English).
//! - [`check`]: can a device play the file as it is? Compatible, remux or transcode, with reasons.
//! - [`profile`]: describe what a playback device can handle (containers, codecs, levels,
//!   resolution and frame-rate limits, subtitle support).
//! - [`catalog`] (feature `catalog`): built-in profiles for known devices, e.g. `raspberry-pi-3+kodi`.
//!
//! The selection logic is pure: it works on a [`Probe`] value and never touches the file,
//! so it can be tested against saved ffprobe output.
//!
//! ```no_run
//! # #[cfg(feature = "ffprobe")]
//! # fn main() -> Result<(), canplay::Error> {
//! use canplay::{Probe, SelectOptions, select};
//!
//! let probe = Probe::run("Movie.mkv")?;
//! let opts = SelectOptions { subtitle_languages: vec!["en".into()], ..Default::default() };
//! let selection = select(&probe, &[], &opts);
//!
//! if let Some(audio) = &selection.audio {
//!     println!("audio: stream #{} ({})", audio.index, audio.reason);
//! }
//! # Ok(())
//! # }
//! # #[cfg(not(feature = "ffprobe"))]
//! # fn main() {}
//! ```

#[cfg(feature = "catalog")]
pub mod catalog;
pub mod check;
pub mod lang;
pub mod probe;
pub mod profile;
pub mod select;
pub mod sidecar;

mod de;

pub use check::{CheckOptions, Report, StreamAction, SubtitleAction, Verdict, check};
pub use probe::{Disposition, Error, Format, Probe, Rational, Stream, StreamKind, Tags};
pub use select::{
    AudioPick, AudioPreference, AudioReason, SelectOptions, Selection, SubtitleKind, SubtitlePick,
    SubtitlePreference, SubtitleReason, SubtitleSource, SubtitleVariant, VideoPick, VideoReason,
    select,
};
pub use sidecar::{Sidecar, find_sidecars, parse_sidecar};

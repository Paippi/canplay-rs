//! Typed view of `ffprobe -show_format -show_streams -of json` output.

use crate::de;
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;
use std::str::FromStr;

/// Errors from probing.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not parse ffprobe output: {0}")]
    Json(#[from] serde_json::Error),
    #[error("could not run ffprobe: {0}")]
    Io(#[from] std::io::Error),
    #[error("ffprobe failed ({status}): {stderr}")]
    Ffprobe {
        status: std::process::ExitStatus,
        stderr: String,
    },
}

/// Everything ffprobe reported about a file.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Probe {
    #[serde(default)]
    pub format: Format,
    #[serde(default)]
    pub streams: Vec<Stream>,
}

/// Container-level information.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Format {
    /// e.g. `"matroska,webm"` or `"mov,mp4,m4a,3gp,3g2,mj2"`
    #[serde(default)]
    pub format_name: Option<String>,
    /// Duration in seconds.
    #[serde(default, deserialize_with = "de::opt_f64")]
    pub duration: Option<f64>,
    /// Overall bitrate in bits per second.
    #[serde(default, deserialize_with = "de::opt_u64")]
    pub bit_rate: Option<u64>,
    #[serde(default)]
    pub tags: Tags,
}

/// Stream type, from ffprobe's `codec_type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StreamKind {
    Video,
    Audio,
    Subtitle,
    Data,
    Attachment,
    #[default]
    #[serde(other)]
    Other,
}

/// One stream (track) in the file.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Stream {
    /// Absolute stream index, as used in ffmpeg's `-map 0:<index>`.
    pub index: u32,
    #[serde(rename = "codec_type", default)]
    pub kind: StreamKind,
    #[serde(default)]
    pub codec_name: Option<String>,
    /// e.g. `"High"`, `"Main 10"`, `"LC"`
    #[serde(default)]
    pub profile: Option<String>,
    /// Codec level as ffprobe reports it (H.264: 41 means level 4.1).
    #[serde(default)]
    pub level: Option<i32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// e.g. `"yuv420p"`, `"yuv420p10le"`
    #[serde(default)]
    pub pix_fmt: Option<String>,
    #[serde(default, deserialize_with = "de::opt_rational")]
    pub avg_frame_rate: Option<Rational>,
    #[serde(default, deserialize_with = "de::opt_rational")]
    pub r_frame_rate: Option<Rational>,
    #[serde(default)]
    pub channels: Option<u32>,
    #[serde(default, deserialize_with = "de::opt_u64")]
    pub sample_rate: Option<u64>,
    /// Stream bitrate in bits per second. Often missing in MKV files.
    #[serde(default, deserialize_with = "de::opt_u64")]
    pub bit_rate: Option<u64>,
    #[serde(default)]
    pub disposition: Disposition,
    #[serde(default)]
    pub tags: Tags,
}

/// Stream flags. Many files set none of these, so treat them as hints.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Disposition {
    #[serde(deserialize_with = "de::flag")]
    pub default: bool,
    #[serde(deserialize_with = "de::flag")]
    pub original: bool,
    #[serde(deserialize_with = "de::flag")]
    pub dub: bool,
    #[serde(deserialize_with = "de::flag")]
    pub comment: bool,
    #[serde(deserialize_with = "de::flag")]
    pub forced: bool,
    #[serde(deserialize_with = "de::flag")]
    pub hearing_impaired: bool,
    #[serde(deserialize_with = "de::flag")]
    pub visual_impaired: bool,
    #[serde(deserialize_with = "de::flag")]
    pub captions: bool,
    #[serde(deserialize_with = "de::flag")]
    pub descriptions: bool,
    #[serde(deserialize_with = "de::flag")]
    pub attached_pic: bool,
}

/// Stream or format tags. Lookups ignore case, since containers differ
/// (`language` vs `LANGUAGE`).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct Tags(pub HashMap<String, String>);

impl Tags {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.0
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(key))
            .map(|(_, v)| v.as_str())
            .filter(|v| !v.trim().is_empty())
    }
}

/// A frame rate such as 24000/1001.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rational {
    pub num: u32,
    pub den: u32,
}

impl Rational {
    pub fn as_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

impl FromStr for Rational {
    type Err = ();
    /// Parses `"24000/1001"` or `"25"`. Zero values (`"0/0"`) are rejected.
    fn from_str(s: &str) -> Result<Self, ()> {
        let (n, d) = s.trim().split_once('/').unwrap_or((s.trim(), "1"));
        let (num, den) = (n.parse().map_err(|_| ())?, d.parse().map_err(|_| ())?);
        if num == 0 || den == 0 {
            Err(())
        } else {
            Ok(Rational { num, den })
        }
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

impl Stream {
    /// Language tag, if set and not "undetermined" (`und`, `zxx`, ...).
    pub fn language(&self) -> Option<&str> {
        self.tags
            .get("language")
            .filter(|l| !crate::lang::is_undetermined(l))
    }

    pub fn title(&self) -> Option<&str> {
        self.tags.get("title")
    }

    /// Average frame rate, falling back to the container's base rate.
    pub fn frame_rate(&self) -> Option<Rational> {
        self.avg_frame_rate.or(self.r_frame_rate)
    }

    /// Bits per colour sample, guessed from the pixel format (`yuv420p10le` -> 10).
    pub fn bit_depth(&self) -> Option<u8> {
        let p = self.pix_fmt.as_deref()?;
        Some(if p.contains("16") {
            16
        } else if p.contains("12") {
            12
        } else if p.contains("10") {
            10
        } else {
            8
        })
    }

    /// True for an embedded cover image, which ffprobe lists as a video stream.
    pub fn is_cover_art(&self) -> bool {
        self.kind == StreamKind::Video && self.disposition.attached_pic
    }
}

impl Probe {
    /// Parse ffprobe's JSON output.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        Ok(serde_json::from_str(json)?)
    }

    /// Run `ffprobe` from `PATH` on a file path or URL.
    #[cfg(feature = "ffprobe")]
    pub fn run(input: impl AsRef<std::ffi::OsStr>) -> Result<Self, Error> {
        Self::run_with("ffprobe", input)
    }

    /// Run a specific ffprobe binary on a file path or URL.
    #[cfg(feature = "ffprobe")]
    pub fn run_with(
        ffprobe: impl AsRef<std::ffi::OsStr>,
        input: impl AsRef<std::ffi::OsStr>,
    ) -> Result<Self, Error> {
        let out = std::process::Command::new(ffprobe)
            .args([
                "-v",
                "error",
                "-show_format",
                "-show_streams",
                "-of",
                "json",
            ])
            .arg(input)
            .stdin(std::process::Stdio::null())
            .output()?;
        if !out.status.success() {
            return Err(Error::Ffprobe {
                status: out.status,
                stderr: String::from_utf8_lossy(&out.stderr).trim().to_owned(),
            });
        }
        Ok(serde_json::from_slice(&out.stdout)?)
    }

    pub fn streams_of(&self, kind: StreamKind) -> impl Iterator<Item = &Stream> {
        self.streams.iter().filter(move |s| s.kind == kind)
    }

    pub fn stream(&self, index: u32) -> Option<&Stream> {
        self.streams.iter().find(|s| s.index == index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rational_parsing() {
        assert_eq!(
            "24000/1001".parse::<Rational>(),
            Ok(Rational {
                num: 24000,
                den: 1001
            })
        );
        assert_eq!("25".parse::<Rational>(), Ok(Rational { num: 25, den: 1 }));
        assert!("0/0".parse::<Rational>().is_err());
        assert!("abc".parse::<Rational>().is_err());
    }

    #[test]
    fn lenient_fields() {
        let p = Probe::from_json(
            r#"{"format":{"duration":"N/A","bit_rate":"8000000"},
                "streams":[{"index":0,"codec_type":"video","avg_frame_rate":"0/0",
                            "r_frame_rate":"30/1","pix_fmt":"yuv420p10le",
                            "disposition":{"default":1,"attached_pic":0},
                            "tags":{"LANGUAGE":"eng"}},
                           {"index":1,"codec_type":"weird"}]}"#,
        )
        .unwrap();
        assert_eq!(p.format.duration, None);
        assert_eq!(p.format.bit_rate, Some(8_000_000));
        let v = &p.streams[0];
        assert_eq!(v.frame_rate(), Some(Rational { num: 30, den: 1 }));
        assert_eq!(v.bit_depth(), Some(10));
        assert!(v.disposition.default);
        assert_eq!(v.language(), Some("eng"));
        assert_eq!(p.streams[1].kind, StreamKind::Other);
    }
}

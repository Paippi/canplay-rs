//! What a playback device can handle.
//!
//! A [`DeviceProfile`] describes a device's limits: containers, video codecs with their
//! profiles, levels and resolution/frame-rate modes, audio codecs, and which subtitle
//! formats the player can show as selectable (soft) tracks. It says nothing about how a
//! file should be encoded; that is up to the program doing the conversion.
//!
//! Profiles are plain serde types, so they can be written in TOML, JSON or any other
//! format. Unknown keys are rejected, so typos are caught when the profile is loaded:
//!
//! ```toml
//! name = "Example device"
//! containers = ["mp4", "matroska"]
//! max_bitrate = "40M"
//!
//! [[video]]
//! codec = "h264"
//! profiles = ["Constrained Baseline", "Main", "High"]
//! max_level = "4.1"
//! max_bit_depth = 8
//! modes = [
//!   { max_width = 1920, max_height = 1080, max_fps = 30 },
//!   { max_width = 1280, max_height = 720, max_fps = 60 },
//! ]
//!
//! [[audio]]
//! codec = "aac"
//! max_channels = 6
//!
//! [subtitles]
//! soft = ["subrip", "ass"]
//! ```

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::fmt;
use std::str::FromStr;

/// Everything a device can play.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeviceProfile {
    /// Human-readable name, e.g. `"Raspberry Pi 3"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Containers the player can open.
    pub containers: Vec<Container>,
    /// Supported video codecs, each with its own limits.
    pub video: Vec<VideoSupport>,
    /// Supported audio codecs.
    pub audio: Vec<AudioSupport>,
    #[serde(default)]
    pub subtitles: SubtitleSupport,
    /// Overall bitrate limit (video + audio), e.g. for a slow network link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bitrate: Option<Bitrate>,
}

/// Limits for one video codec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoSupport {
    pub codec: VideoCodec,
    /// Supported codec profiles as ffprobe names them (`"High"`, `"Main 10"`),
    /// compared case-insensitively. Empty means any profile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub profiles: Vec<String>,
    /// Highest supported level (H.264 and HEVC), e.g. `"4.1"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_level: Option<Level>,
    /// Highest bits per colour sample. Most older hardware decoders need 8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bit_depth: Option<u8>,
    /// Resolution and frame-rate combinations the device handles. A video fits if any
    /// mode covers it. Empty means no resolution limit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modes: Vec<VideoMode>,
    /// Bitrate limit for this codec's video stream.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_bitrate: Option<Bitrate>,
}

/// A resolution/frame-rate limit, such as "up to 1080p at 30 fps".
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VideoMode {
    pub max_width: u32,
    pub max_height: u32,
    pub max_fps: f64,
}

/// Limits for one audio codec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioSupport {
    pub codec: AudioCodec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_channels: Option<u32>,
}

/// How the player handles subtitles.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubtitleSupport {
    /// Formats the player can show as selectable tracks. Empty (the default) means
    /// subtitles only work when burned into the video.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub soft: Vec<SubtitleCodec>,
    /// Formats the player loads by itself from a file next to the video
    /// (`Movie.en.srt` beside `Movie.mp4`). Such files can stay external instead of being
    /// muxed into the video. Empty (the default) means external files aren't loaded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sidecars: Vec<SubtitleCodec>,
}

// --- Codecs and containers -----------------------------------------------------------

macro_rules! codec_enum {
    (
        $(#[$meta:meta])* $name:ident {
            $( $(#[$vmeta:meta])* $variant:ident = $key:literal $(| $alias:literal)* ; ffprobe $($ff:pat_param)|+ $(if $guard:expr)? ),+ $(,)?
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            $( $(#[$vmeta])* #[serde(rename = $key $(, alias = $alias)*)] $variant ),+
        }

        impl $name {
            /// Map an ffprobe `codec_name` / `format_name` value to this type.
            pub fn from_ffprobe(name: &str) -> Option<Self> {
                match name {
                    $( $($ff)|+ $(if $guard)? => Some(Self::$variant), )+
                    _ => None,
                }
            }

            /// The name used in profile files.
            pub fn as_str(self) -> &'static str {
                match self { $( Self::$variant => $key ),+ }
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

codec_enum! {
    /// Video codecs. Profile files use the lower-case names (`"h264"`, `"hevc"` or `"h265"`).
    VideoCodec {
        H264 = "h264" | "avc"; ffprobe "h264",
        Hevc = "hevc" | "h265"; ffprobe "hevc",
        Vp8 = "vp8"; ffprobe "vp8",
        Vp9 = "vp9"; ffprobe "vp9",
        Av1 = "av1"; ffprobe "av1",
        Mpeg2 = "mpeg2" | "mpeg2video"; ffprobe "mpeg2video",
        Mpeg4 = "mpeg4"; ffprobe "mpeg4",
        Vc1 = "vc1"; ffprobe "vc1",
    }
}

codec_enum! {
    /// Audio codecs. `pcm` covers all of ffmpeg's `pcm_*` variants.
    AudioCodec {
        Aac = "aac"; ffprobe "aac",
        Mp3 = "mp3"; ffprobe "mp3",
        Mp2 = "mp2"; ffprobe "mp2",
        Ac3 = "ac3"; ffprobe "ac3",
        Eac3 = "eac3"; ffprobe "eac3",
        Dts = "dts"; ffprobe "dts",
        TrueHd = "truehd"; ffprobe "truehd",
        Opus = "opus"; ffprobe "opus",
        Vorbis = "vorbis"; ffprobe "vorbis",
        Flac = "flac"; ffprobe "flac",
        Alac = "alac"; ffprobe "alac",
        Pcm = "pcm"; ffprobe n if n.starts_with("pcm_"),
    }
}

codec_enum! {
    /// Subtitle formats.
    SubtitleCodec {
        Subrip = "subrip" | "srt"; ffprobe "subrip" | "srt",
        Ass = "ass" | "ssa"; ffprobe "ass" | "ssa",
        MovText = "mov_text"; ffprobe "mov_text",
        WebVtt = "webvtt"; ffprobe "webvtt" | "vtt",
        Pgs = "pgs" | "hdmv_pgs_subtitle"; ffprobe "hdmv_pgs_subtitle",
        DvdSub = "dvdsub" | "dvd_subtitle"; ffprobe "dvd_subtitle",
        DvbSub = "dvbsub" | "dvb_subtitle"; ffprobe "dvb_subtitle",
    }
}

codec_enum! {
    /// Containers. `mp4` includes MOV and M4V, `matroska` includes MKV and WebM, because
    /// ffprobe can't tell those apart by format name.
    Container {
        Mp4 = "mp4" | "mov" | "m4v"; ffprobe "mp4" | "mov",
        Matroska = "matroska" | "mkv" | "webm"; ffprobe "matroska" | "webm",
        MpegTs = "mpegts" | "ts"; ffprobe "mpegts",
        Avi = "avi"; ffprobe "avi",
    }
}

impl Container {
    /// Map ffprobe's comma-separated `format_name` (`"mov,mp4,m4a,3gp,3g2,mj2"`).
    pub fn from_format_name(format_name: &str) -> Option<Self> {
        format_name.split(',').find_map(Self::from_ffprobe)
    }
}

// --- Level ---------------------------------------------------------------------------

/// A codec level such as 4.1, written as `"4.1"` (or the number `4.1`) in profiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level {
    pub major: u8,
    pub minor: u8,
}

impl Level {
    /// Convert ffprobe's integer `level` for the given codec.
    /// H.264 reports ten times the level (41 = 4.1), HEVC thirty times (123 = 4.1).
    /// Other codecs return `None`.
    pub fn from_ffprobe(codec: VideoCodec, level: i32) -> Option<Self> {
        let tenths = match codec {
            VideoCodec::H264 => level,
            VideoCodec::Hevc if level % 3 == 0 => level / 3,
            _ => return None,
        };
        let tenths = u8::try_from(tenths).ok().filter(|t| *t > 0)?;
        Some(Level {
            major: tenths / 10,
            minor: tenths % 10,
        })
    }
}

impl FromStr for Level {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let bad = || format!("invalid level {s:?}, expected e.g. \"4.1\"");
        let (major, minor) = s.trim().split_once('.').unwrap_or((s.trim(), "0"));
        let major: u8 = major.parse().map_err(|_| bad())?;
        let minor: u8 = minor.parse().map_err(|_| bad())?;
        if minor > 9 || major == 0 {
            return Err(bad());
        }
        Ok(Level { major, minor })
    }
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

impl Serialize for Level {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Level {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Str(String),
            Int(u8),
            Float(f64),
        }
        let s = match Raw::deserialize(d)? {
            Raw::Str(s) => s,
            Raw::Int(i) => i.to_string(),
            Raw::Float(f) => format!("{f:.1}"),
        };
        s.parse().map_err(serde::de::Error::custom)
    }
}

// --- Bitrate -------------------------------------------------------------------------

/// Bits per second, written as a number or with a decimal suffix: `"192k"`, `"10M"`, `"1.5M"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bitrate(pub u64);

impl FromStr for Bitrate {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        let t = s.trim();
        let (num, mult) = match t.char_indices().last() {
            Some((i, 'k' | 'K')) => (&t[..i], 1e3),
            Some((i, 'm' | 'M')) => (&t[..i], 1e6),
            Some((i, 'g' | 'G')) => (&t[..i], 1e9),
            _ => (t, 1.0),
        };
        let v: f64 = num
            .trim()
            .parse()
            .map_err(|_| format!("invalid bitrate {s:?}, expected e.g. \"10M\""))?;
        if !v.is_finite() || v <= 0.0 {
            return Err(format!("invalid bitrate {s:?}"));
        }
        Ok(Bitrate((v * mult).round() as u64))
    }
}

impl fmt::Display for Bitrate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            b if b >= 1_000_000 && b % 100_000 == 0 => write!(f, "{}M", b as f64 / 1e6),
            b if b >= 1_000 && b % 1_000 == 0 => write!(f, "{}k", b / 1_000),
            b => write!(f, "{b}"),
        }
    }
}

impl Serialize for Bitrate {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(self.0)
    }
}

impl<'de> Deserialize<'de> for Bitrate {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Int(u64),
            Str(String),
        }
        match Raw::deserialize(d)? {
            Raw::Int(0) => Err(serde::de::Error::custom("bitrate must be above 0")),
            Raw::Int(i) => Ok(Bitrate(i)),
            Raw::Str(s) => s.parse().map_err(serde::de::Error::custom),
        }
    }
}

// --- Lookups used by the compatibility check ------------------------------------------

impl VideoMode {
    /// True if a `width`x`height` video at `fps` fits this mode. Portrait videos are
    /// compared with their sides swapped, since decoders limit pixel count, not orientation.
    /// A 0.5 % tolerance lets 29.97 fps fit a 30 fps limit.
    pub fn fits(&self, width: u32, height: u32, fps: Option<f64>) -> bool {
        let (long, short) = (width.max(height), width.min(height));
        let size_ok = long <= self.max_width.max(self.max_height)
            && short <= self.max_width.min(self.max_height);
        size_ok && fps.is_none_or(|f| f <= self.max_fps * 1.005)
    }
}

impl VideoSupport {
    /// True if `profile` (as ffprobe reports it) is allowed.
    pub fn allows_profile(&self, profile: &str) -> bool {
        self.profiles.is_empty()
            || self
                .profiles
                .iter()
                .any(|p| p.eq_ignore_ascii_case(profile))
    }

    /// True if any mode covers the video, or there are no modes.
    pub fn fits(&self, width: u32, height: u32, fps: Option<f64>) -> bool {
        self.modes.is_empty() || self.modes.iter().any(|m| m.fits(width, height, fps))
    }
}

impl DeviceProfile {
    pub fn video_support(&self, codec: VideoCodec) -> Option<&VideoSupport> {
        self.video.iter().find(|v| v.codec == codec)
    }

    pub fn audio_support(&self, codec: AudioCodec) -> Option<&AudioSupport> {
        self.audio.iter().find(|a| a.codec == codec)
    }

    pub fn supports_container(&self, container: Container) -> bool {
        self.containers.contains(&container)
    }

    pub fn supports_soft_subtitle(&self, codec: SubtitleCodec) -> bool {
        self.subtitles.soft.contains(&codec)
    }

    /// Whether the player loads subtitle files of this format next to the video.
    pub fn loads_sidecar(&self, codec: SubtitleCodec) -> bool {
        self.subtitles.sidecars.contains(&codec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels() {
        assert_eq!("4.1".parse::<Level>(), Ok(Level { major: 4, minor: 1 }));
        assert_eq!("5".parse::<Level>(), Ok(Level { major: 5, minor: 0 }));
        assert!("4.10".parse::<Level>().is_err());
        assert!("x".parse::<Level>().is_err());
        assert!("4.1".parse::<Level>().unwrap() < "4.2".parse().unwrap());
        assert!("4.2".parse::<Level>().unwrap() < "5.0".parse().unwrap());

        let l41 = Some(Level { major: 4, minor: 1 });
        assert_eq!(Level::from_ffprobe(VideoCodec::H264, 41), l41);
        assert_eq!(Level::from_ffprobe(VideoCodec::Hevc, 123), l41);
        assert_eq!(
            Level::from_ffprobe(VideoCodec::Hevc, 150),
            Some(Level { major: 5, minor: 0 })
        );
        assert_eq!(Level::from_ffprobe(VideoCodec::Vp9, 41), None);
        assert_eq!(Level::from_ffprobe(VideoCodec::H264, -99), None);
    }

    #[test]
    fn bitrates() {
        assert_eq!("192k".parse::<Bitrate>(), Ok(Bitrate(192_000)));
        assert_eq!("10M".parse::<Bitrate>(), Ok(Bitrate(10_000_000)));
        assert_eq!("1.5M".parse::<Bitrate>(), Ok(Bitrate(1_500_000)));
        assert_eq!("8000".parse::<Bitrate>(), Ok(Bitrate(8000)));
        assert!("fast".parse::<Bitrate>().is_err());
        assert!("-1M".parse::<Bitrate>().is_err());
        assert_eq!(Bitrate(10_000_000).to_string(), "10M");
        assert_eq!(Bitrate(1_500_000).to_string(), "1.5M");
        assert_eq!(Bitrate(192_000).to_string(), "192k");
    }

    #[test]
    fn codec_mapping() {
        assert_eq!(VideoCodec::from_ffprobe("hevc"), Some(VideoCodec::Hevc));
        assert_eq!(AudioCodec::from_ffprobe("pcm_s24le"), Some(AudioCodec::Pcm));
        assert_eq!(
            SubtitleCodec::from_ffprobe("hdmv_pgs_subtitle"),
            Some(SubtitleCodec::Pgs)
        );
        assert_eq!(
            Container::from_format_name("mov,mp4,m4a,3gp,3g2,mj2"),
            Some(Container::Mp4)
        );
        assert_eq!(
            Container::from_format_name("matroska,webm"),
            Some(Container::Matroska)
        );
        assert_eq!(VideoCodec::from_ffprobe("prores"), None);
    }

    #[test]
    fn modes() {
        let p1080 = VideoMode {
            max_width: 1920,
            max_height: 1080,
            max_fps: 30.0,
        };
        assert!(p1080.fits(1920, 800, Some(23.976)));
        assert!(p1080.fits(1920, 1080, Some(29.97)));
        assert!(p1080.fits(1080, 1920, Some(30.0))); // portrait
        assert!(p1080.fits(1280, 720, None));
        assert!(!p1080.fits(1920, 1080, Some(60.0)));
        assert!(!p1080.fits(3840, 2160, Some(24.0)));
    }

    #[test]
    fn profile_names() {
        let v = VideoSupport {
            codec: VideoCodec::H264,
            profiles: vec!["High".into()],
            max_level: None,
            max_bit_depth: None,
            modes: vec![],
            max_bitrate: None,
        };
        assert!(v.allows_profile("high"));
        assert!(!v.allows_profile("High 10"));
        assert!(v.fits(7680, 4320, Some(120.0))); // no modes = no limit
    }
}

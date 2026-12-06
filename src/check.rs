//! Can a device play a file as it is?
//!
//! [`check`] compares a file's [`Probe`], the tracks chosen by [`select`](crate::select())
//! and a [`DeviceProfile`], and returns a [`Report`]: the overall [`Verdict`], what to do
//! with each stream, and every problem found with the fix it needs.
//!
//! A file only counts as compatible if the device would play it *the way the selection
//! intends*: the chosen audio track must be the one the player picks, and the chosen
//! subtitles must be shown. The player is assumed to play the audio track flagged
//! default (or the first one), and to show the subtitle track flagged default. An external
//! subtitle file counts as shown when the device lists its format in `subtitles.sidecars`.
//!
//! Values a file doesn't report (often stream bitrates in MKV files, sometimes the codec
//! profile) are not held against it; [`Report::notes`] lists what couldn't be checked.

use crate::probe::{Probe, Stream, StreamKind};
use crate::profile::{AudioCodec, Container, DeviceProfile, Level, SubtitleCodec, VideoCodec};
use crate::select::{Selection, SubtitleSource};
use std::fmt;

/// Options that aren't device capabilities.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CheckOptions {
    /// Always burn the selected subtitles into the video, even if the device could show
    /// them as a soft track. Useful when the player's subtitle setting can't be trusted.
    pub burn_subtitles: bool,
}

/// The overall answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Verdict {
    /// Plays as it is.
    Compatible,
    /// All streams can be copied, but the file needs repackaging: another container,
    /// different default flags, or an external subtitle muxed in.
    Remux,
    /// At least one stream must be re-encoded; [`Report::video`] and [`Report::audio`]
    /// say which.
    Transcode,
}

/// What to do with a video or audio stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamAction {
    /// No stream of this kind was selected.
    None,
    /// The stream can be copied unchanged.
    Copy,
    /// The stream must be re-encoded.
    Transcode,
}

/// What to do with the selected subtitles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubtitleAction {
    /// No subtitles were selected.
    None,
    /// Already a soft track the player shows by default.
    AsIs,
    /// Keep as a soft track, but it must be muxed in or flagged default.
    Soft,
    /// Burn into the video (requires transcoding the video).
    Burn,
    /// An external file the player loads by itself: keep it next to the video.
    Sidecar,
}

/// How a problem can be fixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Fix {
    Remux,
    TranscodeAudio,
    TranscodeVideo,
}

/// One reason the file doesn't play as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    pub fix: Fix,
    pub problem: Problem,
}

/// What's wrong. [`fmt::Display`] gives a sentence suitable for logs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    Container {
        format: Option<String>,
    },
    UnknownVideoCodec {
        codec: Option<String>,
    },
    VideoCodec {
        codec: VideoCodec,
    },
    VideoProfile {
        codec: VideoCodec,
        profile: String,
    },
    VideoLevel {
        level: Level,
        max: Level,
    },
    BitDepth {
        depth: u8,
        max: u8,
    },
    Resolution {
        width: u32,
        height: u32,
        fps: Option<String>,
    },
    VideoBitrate {
        bitrate: u64,
        max: u64,
    },
    TotalBitrate {
        bitrate: u64,
        max: u64,
    },
    UnknownAudioCodec {
        codec: Option<String>,
    },
    AudioCodec {
        codec: AudioCodec,
    },
    AudioChannels {
        channels: u32,
        max: u32,
    },
    /// The player would pick another audio track than the selected one.
    AudioNotDefault {
        selected: u32,
        played: u32,
    },
    /// The selected subtitles can't be shown as a soft track (or burning was requested).
    SubtitleBurnIn {
        reason: BurnReason,
    },
    /// The selected embedded subtitle track isn't the one the player shows.
    SubtitleNotDefault {
        selected: u32,
    },
    /// The selected subtitles are an external file that must be muxed in.
    SubtitleExternal {
        file_name: String,
    },
}

/// Why subtitles have to be burned in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BurnReason {
    Requested,
    NoSoftSupport,
    UnsupportedFormat { format: String },
}

/// The result of [`check`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub verdict: Verdict,
    pub video: StreamAction,
    pub audio: StreamAction,
    pub subtitle: SubtitleAction,
    pub issues: Vec<Issue>,
    /// Things that couldn't be checked because the file doesn't report them.
    pub notes: Vec<String>,
}

/// Check whether `device` can play the file described by `probe`, using the tracks in
/// `selection`.
pub fn check(
    probe: &Probe,
    selection: &Selection,
    device: &DeviceProfile,
    opts: &CheckOptions,
) -> Report {
    let mut c = Checker {
        issues: Vec::new(),
        notes: Vec::new(),
    };

    c.container(probe, device);
    let video_stream = selection.video.as_ref().and_then(|v| probe.stream(v.index));
    if let Some(v) = video_stream {
        c.video(v, device);
    }
    c.total_bitrate(probe, device);
    let audio_stream = selection.audio.as_ref().and_then(|a| probe.stream(a.index));
    if let Some(a) = audio_stream {
        c.audio(probe, a, device);
    }
    let subtitle = c.subtitle(probe, selection, device, opts);

    let has = |f: Fix| c.issues.iter().any(|i| i.fix == f);
    let action = |present: bool, fix: Fix| match (present, has(fix)) {
        (false, _) => StreamAction::None,
        (true, false) => StreamAction::Copy,
        (true, true) => StreamAction::Transcode,
    };
    let video = action(video_stream.is_some(), Fix::TranscodeVideo);
    let audio = action(audio_stream.is_some(), Fix::TranscodeAudio);
    let verdict = match c.issues.iter().map(|i| i.fix).max() {
        None => Verdict::Compatible,
        Some(Fix::Remux) => Verdict::Remux,
        Some(_) => Verdict::Transcode,
    };

    Report {
        verdict,
        video,
        audio,
        subtitle,
        issues: c.issues,
        notes: c.notes,
    }
}

struct Checker {
    issues: Vec<Issue>,
    notes: Vec<String>,
}

impl Checker {
    fn issue(&mut self, fix: Fix, problem: Problem) {
        self.issues.push(Issue { fix, problem });
    }

    fn container(&mut self, probe: &Probe, device: &DeviceProfile) {
        let format = probe.format.format_name.clone();
        let ok = format
            .as_deref()
            .and_then(Container::from_format_name)
            .is_some_and(|c| device.supports_container(c));
        if !ok {
            self.issue(Fix::Remux, Problem::Container { format });
        }
    }

    fn video(&mut self, s: &Stream, device: &DeviceProfile) {
        let Some(codec) = s.codec_name.as_deref().and_then(VideoCodec::from_ffprobe) else {
            return self.issue(
                Fix::TranscodeVideo,
                Problem::UnknownVideoCodec {
                    codec: s.codec_name.clone(),
                },
            );
        };
        let Some(support) = device.video_support(codec) else {
            return self.issue(Fix::TranscodeVideo, Problem::VideoCodec { codec });
        };

        match s.profile.as_deref() {
            Some(p) if !support.allows_profile(p) => self.issue(
                Fix::TranscodeVideo,
                Problem::VideoProfile {
                    codec,
                    profile: p.to_owned(),
                },
            ),
            None if !support.profiles.is_empty() => {
                self.notes.push("video profile unknown, not checked".into())
            }
            _ => {}
        }

        if let Some(max) = support.max_level {
            match s.level.and_then(|l| Level::from_ffprobe(codec, l)) {
                Some(level) if level > max => {
                    self.issue(Fix::TranscodeVideo, Problem::VideoLevel { level, max })
                }
                Some(_) => {}
                None => self.notes.push("video level unknown, not checked".into()),
            }
        }

        if let (Some(max), Some(depth)) = (support.max_bit_depth, s.bit_depth())
            && depth > max
        {
            self.issue(Fix::TranscodeVideo, Problem::BitDepth { depth, max });
        }

        let fps = s.frame_rate();
        match (s.width, s.height) {
            (Some(w), Some(h)) if !support.fits(w, h, fps.map(|r| r.as_f64())) => self.issue(
                Fix::TranscodeVideo,
                Problem::Resolution {
                    width: w,
                    height: h,
                    fps: fps.map(|r| format!("{:.3}", r.as_f64())),
                },
            ),
            (Some(_), Some(_)) => {}
            _ if !support.modes.is_empty() => self
                .notes
                .push("video resolution unknown, not checked".into()),
            _ => {}
        }

        if let Some(max) = support.max_bitrate {
            match s.bit_rate {
                Some(b) if b > max.0 => self.issue(
                    Fix::TranscodeVideo,
                    Problem::VideoBitrate {
                        bitrate: b,
                        max: max.0,
                    },
                ),
                Some(_) => {}
                None => self.notes.push("video bitrate unknown, not checked".into()),
            }
        }
    }

    fn total_bitrate(&mut self, probe: &Probe, device: &DeviceProfile) {
        let Some(max) = device.max_bitrate else {
            return;
        };
        match probe.format.bit_rate {
            Some(b) if b > max.0 => self.issue(
                Fix::TranscodeVideo,
                Problem::TotalBitrate {
                    bitrate: b,
                    max: max.0,
                },
            ),
            Some(_) => {}
            None => self
                .notes
                .push("overall bitrate unknown, not checked".into()),
        }
    }

    fn audio(&mut self, probe: &Probe, s: &Stream, device: &DeviceProfile) {
        match s.codec_name.as_deref().and_then(AudioCodec::from_ffprobe) {
            None => self.issue(
                Fix::TranscodeAudio,
                Problem::UnknownAudioCodec {
                    codec: s.codec_name.clone(),
                },
            ),
            Some(codec) => match device.audio_support(codec) {
                None => self.issue(Fix::TranscodeAudio, Problem::AudioCodec { codec }),
                Some(support) => {
                    if let (Some(max), Some(ch)) = (support.max_channels, s.channels)
                        && ch > max
                    {
                        self.issue(
                            Fix::TranscodeAudio,
                            Problem::AudioChannels { channels: ch, max },
                        );
                    }
                }
            },
        }

        let played = played_track(probe, StreamKind::Audio);
        if let Some(played) = played
            && played != s.index
        {
            self.issue(
                Fix::Remux,
                Problem::AudioNotDefault {
                    selected: s.index,
                    played,
                },
            );
        }
    }

    fn subtitle(
        &mut self,
        probe: &Probe,
        selection: &Selection,
        device: &DeviceProfile,
        opts: &CheckOptions,
    ) -> SubtitleAction {
        let Some(pick) = &selection.subtitle else {
            return SubtitleAction::None;
        };

        let (format, embedded_index) = match &pick.source {
            SubtitleSource::Embedded { index, codec, .. } => {
                (codec.clone().unwrap_or_default(), Some(*index))
            }
            SubtitleSource::External { format, .. } => (format.clone(), None),
        };

        let burn = |reason| Issue {
            fix: Fix::TranscodeVideo,
            problem: Problem::SubtitleBurnIn { reason },
        };
        if opts.burn_subtitles {
            self.issues.push(burn(BurnReason::Requested));
            return SubtitleAction::Burn;
        }
        if matches!(pick.source, SubtitleSource::External { .. })
            && SubtitleCodec::from_ffprobe(&format).is_some_and(|c| device.loads_sidecar(c))
        {
            return SubtitleAction::Sidecar;
        }
        if device.subtitles.soft.is_empty() {
            self.issues.push(burn(BurnReason::NoSoftSupport));
            return SubtitleAction::Burn;
        }
        if !SubtitleCodec::from_ffprobe(&format).is_some_and(|c| device.supports_soft_subtitle(c)) {
            self.issues
                .push(burn(BurnReason::UnsupportedFormat { format }));
            return SubtitleAction::Burn;
        }

        match (&pick.source, embedded_index) {
            (SubtitleSource::External { file_name, .. }, _) => {
                self.issue(
                    Fix::Remux,
                    Problem::SubtitleExternal {
                        file_name: file_name.clone(),
                    },
                );
                SubtitleAction::Soft
            }
            (_, Some(index)) if shown_subtitle(probe) != Some(index) => {
                self.issue(Fix::Remux, Problem::SubtitleNotDefault { selected: index });
                SubtitleAction::Soft
            }
            _ => SubtitleAction::AsIs,
        }
    }
}

/// The track a player picks: the first flagged default, else the first of its kind.
fn played_track(probe: &Probe, kind: StreamKind) -> Option<u32> {
    let mut tracks = probe.streams_of(kind);
    let first = probe.streams_of(kind).next()?;
    Some(
        tracks
            .find(|s| s.disposition.default)
            .unwrap_or(first)
            .index,
    )
}

/// The subtitle track a player shows without being asked: the first flagged default.
fn shown_subtitle(probe: &Probe) -> Option<u32> {
    probe
        .streams_of(StreamKind::Subtitle)
        .find(|s| s.disposition.default)
        .map(|s| s.index)
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Compatible => "compatible",
            Self::Remux => "remux",
            Self::Transcode => "transcode",
        })
    }
}

impl fmt::Display for Fix {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Remux => "remux",
            Self::TranscodeAudio => "transcode audio",
            Self::TranscodeVideo => "transcode video",
        })
    }
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.problem, self.fix)
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mbps = |b: &u64| *b as f64 / 1e6;
        match self {
            Self::Container { format: Some(c) } => write!(f, "container {c} is not supported"),
            Self::Container { format: None } => write!(f, "container is unknown"),
            Self::UnknownVideoCodec { codec } => {
                write!(
                    f,
                    "video codec {} is unknown",
                    codec.as_deref().unwrap_or("(none)")
                )
            }
            Self::VideoCodec { codec } => write!(f, "video codec {codec} is not supported"),
            Self::VideoProfile { codec, profile } => {
                write!(f, "{codec} profile {profile} is not supported")
            }
            Self::VideoLevel { level, max } => write!(f, "video level {level} is above {max}"),
            Self::BitDepth { depth, max } => {
                write!(f, "{depth}-bit video, device supports {max}-bit")
            }
            Self::Resolution { width, height, fps } => match fps {
                Some(fps) => write!(
                    f,
                    "{width}x{height} at {fps} fps exceeds the device's limits"
                ),
                None => write!(f, "{width}x{height} exceeds the device's limits"),
            },
            Self::VideoBitrate { bitrate, max } => {
                write!(
                    f,
                    "video bitrate {:.1} Mbps is above {:.1} Mbps",
                    mbps(bitrate),
                    mbps(max)
                )
            }
            Self::TotalBitrate { bitrate, max } => {
                write!(
                    f,
                    "overall bitrate {:.1} Mbps is above {:.1} Mbps",
                    mbps(bitrate),
                    mbps(max)
                )
            }
            Self::UnknownAudioCodec { codec } => {
                write!(
                    f,
                    "audio codec {} is unknown",
                    codec.as_deref().unwrap_or("(none)")
                )
            }
            Self::AudioCodec { codec } => write!(f, "audio codec {codec} is not supported"),
            Self::AudioChannels { channels, max } => {
                write!(f, "{channels} audio channels, device supports {max}")
            }
            Self::AudioNotDefault { selected, played } => {
                write!(
                    f,
                    "player would play audio #{played} instead of #{selected}"
                )
            }
            Self::SubtitleBurnIn { reason } => match reason {
                BurnReason::Requested => write!(f, "subtitles must be burned in (requested)"),
                BurnReason::NoSoftSupport => {
                    write!(f, "subtitles must be burned in (no soft subtitle support)")
                }
                BurnReason::UnsupportedFormat { format } => {
                    write!(
                        f,
                        "subtitles must be burned in ({format} not supported as a soft track)"
                    )
                }
            },
            Self::SubtitleNotDefault { selected } => {
                write!(
                    f,
                    "subtitle #{selected} is not the track the player shows by default"
                )
            }
            Self::SubtitleExternal { file_name } => {
                write!(f, "external subtitles {file_name} must be muxed in")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select::{SelectOptions, select};
    use crate::sidecar::find_sidecars;

    /// Roughly a Raspberry Pi 3: H.264 up to 4.1, 1080p30 / 720p60, MP4 or MKV.
    fn pi3(soft: &str) -> DeviceProfile {
        toml::from_str(&format!(
            r#"
            containers = ["mp4", "mkv"]
            [[video]]
            codec = "h264"
            profiles = ["Constrained Baseline", "Main", "High"]
            max_level = "4.1"
            max_bit_depth = 8
            modes = [{{ max_width = 1920, max_height = 1080, max_fps = 30 }},
                     {{ max_width = 1280, max_height = 720, max_fps = 60 }}]
            max_bitrate = "20M"
            [[audio]]
            codec = "aac"
            max_channels = 6
            [subtitles]
            soft = [{soft}]
            "#
        ))
        .unwrap()
    }

    /// An MP4 with one H.264 video and one AAC stereo track. `video` is a JSON object whose
    /// fields override the video stream's; `extra` appends more streams.
    fn mp4(video: &str, extra: &str) -> Probe {
        let mut json: serde_json::Value = serde_json::from_str(&format!(
            r#"{{"format":{{"format_name":"mov,mp4,m4a,3gp,3g2,mj2","bit_rate":"8000000"}},
                "streams":[{{"index":0,"codec_type":"video","codec_name":"h264","profile":"High",
                             "level":41,"width":1920,"height":1080,"pix_fmt":"yuv420p",
                             "avg_frame_rate":"24000/1001","bit_rate":"7000000"}},
                           {{"index":1,"codec_type":"audio","codec_name":"aac","channels":2,
                             "disposition":{{"default":1}}}}{extra}]}}"#
        ))
        .unwrap();
        if !video.is_empty() {
            let overrides: serde_json::Map<String, serde_json::Value> =
                serde_json::from_str(video).unwrap();
            json["streams"][0]
                .as_object_mut()
                .unwrap()
                .extend(overrides);
        }
        serde_json::from_value(json).unwrap()
    }

    fn run(probe: &Probe, device: &DeviceProfile, opts: &CheckOptions) -> Report {
        let sel = select(
            probe,
            &[],
            &SelectOptions {
                subtitle_languages: vec!["en".into()],
                ..Default::default()
            },
        );
        check(probe, &sel, device, opts)
    }

    fn problems(r: &Report) -> Vec<String> {
        r.issues.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn compatible() {
        let r = run(&mp4("", ""), &pi3(""), &CheckOptions::default());
        assert_eq!(r.verdict, Verdict::Compatible, "{:?}", problems(&r));
        assert_eq!(
            (r.video, r.audio, r.subtitle),
            (StreamAction::Copy, StreamAction::Copy, SubtitleAction::None)
        );
        assert!(r.notes.is_empty());
    }

    #[test]
    fn video_limits() {
        for (field, expected) in [
            (r#"{"avg_frame_rate":"60/1"}"#, "exceeds"),
            (r#"{"level":51}"#, "level 5.1"),
            (r#"{"profile":"High 10"}"#, "profile"),
            (r#"{"pix_fmt":"yuv420p10le"}"#, "10-bit"),
            (r#"{"bit_rate":"30000000"}"#, "video bitrate"),
            (r#"{"codec_name":"hevc"}"#, "not supported"),
            (r#"{"codec_name":"prores"}"#, "unknown"),
        ] {
            let r = run(&mp4(field, ""), &pi3(""), &CheckOptions::default());
            assert_eq!(
                (r.verdict, r.video, r.audio),
                (
                    Verdict::Transcode,
                    StreamAction::Transcode,
                    StreamAction::Copy
                )
            );
            assert!(
                problems(&r)[0].contains(expected),
                "{field}: {:?}",
                problems(&r)
            );
        }
    }

    #[test]
    fn audio_only_transcode() {
        let extra = r#",{"index":2,"codec_type":"audio","codec_name":"dts","channels":6}"#;
        let p = Probe {
            streams: {
                let mut s = mp4("", extra).streams;
                s.swap_remove(1);
                s
            },
            ..mp4("", "")
        };
        // only a DTS track left, flagged nothing: it's both selected and played
        let r = run(&p, &pi3(""), &CheckOptions::default());
        assert_eq!(
            (r.verdict, r.video, r.audio),
            (
                Verdict::Transcode,
                StreamAction::Copy,
                StreamAction::Transcode
            )
        );
    }

    #[test]
    fn default_dub_needs_remux() {
        let p = Probe::from_json(&format!(
            r#"{{"format":{{"format_name":"matroska,webm"}},"streams":[{},{},{}]}}"#,
            r#"{"index":0,"codec_type":"video","codec_name":"h264","profile":"High","level":40,"width":1280,"height":720,"pix_fmt":"yuv420p","avg_frame_rate":"25/1"}"#,
            r#"{"index":1,"codec_type":"audio","codec_name":"aac","channels":2,"tags":{"title":"Finnish Dub"},"disposition":{"default":1}}"#,
            r#"{"index":2,"codec_type":"audio","codec_name":"aac","channels":2,"tags":{"language":"jpn"}}"#,
        ))
        .unwrap();
        let r = run(&p, &pi3(""), &CheckOptions::default());
        assert_eq!(r.verdict, Verdict::Remux);
        assert_eq!(
            problems(&r),
            ["player would play audio #1 instead of #2 (remux)"]
        );
        assert_eq!(r.notes, ["video bitrate unknown, not checked"]);
    }

    #[test]
    fn container() {
        let mut p = mp4("", "");
        p.format.format_name = Some("avi".into());
        let r = run(&p, &pi3(""), &CheckOptions::default());
        assert_eq!((r.verdict, r.video), (Verdict::Remux, StreamAction::Copy));
    }

    #[test]
    fn subtitles() {
        let sub = |default: u8| {
            format!(
                r#",{{"index":2,"codec_type":"subtitle","codec_name":"subrip","tags":{{"language":"eng"}},
                     "disposition":{{"default":{default}}}}}"#
            )
        };
        let opts = CheckOptions::default();

        // no soft support: burn in
        let r = run(&mp4("", &sub(1)), &pi3(""), &opts);
        assert_eq!(
            (r.verdict, r.video, r.subtitle),
            (
                Verdict::Transcode,
                StreamAction::Transcode,
                SubtitleAction::Burn
            )
        );

        // soft support, already the default track
        let r = run(&mp4("", &sub(1)), &pi3(r#""srt""#), &opts);
        assert_eq!(
            (r.verdict, r.subtitle),
            (Verdict::Compatible, SubtitleAction::AsIs)
        );

        // soft support, but not flagged default
        let r = run(&mp4("", &sub(0)), &pi3(r#""srt""#), &opts);
        assert_eq!(
            (r.verdict, r.subtitle),
            (Verdict::Remux, SubtitleAction::Soft)
        );

        // supported, but burning requested
        let r = run(
            &mp4("", &sub(1)),
            &pi3(r#""srt""#),
            &CheckOptions {
                burn_subtitles: true,
            },
        );
        assert_eq!(
            (r.verdict, r.subtitle),
            (Verdict::Transcode, SubtitleAction::Burn)
        );

        // format the device can't show softly
        let r = run(&mp4("", &sub(1)), &pi3(r#""pgs""#), &opts);
        assert!(
            problems(&r)[0].contains("subrip not supported"),
            "{:?}",
            problems(&r)
        );
    }

    #[test]
    fn external_subtitles_are_muxed() {
        let p = mp4("", "");
        let cars = find_sidecars("Movie.mp4", ["Movie.en.srt"]);
        let opts = SelectOptions {
            subtitle_languages: vec!["en".into()],
            ..Default::default()
        };
        let sel = select(&p, &cars, &opts);
        let r = check(&p, &sel, &pi3(r#""srt""#), &CheckOptions::default());
        assert_eq!(
            (r.verdict, r.subtitle),
            (Verdict::Remux, SubtitleAction::Soft)
        );
        assert_eq!(
            problems(&r),
            ["external subtitles Movie.en.srt must be muxed in (remux)"]
        );
    }

    #[test]
    fn players_that_load_sidecars() {
        let p = mp4("", "");
        let cars = find_sidecars("Movie.mp4", ["Movie.en.srt"]);
        let opts = SelectOptions {
            subtitle_languages: vec!["en".into()],
            ..Default::default()
        };
        let sel = select(&p, &cars, &opts);
        let mut device = pi3(r#""srt""#);
        device.subtitles.sidecars = vec![SubtitleCodec::Subrip];

        // the file stays next to the video: nothing to do
        let r = check(&p, &sel, &device, &CheckOptions::default());
        assert_eq!(
            (r.verdict, r.subtitle),
            (Verdict::Compatible, SubtitleAction::Sidecar)
        );
        assert!(r.issues.is_empty());

        // even without soft subtitle support for embedded tracks
        device.subtitles.soft.clear();
        let r = check(&p, &sel, &device, &CheckOptions::default());
        assert_eq!(r.subtitle, SubtitleAction::Sidecar);

        // burning on request still wins
        let r = check(
            &p,
            &sel,
            &device,
            &CheckOptions {
                burn_subtitles: true,
            },
        );
        assert_eq!(r.subtitle, SubtitleAction::Burn);

        // a format the player doesn't load is muxed in as before
        let ass = find_sidecars("Movie.mp4", ["Movie.en.ass"]);
        let sel = select(&p, &ass, &opts);
        let r = check(&p, &sel, &pi3(r#""srt", "ass""#), &CheckOptions::default());
        assert_eq!(
            (r.verdict, r.subtitle),
            (Verdict::Remux, SubtitleAction::Soft)
        );
    }

    #[test]
    fn total_bitrate() {
        let mut p = mp4("", "");
        p.format.bit_rate = Some(50_000_000);
        let mut d = pi3("");
        d.max_bitrate = Some(crate::profile::Bitrate(40_000_000));
        assert_eq!(
            run(&p, &d, &CheckOptions::default()).video,
            StreamAction::Transcode
        );
    }
}

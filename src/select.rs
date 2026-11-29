//! Choosing which video, audio and subtitle tracks to use.
//!
//! Video files rarely say which audio track is the original, so the rules work from
//! the hints that are available (disposition flags, track titles, track order) and
//! every pick carries a reason that can be logged.
//!
//! **Audio** (default, [`AudioPreference::Original`]), first match wins:
//! 1. the only audio track,
//! 2. a track flagged *original*,
//! 3. the default track, unless it's a dub, commentary or audio description,
//! 4. the first track that isn't one of those,
//! 5. the first track at all.
//!
//! **Subtitles**, for each language in [`SelectOptions::subtitle_languages`] in order:
//! the variant order in [`SelectOptions::subtitle_variants`] decides (default: full,
//! then SDH, then forced-only). Within the same variant, an external sidecar file beats
//! an embedded track (configurable). Embedded tracks whose codec can't be rendered
//! (e.g. closed captions inside the video stream) are skipped.

use crate::lang;
use crate::probe::{Probe, Stream, StreamKind};
use crate::sidecar::Sidecar;
use std::fmt;

/// What a subtitle track contains.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SubtitleVariant {
    /// All spoken dialogue (and usually signs and on-screen text), no sound descriptions.
    Full,
    /// Subtitles for the deaf and hard of hearing: all dialogue plus non-speech
    /// information such as "[door slams]", "(laughing)", speaker names and song lyrics.
    Sdh,
    /// Only the parts a viewer who understands the main language still needs:
    /// foreign-language dialogue, signs and on-screen text.
    Forced,
}

impl SubtitleVariant {
    /// The default preference order: full, then SDH, then forced-only.
    pub const DEFAULT_ORDER: [SubtitleVariant; 3] = [Self::Full, Self::Sdh, Self::Forced];
}

/// How a subtitle track is stored, which decides how it can be burned in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleKind {
    /// SRT, ASS, WebVTT, mov_text: rendered by libass.
    Text,
    /// PGS, DVD, DVB: bitmaps, overlaid directly.
    Image,
    /// Something ffmpeg can't render as a subtitle track.
    Unknown,
}

impl SubtitleKind {
    pub fn from_codec(codec: Option<&str>) -> Self {
        match codec.unwrap_or("") {
            "subrip" | "srt" | "ass" | "ssa" | "mov_text" | "webvtt" | "text" => Self::Text,
            "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub" => Self::Image,
            _ => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AudioPreference {
    /// Guess the original-language track.
    #[default]
    Original,
    /// First track in this language (falls back to `Original` if there is none).
    Language(String),
    /// This exact stream index (falls back to `Original` if it isn't an audio stream).
    Index(u32),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SubtitlePreference {
    /// Use the ranking rules with `subtitle_languages`.
    #[default]
    Auto,
    /// This exact embedded stream index.
    Index(u32),
    /// This sidecar file name.
    External(String),
    /// No subtitles.
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectOptions {
    /// Subtitle languages in order of preference, any code style (`"en"`, `"eng"`).
    /// Empty means no subtitles are picked automatically.
    pub subtitle_languages: Vec<String>,
    pub audio: AudioPreference,
    pub subtitle: SubtitlePreference,
    /// Acceptable subtitle variants, most preferred first. Variants left out are never
    /// picked automatically, e.g. `[Sdh, Full]` prefers SDH and never uses forced-only.
    /// Default: [`SubtitleVariant::DEFAULT_ORDER`].
    pub subtitle_variants: Vec<SubtitleVariant>,
    /// Prefer a sidecar file over an embedded track of the same variant. Default: true.
    pub prefer_external_subtitles: bool,
}

impl Default for SelectOptions {
    fn default() -> Self {
        Self {
            subtitle_languages: Vec::new(),
            audio: AudioPreference::Original,
            subtitle: SubtitlePreference::Auto,
            subtitle_variants: SubtitleVariant::DEFAULT_ORDER.to_vec(),
            prefer_external_subtitles: true,
        }
    }
}

/// The chosen tracks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Selection {
    pub video: Option<VideoPick>,
    pub audio: Option<AudioPick>,
    pub subtitle: Option<SubtitlePick>,
    /// Things worth logging, e.g. an override that couldn't be applied.
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPick {
    pub index: u32,
    pub reason: VideoReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoReason {
    Only,
    Default,
    First,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioPick {
    pub index: u32,
    /// Normalised language code, if the track has one.
    pub language: Option<String>,
    pub reason: AudioReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioReason {
    Override,
    RequestedLanguage,
    Only,
    FlaggedOriginal,
    DefaultNotExtra,
    FirstNotExtra,
    /// Every track looked like a dub or an extra; the first one was used.
    Fallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubtitleSource {
    Embedded {
        index: u32,
        codec: Option<String>,
        kind: SubtitleKind,
    },
    External {
        file_name: String,
        format: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitlePick {
    pub source: SubtitleSource,
    /// Normalised language code, if known.
    pub language: Option<String>,
    pub variant: SubtitleVariant,
    pub reason: SubtitleReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubtitleReason {
    Override,
    /// Matched the `rank`-th entry (0-based) of `subtitle_languages`.
    PreferredLanguage {
        rank: usize,
    },
}

/// Pick tracks from `probe`. `sidecars` are the video's external subtitle files
/// (see [`crate::find_sidecars`]); pass `&[]` if there are none.
pub fn select(probe: &Probe, sidecars: &[Sidecar], opts: &SelectOptions) -> Selection {
    let mut notes = Vec::new();
    let video = select_video(probe);
    let audio = select_audio(probe, &opts.audio, &mut notes);
    let subtitle = select_subtitle(probe, sidecars, opts, &mut notes);
    Selection {
        video,
        audio,
        subtitle,
        notes,
    }
}

fn select_video(probe: &Probe) -> Option<VideoPick> {
    let videos: Vec<_> = probe
        .streams_of(StreamKind::Video)
        .filter(|s| !s.is_cover_art())
        .collect();
    let (stream, reason) = match videos.as_slice() {
        [] => return None,
        [only] => (*only, VideoReason::Only),
        all => match all.iter().find(|s| s.disposition.default) {
            Some(d) => (*d, VideoReason::Default),
            None => (all[0], VideoReason::First),
        },
    };
    Some(VideoPick {
        index: stream.index,
        reason,
    })
}

fn select_audio(
    probe: &Probe,
    pref: &AudioPreference,
    notes: &mut Vec<String>,
) -> Option<AudioPick> {
    let audio: Vec<&Stream> = probe.streams_of(StreamKind::Audio).collect();
    if audio.is_empty() {
        return None;
    }
    let pick = |s: &Stream, reason| AudioPick {
        index: s.index,
        language: s.language().map(lang::normalize),
        reason,
    };

    match pref {
        AudioPreference::Original => {}
        AudioPreference::Index(i) => match audio.iter().find(|s| s.index == *i) {
            Some(s) => return Some(pick(s, AudioReason::Override)),
            None => notes.push(format!(
                "requested audio stream #{i} not found, guessing original"
            )),
        },
        AudioPreference::Language(l) => {
            let matching = |s: &&&Stream| s.language().is_some_and(|sl| lang::same(sl, l));
            let found = audio
                .iter()
                .filter(matching)
                .find(|s| !is_audio_extra(s))
                .or_else(|| audio.iter().find(matching));
            match found {
                Some(s) => return Some(pick(s, AudioReason::RequestedLanguage)),
                None => notes.push(format!(
                    "no audio in requested language {l:?}, guessing original"
                )),
            }
        }
    }

    if let [only] = audio.as_slice() {
        return Some(pick(only, AudioReason::Only));
    }
    if let Some(s) = audio.iter().find(|s| s.disposition.original) {
        return Some(pick(s, AudioReason::FlaggedOriginal));
    }
    let clean: Vec<&Stream> = audio
        .iter()
        .copied()
        .filter(|s| !is_audio_extra(s))
        .collect();
    if let Some(s) = clean.iter().find(|s| s.disposition.default) {
        return Some(pick(s, AudioReason::DefaultNotExtra));
    }
    if let Some(s) = clean.first() {
        return Some(pick(s, AudioReason::FirstNotExtra));
    }
    Some(pick(audio[0], AudioReason::Fallback))
}

fn select_subtitle(
    probe: &Probe,
    sidecars: &[Sidecar],
    opts: &SelectOptions,
    notes: &mut Vec<String>,
) -> Option<SubtitlePick> {
    match &opts.subtitle {
        SubtitlePreference::None => return None,
        SubtitlePreference::Auto => {}
        SubtitlePreference::Index(i) => {
            match probe.stream(*i).filter(|s| s.kind == StreamKind::Subtitle) {
                Some(s) => return Some(embedded_pick(s, SubtitleReason::Override)),
                None => notes.push(format!("requested subtitle stream #{i} not found")),
            }
        }
        SubtitlePreference::External(name) => {
            match sidecars.iter().find(|c| c.file_name == *name) {
                Some(c) => return Some(external_pick(c, SubtitleReason::Override)),
                None => notes.push(format!("requested subtitle file {name:?} not found")),
            }
        }
    }

    for (rank, wanted) in opts.subtitle_languages.iter().enumerate() {
        let reason = SubtitleReason::PreferredLanguage { rank };

        let embedded = probe
            .streams_of(StreamKind::Subtitle)
            .filter(|s| s.language().is_some_and(|l| lang::same(l, wanted)))
            .filter(|s| {
                let renderable =
                    SubtitleKind::from_codec(s.codec_name.as_deref()) != SubtitleKind::Unknown;
                if !renderable {
                    notes.push(format!(
                        "skipped subtitle stream #{} ({}): codec can't be rendered",
                        s.index,
                        s.codec_name.as_deref().unwrap_or("unknown codec")
                    ));
                }
                renderable
            })
            .map(|s| (subtitle_variant(s), false, embedded_pick(s, reason)));
        let external = sidecars
            .iter()
            .filter(|c| lang::same(&c.language, wanted))
            .map(|c| (c.variant, true, external_pick(c, reason)));

        // Sort key: position in the variant order (unlisted variants are dropped), then
        // external-vs-embedded preference. `min_by_key` keeps the first of equal
        // candidates, so file order breaks the remaining ties.
        let rank = |v: &SubtitleVariant| opts.subtitle_variants.iter().position(|o| o == v);
        let best = embedded
            .chain(external)
            .filter_map(|(v, ext, p)| Some((rank(&v)?, ext, p)))
            .min_by_key(|(r, ext, _)| (*r, *ext != opts.prefer_external_subtitles))
            .map(|(_, _, p)| p);

        if best.is_some() {
            return best;
        }
    }
    None
}

fn embedded_pick(s: &Stream, reason: SubtitleReason) -> SubtitlePick {
    SubtitlePick {
        source: SubtitleSource::Embedded {
            index: s.index,
            codec: s.codec_name.clone(),
            kind: SubtitleKind::from_codec(s.codec_name.as_deref()),
        },
        language: s.language().map(lang::normalize),
        variant: subtitle_variant(s),
        reason,
    }
}

fn external_pick(c: &Sidecar, reason: SubtitleReason) -> SubtitlePick {
    SubtitlePick {
        source: SubtitleSource::External {
            file_name: c.file_name.clone(),
            format: c.format.clone(),
        },
        language: Some(c.language.clone()),
        variant: c.variant,
        reason,
    }
}

/// Dub, commentary or audio description, judged by flags and title words.
fn is_audio_extra(s: &Stream) -> bool {
    let d = s.disposition;
    d.dub
        || d.comment
        || d.visual_impaired
        || d.descriptions
        || title_matches(s, &["dub", "comment", "descri"], &["ad"])
}

fn subtitle_variant(s: &Stream) -> SubtitleVariant {
    let d = s.disposition;
    if d.forced || title_matches(s, &["forced"], &[]) {
        SubtitleVariant::Forced
    } else if d.hearing_impaired
        || d.captions
        || title_matches(s, &["sdh", "hearing"], &["cc", "hi"])
    {
        SubtitleVariant::Sdh
    } else {
        SubtitleVariant::Full
    }
}

/// True if a word of the track title starts with one of `prefixes` or equals one of `exact`.
/// Word-based, so "Dubbed" matches the prefix "dub" (and so would the rare "Dubai").
fn title_matches(s: &Stream, prefixes: &[&str], exact: &[&str]) -> bool {
    let Some(title) = s.title() else { return false };
    title
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .any(|w| prefixes.iter().any(|p| w.starts_with(p)) || exact.contains(&w.as_str()))
}

impl fmt::Display for VideoReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Only => "only video stream",
            Self::Default => "flagged default",
            Self::First => "first video stream",
        })
    }
}

impl fmt::Display for AudioReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Override => "manual override",
            Self::RequestedLanguage => "requested language",
            Self::Only => "only audio track",
            Self::FlaggedOriginal => "flagged original",
            Self::DefaultNotExtra => "default track, not a dub or extra",
            Self::FirstNotExtra => "first track that isn't a dub or extra",
            Self::Fallback => "all tracks look like dubs or extras, using the first",
        })
    }
}

impl fmt::Display for SubtitleReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Override => f.write_str("manual override"),
            Self::PreferredLanguage { rank } => write!(f, "preferred language #{}", rank + 1),
        }
    }
}

impl fmt::Display for SubtitleVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Full => "full",
            Self::Sdh => "SDH",
            Self::Forced => "forced",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sidecar::find_sidecars;

    /// Builds a probe from compact stream descriptions.
    fn probe(streams: &str) -> Probe {
        Probe::from_json(&format!(r#"{{"streams":[{streams}]}}"#)).unwrap()
    }

    fn eng() -> SelectOptions {
        SelectOptions {
            subtitle_languages: vec!["en".into()],
            ..Default::default()
        }
    }

    #[test]
    fn skips_cover_art() {
        let p = probe(
            r#"{"index":0,"codec_type":"video","disposition":{"attached_pic":1}},
               {"index":1,"codec_type":"video"}"#,
        );
        assert_eq!(
            select(&p, &[], &eng()).video,
            Some(VideoPick {
                index: 1,
                reason: VideoReason::Only
            })
        );
    }

    #[test]
    fn default_dub_is_skipped() {
        let p = probe(
            r#"{"index":0,"codec_type":"video"},
               {"index":1,"codec_type":"audio","tags":{"language":"fin","title":"Suomi (dubattu) / Dub"},
                "disposition":{"default":1}},
               {"index":2,"codec_type":"audio","tags":{"language":"jpn"}}"#,
        );
        let a = select(&p, &[], &eng()).audio.unwrap();
        assert_eq!((a.index, a.reason), (2, AudioReason::FirstNotExtra));
    }

    #[test]
    fn dub_and_extra_titles() {
        let audio = |title: &str| Stream {
            kind: StreamKind::Audio,
            tags: crate::Tags([("title".to_owned(), title.to_owned())].into()),
            ..Default::default()
        };
        for t in [
            "Finnish Dub",
            "Dubbed",
            "Suomi (dubattu)",
            "dubbaus",
            "Director's Commentary",
            "Audio Description",
            "English AD",
        ] {
            assert!(is_audio_extra(&audio(t)), "{t:?} should count as an extra");
        }
        for t in [
            "Finnish",
            "English 5.1",
            "Japanese (original)",
            "Adventure Mix",
        ] {
            assert!(
                !is_audio_extra(&audio(t)),
                "{t:?} should not count as an extra"
            );
        }
    }

    #[test]
    fn original_flag_wins() {
        let p = probe(
            r#"{"index":0,"codec_type":"audio","disposition":{"default":1}},
               {"index":1,"codec_type":"audio","disposition":{"original":1}}"#,
        );
        assert_eq!(
            select(&p, &[], &eng()).audio.unwrap().reason,
            AudioReason::FlaggedOriginal
        );
    }

    #[test]
    fn audio_overrides_and_fallbacks() {
        let p = probe(
            r#"{"index":0,"codec_type":"audio","tags":{"language":"eng","title":"Commentary"}},
               {"index":1,"codec_type":"audio","tags":{"language":"eng"}},
               {"index":2,"codec_type":"audio","tags":{"language":"deu"}}"#,
        );
        let lang = SelectOptions {
            audio: AudioPreference::Language("ger".into()),
            ..eng()
        };
        assert_eq!(select(&p, &[], &lang).audio.unwrap().index, 2);

        let idx = SelectOptions {
            audio: AudioPreference::Index(0),
            ..eng()
        };
        assert_eq!(
            select(&p, &[], &idx).audio.unwrap().reason,
            AudioReason::Override
        );

        let missing = SelectOptions {
            audio: AudioPreference::Language("jpn".into()),
            ..eng()
        };
        let s = select(&p, &[], &missing);
        assert_eq!(s.audio.unwrap().index, 1); // commentary skipped
        assert_eq!(s.notes.len(), 1);
    }

    #[test]
    fn all_extras_falls_back_to_first() {
        let p = probe(
            r#"{"index":0,"codec_type":"audio","disposition":{"dub":1}},
               {"index":1,"codec_type":"audio","disposition":{"comment":1}}"#,
        );
        assert_eq!(
            select(&p, &[], &eng()).audio.unwrap().reason,
            AudioReason::Fallback
        );
    }

    #[test]
    fn subtitle_variant_ranking() {
        let p = probe(
            r#"{"index":0,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"eng","title":"Forced"}},
               {"index":1,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"eng"},
                "disposition":{"hearing_impaired":1}},
               {"index":2,"codec_type":"subtitle","codec_name":"hdmv_pgs_subtitle","tags":{"language":"eng"}},
               {"index":3,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"fin"}}"#,
        );
        let s = select(&p, &[], &eng()).subtitle.unwrap();
        assert_eq!(s.variant, SubtitleVariant::Full);
        assert!(matches!(
            s.source,
            SubtitleSource::Embedded {
                index: 2,
                kind: SubtitleKind::Image,
                ..
            }
        ));
    }

    #[test]
    fn forced_only_and_language_order() {
        let p = probe(
            r#"{"index":0,"codec_type":"subtitle","codec_name":"ass","tags":{"language":"eng"},
                "disposition":{"forced":1}},
               {"index":1,"codec_type":"subtitle","codec_name":"ass","tags":{"language":"fin"}}"#,
        );
        // forced-only English beats nothing
        assert_eq!(
            select(&p, &[], &eng()).subtitle.unwrap().variant,
            SubtitleVariant::Forced
        );

        // ...unless forced is left out; then the next language is tried
        let opts = SelectOptions {
            subtitle_languages: vec!["en".into(), "fi".into()],
            subtitle_variants: vec![SubtitleVariant::Full, SubtitleVariant::Sdh],
            ..Default::default()
        };
        let s = select(&p, &[], &opts).subtitle.unwrap();
        assert_eq!(s.language.as_deref(), Some("fin"));
        assert_eq!(s.reason, SubtitleReason::PreferredLanguage { rank: 1 });
    }

    #[test]
    fn sdh_preferred_when_asked() {
        let p = probe(
            r#"{"index":0,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"eng"}},
               {"index":1,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"eng","title":"SDH"}}"#,
        );
        assert_eq!(
            select(&p, &[], &eng()).subtitle.unwrap().variant,
            SubtitleVariant::Full
        );

        let sdh_first = SelectOptions {
            subtitle_variants: vec![SubtitleVariant::Sdh, SubtitleVariant::Full],
            ..eng()
        };
        let s = select(&p, &[], &sdh_first).subtitle.unwrap();
        assert!(matches!(
            s.source,
            SubtitleSource::Embedded { index: 1, .. }
        ));
    }

    #[test]
    fn sidecar_vs_embedded() {
        let p = probe(
            r#"{"index":0,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"eng"}}"#,
        );
        let cars = find_sidecars("Movie.mkv", ["Movie.en.srt", "Movie.en.forced.srt"]);

        let s = select(&p, &cars, &eng()).subtitle.unwrap();
        assert!(
            matches!(s.source, SubtitleSource::External { ref file_name, .. } if file_name == "Movie.en.srt")
        );

        let embedded_first = SelectOptions {
            prefer_external_subtitles: false,
            ..eng()
        };
        let s = select(&p, &cars, &embedded_first).subtitle.unwrap();
        assert!(matches!(
            s.source,
            SubtitleSource::Embedded { index: 0, .. }
        ));

        // an embedded full track beats an external forced one
        let forced_only = find_sidecars("Movie.mkv", ["Movie.en.forced.srt"]);
        let s = select(&p, &forced_only, &eng()).subtitle.unwrap();
        assert!(matches!(s.source, SubtitleSource::Embedded { .. }));
    }

    #[test]
    fn unrenderable_and_untagged_subtitles() {
        let p = probe(
            r#"{"index":0,"codec_type":"subtitle","codec_name":"eia_608","tags":{"language":"eng"}},
               {"index":1,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"und"}}"#,
        );
        let s = select(&p, &[], &eng());
        assert_eq!(s.subtitle, None);
        assert_eq!(s.notes.len(), 1);
    }

    #[test]
    fn no_languages_means_no_subtitles() {
        let p = probe(
            r#"{"index":0,"codec_type":"subtitle","codec_name":"subrip","tags":{"language":"eng"}}"#,
        );
        assert_eq!(select(&p, &[], &SelectOptions::default()).subtitle, None);
    }
}

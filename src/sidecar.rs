//! External subtitle files next to a video ("sidecars").
//!
//! Recognised names: `<video stem>.<tokens>.<ext>` where the tokens contain a
//! language code and optionally `forced`, `sdh`, `cc` or `hi`, in any order:
//!
//! - `Movie.en.srt`, `Movie.eng.ass`
//! - `Movie.en.forced.srt`, `Movie.sdh.en.srt`
//!
//! A plain `Movie.srt` is ignored, because its language can't be known.

use crate::lang;
use crate::select::SubtitleVariant;

/// Text subtitle formats that can be rendered (frame-based MicroDVD `.sub` is excluded).
const EXTENSIONS: &[&str] = &["srt", "ass", "ssa", "vtt"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sidecar {
    /// File name only, as found in the video's folder.
    pub file_name: String,
    /// Normalised ISO 639-2/T code, e.g. `"eng"`.
    pub language: String,
    pub variant: SubtitleVariant,
    /// Lower-case extension, e.g. `"srt"`.
    pub format: String,
}

/// Parse one file name as a sidecar of the video named `video_file_name`.
pub fn parse_sidecar(video_file_name: &str, file_name: &str) -> Option<Sidecar> {
    let stem = video_file_name
        .rsplit_once('.')
        .map_or(video_file_name, |(s, _)| s);
    let rest = file_name.strip_prefix(stem)?.strip_prefix('.')?;
    let (tokens, ext) = rest.rsplit_once('.')?;
    let format = ext.to_ascii_lowercase();
    if !EXTENSIONS.contains(&format.as_str()) {
        return None;
    }

    let mut language = None;
    let mut variant = SubtitleVariant::Full;
    for token in tokens.split('.') {
        match token.to_ascii_lowercase().as_str() {
            "forced" => variant = SubtitleVariant::Forced,
            "sdh" | "cc" | "hi" if variant != SubtitleVariant::Forced => {
                variant = SubtitleVariant::Sdh
            }
            t if language.is_none() && lang::is_known(t) => language = Some(lang::normalize(t)),
            _ => {}
        }
    }

    Some(Sidecar {
        file_name: file_name.to_owned(),
        language: language?,
        variant,
        format,
    })
}

/// All sidecars of `video_file_name` among the names of the files in its folder.
pub fn find_sidecars<'a>(
    video_file_name: &str,
    siblings: impl IntoIterator<Item = &'a str>,
) -> Vec<Sidecar> {
    let mut found: Vec<_> = siblings
        .into_iter()
        .filter_map(|f| parse_sidecar(video_file_name, f))
        .collect();
    found.sort_by(|a, b| a.file_name.cmp(&b.file_name));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_names() {
        let s = parse_sidecar("Movie.mkv", "Movie.en.srt").unwrap();
        assert_eq!(
            (s.language.as_str(), s.variant),
            ("eng", SubtitleVariant::Full)
        );

        let s = parse_sidecar("Movie.mkv", "Movie.eng.forced.ass").unwrap();
        assert_eq!(s.variant, SubtitleVariant::Forced);

        let s = parse_sidecar("Movie.mkv", "Movie.sdh.EN.srt").unwrap();
        assert_eq!(
            (s.language.as_str(), s.variant),
            ("eng", SubtitleVariant::Sdh)
        );

        // dots in the title are fine
        assert!(parse_sidecar("The.Movie.2020.mkv", "The.Movie.2020.fi.srt").is_some());
    }

    #[test]
    fn rejects_others() {
        assert!(parse_sidecar("Movie.mkv", "Movie.srt").is_none()); // no language
        assert!(parse_sidecar("Movie.mkv", "Movie.en.sub").is_none()); // frame-based format
        assert!(parse_sidecar("Movie.mkv", "Movie 2.en.srt").is_none()); // other video
        assert!(parse_sidecar("Movie.mkv", "Movie.mkv").is_none());
    }

    #[test]
    fn finds_sorted() {
        let files = ["Movie.mkv", "Movie.fi.srt", "Movie.en.srt", "Other.en.srt"];
        let names: Vec<_> = find_sidecars("Movie.mkv", files)
            .into_iter()
            .map(|s| s.file_name)
            .collect();
        assert_eq!(names, ["Movie.en.srt", "Movie.fi.srt"]);
    }
}

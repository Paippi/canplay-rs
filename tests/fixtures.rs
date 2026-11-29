//! Selection against real ffprobe output.
//!
//! To add a case, save the probe of a tricky file:
//!   ffprobe -v error -show_format -show_streams -of json file.mkv > tests/fixtures/name.json

use canplay::*;

fn fixture(name: &str) -> Probe {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    Probe::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// HEVC 10-bit MKV: default Finnish dub + Japanese original, English forced/SDH/full subs,
/// and a Finnish subtitle track flagged default.
#[test]
fn dubbed_mkv_with_many_subtitles() {
    let p = fixture("anime_style_mkv");

    let v = p.stream(0).unwrap();
    assert_eq!(v.codec_name.as_deref(), Some("hevc"));
    assert_eq!(v.bit_depth(), Some(10));
    assert_eq!(v.frame_rate().map(Rational::as_f64), Some(24.0));
    assert_eq!(p.stream(1).unwrap().channels, Some(6));

    let opts = SelectOptions {
        subtitle_languages: vec!["en".into()],
        ..Default::default()
    };
    let s = select(&p, &[], &opts);

    assert_eq!(s.video.unwrap().index, 0);

    let a = s.audio.unwrap();
    assert_eq!(
        (a.index, a.language.as_deref()),
        (2, Some("jpn")),
        "{}",
        a.reason
    );

    let sub = s.subtitle.unwrap();
    assert_eq!(sub.variant, SubtitleVariant::Full);
    assert!(matches!(
        sub.source,
        SubtitleSource::Embedded {
            index: 5,
            kind: SubtitleKind::Text,
            ..
        }
    ));
    assert!(s.notes.is_empty());
}

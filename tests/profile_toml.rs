//! Device profiles written in TOML, the way a server config would hold them.

use canplay::profile::*;

const EXAMPLE: &str = r#"
name = "Example device"
containers = ["mp4", "mkv"]
max_bitrate = "40M"

[[video]]
codec = "h264"
profiles = ["Constrained Baseline", "Main", "High"]
max_level = "4.1"
max_bit_depth = 8
modes = [
  { max_width = 1920, max_height = 1080, max_fps = 30 },
  { max_width = 1280, max_height = 720, max_fps = 60 },
]

[[video]]
codec = "h265"
max_level = 5.1
max_bitrate = 25_000_000

[[audio]]
codec = "aac"
max_channels = 6

[[audio]]
codec = "mp3"

[subtitles]
soft = ["srt", "ass"]
"#;

#[test]
fn parses_example() {
    let p: DeviceProfile = toml::from_str(EXAMPLE).unwrap();

    assert_eq!(p.name.as_deref(), Some("Example device"));
    assert!(p.supports_container(Container::Matroska)); // via the "mkv" alias
    assert_eq!(p.max_bitrate, Some(Bitrate(40_000_000)));

    let h264 = p.video_support(VideoCodec::H264).unwrap();
    assert_eq!(h264.max_level, Some(Level { major: 4, minor: 1 }));
    assert!(h264.fits(1280, 720, Some(59.94)));
    assert!(!h264.fits(1920, 1080, Some(59.94)));

    let hevc = p.video_support(VideoCodec::Hevc).unwrap(); // via "h265"
    assert_eq!(hevc.max_level, Some(Level { major: 5, minor: 1 })); // from a number
    assert_eq!(hevc.max_bitrate, Some(Bitrate(25_000_000)));
    assert!(hevc.fits(3840, 2160, Some(60.0))); // no modes

    assert_eq!(
        p.audio_support(AudioCodec::Aac).unwrap().max_channels,
        Some(6)
    );
    assert!(p.supports_soft_subtitle(SubtitleCodec::Subrip));
    assert!(!p.supports_soft_subtitle(SubtitleCodec::Pgs));
}

#[test]
fn round_trips() {
    let p: DeviceProfile = toml::from_str(EXAMPLE).unwrap();
    let again: DeviceProfile = toml::from_str(&toml::to_string(&p).unwrap()).unwrap();
    assert_eq!(p, again);

    // and through JSON, the way a server would send it to a worker
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(p, serde_json::from_str::<DeviceProfile>(&json).unwrap());
}

#[test]
fn catches_mistakes() {
    let err = |toml: &str| {
        toml::from_str::<DeviceProfile>(toml)
            .unwrap_err()
            .to_string()
    };

    // typo in a key
    let e = err("containers=[\"mp4\"]\nvideo=[{codec=\"h264\", max_levle=\"4.1\"}]\naudio=[]");
    assert!(e.contains("max_levle"), "{e}");

    // unknown codec
    let e = err("containers=[\"mp4\"]\nvideo=[{codec=\"h266\"}]\naudio=[]");
    assert!(e.contains("h266"), "{e}");

    // bad values
    assert!(
        err("containers=[\"mp4\"]\nvideo=[{codec=\"h264\", max_level=\"four\"}]\naudio=[]")
            .contains("level")
    );
    assert!(
        err("containers=[\"mp4\"]\nvideo=[]\naudio=[]\nmax_bitrate=\"fast\"").contains("bitrate")
    );
}

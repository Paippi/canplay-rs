//! Generate test clips at the edges of a device profile, for checking it on the real device.
//!
//!   cargo run --example make-clips -- --device raspberry-pi-3+kodi [--out clips] [--duration 20]
//!
//! `--device` takes a catalog id or a profile file. For every limit in the profile the tool
//! makes clips at the limit and just beyond it (resolution and frame-rate modes, H.264
//! level, profiles, bit depth), one clip per audio codec, subtitle format and container,
//! and a clip in a video codec the profile leaves out.
//!
//! Each clip is then probed and checked against the profile, and `CHECKLIST.md` lists what
//! canplay expects for each one. Play the clips on the device, fill in what actually
//! happens, and fix the profile where the two disagree.
//!
//! Needs ffmpeg with libx264 (and libx265, libmp3lame, libopus, libvorbis, libvpx for the
//! clips that use them; clips whose encoder is missing are skipped and listed).

use canplay::profile::{AudioCodec, DeviceProfile, Level, SubtitleCodec, VideoCodec, VideoMode};
use canplay::*;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &str =
    "usage: make-clips --device <id or file.toml> [--out <dir>] [--duration <seconds>]";

/// One clip to generate.
struct Clip {
    /// File name, which also describes the clip.
    file: String,
    /// What the clip tests, for the checklist.
    tests: String,
    video: VideoSpec,
    audio: AudioSpec,
    subtitle: Option<SubtitleCodec>,
    /// A subtitle file to write next to the clip (`<name>.en.<ext>`), for players that load
    /// subtitle files by themselves.
    sidecar: Option<SubtitleCodec>,
}

#[derive(Clone)]
struct VideoSpec {
    codec: VideoCodec,
    width: u32,
    height: u32,
    fps: u32,
    /// x264 profile name (`baseline`, `main`, `high`, `high10`).
    h264_profile: Option<&'static str>,
    level: Option<Level>,
    ten_bit: bool,
}

#[derive(Clone, Copy)]
struct AudioSpec {
    codec: AudioCodec,
    channels: u32,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (mut device, mut out, mut duration) = (None, PathBuf::from("clips"), 20u32);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--device" => device = Some(args.next().ok_or(USAGE)?),
            "--out" => out = args.next().ok_or(USAGE)?.into(),
            "--duration" => duration = args.next().ok_or(USAGE)?.parse()?,
            _ => return Err(USAGE.into()),
        }
    }
    let device_arg = device.ok_or(USAGE)?;
    let profile = load_device(&device_arg)?;
    std::fs::create_dir_all(&out)?;

    let encoders = available_encoders()?;
    let (clips, mut skipped) = plan(&profile, &encoders);
    let srt = out.join(".subtitles.srt");
    std::fs::write(&srt, subtitle_text(duration))?;

    let opts = SelectOptions {
        subtitle_languages: vec!["en".into()],
        ..Default::default()
    };
    let mut rows = Vec::new();
    for (i, clip) in clips.iter().enumerate() {
        let path = out.join(&clip.file);
        eprintln!("[{}/{}] {}", i + 1, clips.len(), clip.file);
        if let Err(e) = encode(clip, &path, &srt, duration) {
            skipped.push(format!("{}: ffmpeg failed: {e}", clip.file));
            continue;
        }
        let mut sidecars = Vec::new();
        if let Some(s) = clip.sidecar {
            if let Err(e) = write_sidecar(s, &path, &srt) {
                skipped.push(format!("{}: can't write its subtitle file: {e}", clip.file));
                continue;
            }
            let siblings: Vec<String> = std::fs::read_dir(&out)?
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .collect();
            sidecars = find_sidecars(&clip.file, siblings.iter().map(String::as_str));
        }
        let probe = Probe::run(&path)?;
        let report = check(
            &probe,
            &select(&probe, &sidecars, &opts),
            &profile,
            &CheckOptions::default(),
        );
        let problems: Vec<String> = report
            .issues
            .iter()
            .map(|i| i.problem.to_string())
            .collect();
        let expect = match problems.as_slice() {
            [] => report.verdict.to_string(),
            all => format!("{}: {}", report.verdict, all.join("; ")),
        };
        rows.push((clip, expect));
    }
    let _ = std::fs::remove_file(&srt);

    let checklist = out.join("CHECKLIST.md");
    std::fs::write(
        &checklist,
        render_checklist(&device_arg, &profile, &rows, &skipped),
    )?;
    eprintln!(
        "\n{} clips in {}, see {}",
        rows.len(),
        out.display(),
        checklist.display()
    );
    for s in &skipped {
        eprintln!("skipped: {s}");
    }
    Ok(())
}

// --- Planning -----------------------------------------------------------------------

/// Decide which clips to make. Returns the clips and the ones that can't be made.
fn plan(p: &DeviceProfile, enc: &[String]) -> (Vec<Clip>, Vec<String>) {
    let has = |e: &str| enc.iter().any(|x| x == e);
    let mut clips = Vec::new();
    let mut skipped = Vec::new();

    // A safe base for clips that test something other than video: the first encodable
    // video codec, at no more than 720p30.
    let base = p
        .video
        .iter()
        .find(|v| video_encoder(v.codec).is_some_and(has))
        .map(|v| {
            let m = v.modes.first().copied().unwrap_or(VideoMode {
                max_width: 1280,
                max_height: 720,
                max_fps: 30.0,
            });
            VideoSpec {
                codec: v.codec,
                width: m.max_width.min(1280),
                height: m.max_height.min(720),
                fps: (m.max_fps as u32).min(30),
                h264_profile: (v.codec == VideoCodec::H264).then_some("high"),
                level: None,
                ten_bit: false,
            }
        });
    let Some(base) = base else {
        skipped.push("no video codec in the profile can be encoded here".into());
        return (clips, skipped);
    };
    let base_audio = p
        .audio
        .iter()
        .map(|a| a.codec)
        .find(|c| audio_encoder(*c).is_some_and(|(e, _)| has(e)))
        .map(|codec| AudioSpec { codec, channels: 2 })
        .unwrap_or(AudioSpec {
            codec: AudioCodec::Aac,
            channels: 2,
        });

    // --- Video limits
    for v in &p.video {
        if !video_encoder(v.codec).is_some_and(has) {
            skipped.push(format!("video {}: no encoder in this ffmpeg", v.codec));
            continue;
        }
        let at = |w: u32, h: u32, fps: u32| VideoSpec {
            codec: v.codec,
            width: w,
            height: h,
            fps,
            h264_profile: (v.codec == VideoCodec::H264).then_some("high"),
            level: None,
            ten_bit: false,
        };
        // Clips with identical settings share one file; their descriptions are merged.
        let mut video = |spec: VideoSpec, tests: String| {
            let file = video_name(&spec);
            match clips.iter_mut().find(|c| c.file == file) {
                Some(existing) => write!(existing.tests, "; {tests}").unwrap(),
                None => clips.push(Clip {
                    file,
                    tests,
                    video: spec,
                    audio: base_audio,
                    subtitle: None,
                    sidecar: None,
                }),
            }
        };

        for m in &v.modes {
            let fps = m.max_fps.round() as u32;
            video(
                at(m.max_width, m.max_height, fps),
                format!("{} mode limit", v.codec),
            );
            if fps < 60 {
                video(
                    at(m.max_width, m.max_height, fps * 2),
                    format!("{} frame rate above the mode", v.codec),
                );
            }
        }
        if let Some(largest) = v.modes.iter().max_by_key(|m| m.max_width * m.max_height)
            && largest.max_width < 3840
        {
            video(
                at(3840, 2160, 30),
                format!("{} resolution above every mode", v.codec),
            );
        }

        let first = v
            .modes
            .first()
            .map(|m| (m.max_width, m.max_height, m.max_fps.round() as u32));
        let (w, h, fps) = first.unwrap_or((1920, 1080, 30));
        if v.codec == VideoCodec::H264 {
            if let Some(max) = v.max_level {
                video(
                    VideoSpec {
                        level: Some(max),
                        ..at(w, h, fps)
                    },
                    format!("H.264 level {max} (the maximum, with its most reference frames)"),
                );
                if let Some(next) = next_h264_level(max) {
                    video(
                        VideoSpec {
                            level: Some(next),
                            ..at(w, h, fps)
                        },
                        format!(
                            "H.264 level {next} (above the maximum, with its most reference frames)"
                        ),
                    );
                }
            }
            let mut seen = Vec::new();
            for name in &v.profiles {
                if let Some(x) = x264_profile(name)
                    && !seen.contains(&x)
                {
                    seen.push(x);
                    video(
                        VideoSpec {
                            h264_profile: Some(x),
                            ..at(w, h, fps)
                        },
                        format!("H.264 profile {name}"),
                    );
                }
            }
        }
        if v.max_bit_depth == Some(8) && matches!(v.codec, VideoCodec::H264 | VideoCodec::Hevc) {
            let spec = VideoSpec {
                ten_bit: true,
                h264_profile: (v.codec == VideoCodec::H264).then_some("high10"),
                ..at(w, h, fps)
            };
            video(spec, format!("{} 10-bit (above max_bit_depth 8)", v.codec));
        }
    }

    // A common codec the profile leaves out, to confirm it really doesn't play
    for codec in [VideoCodec::Hevc, VideoCodec::H264, VideoCodec::Vp9] {
        if p.video_support(codec).is_none() && video_encoder(codec).is_some_and(has) {
            let spec = VideoSpec {
                codec,
                width: 1920,
                height: 1080,
                fps: 30,
                h264_profile: (codec == VideoCodec::H264).then_some("high"),
                level: None,
                ten_bit: false,
            };
            clips.push(Clip {
                file: video_name(&spec),
                tests: format!("{codec}, not in the profile"),
                video: spec,
                audio: base_audio,
                subtitle: None,
                sidecar: None,
            });
            break;
        }
    }

    // --- Audio codecs
    for a in &p.audio {
        let Some((encoder, max_ch)) = audio_encoder(a.codec) else {
            skipped.push(format!("audio {}: no encoder mapping", a.codec));
            continue;
        };
        if !has(encoder) {
            skipped.push(format!("audio {}: encoder {encoder} missing", a.codec));
            continue;
        }
        let channels = a.max_channels.unwrap_or(6).min(max_ch);
        let mut add = |channels: u32, tests: String| {
            clips.push(Clip {
                file: format!("audio-{}-{channels}ch.mkv", a.codec),
                tests,
                video: base.clone(),
                audio: AudioSpec {
                    codec: a.codec,
                    channels,
                },
                subtitle: None,
                sidecar: None,
            });
        };
        add(channels, format!("audio {} {channels} channels", a.codec));
        if let Some(max) = a.max_channels
            && max < max_ch
        {
            add(
                (max + 2).min(max_ch),
                format!("audio {} above max_channels {max}", a.codec),
            );
        }
    }

    // --- Subtitles (only text formats can be generated)
    for s in &p.subtitles.soft {
        match subtitle_container(*s) {
            Some(ext) => clips.push(Clip {
                file: format!("subtitle-{s}.{ext}"),
                tests: format!("soft subtitles {s} (turn subtitles on if they don't show)"),
                video: base.clone(),
                audio: base_audio,
                subtitle: Some(*s),
                sidecar: None,
            }),
            None => skipped.push(format!(
                "subtitle {s}: bitmap format, test with a real file"
            )),
        }
    }

    // --- Subtitle files the player loads by itself
    for s in &p.subtitles.sidecars {
        match sidecar_extension(*s) {
            Some(_) => clips.push(Clip {
                file: format!("sidecar-{s}.mkv"),
                tests: format!(
                    "subtitle file {s} next to the video (shown without turning subtitles on? note it)"
                ),
                video: base.clone(),
                audio: base_audio,
                subtitle: None,
                sidecar: Some(*s),
            }),
            None => skipped.push(format!("sidecar {s}: can't be generated, test with a real file")),
        }
    }

    // --- Containers
    for c in &p.containers {
        let ext = match c.as_str() {
            "matroska" => "mkv",
            "mpegts" => "ts",
            other => other,
        };
        let audio = if ext == "avi" && p.audio_support(AudioCodec::Mp3).is_some() {
            AudioSpec {
                codec: AudioCodec::Mp3,
                channels: 2,
            }
        } else {
            base_audio
        };
        clips.push(Clip {
            file: format!("container-{ext}.{ext}"),
            tests: format!("container {c}"),
            video: base.clone(),
            audio,
            subtitle: None,
            sidecar: None,
        });
    }

    (clips, skipped)
}

fn video_name(v: &VideoSpec) -> String {
    let mut name = format!("video-{}", v.codec);
    if let Some(p) = v.h264_profile {
        write!(name, "-{p}").unwrap();
    }
    if let Some(l) = v.level {
        write!(name, "-L{l}").unwrap();
    }
    if let Some(r) = level_refs(v) {
        write!(name, "-ref{r}").unwrap();
    }
    if v.ten_bit {
        name.push_str("-10bit");
    }
    write!(name, "-{}x{}p{}.mkv", v.width, v.height, v.fps).unwrap();
    name
}

/// H.264 levels in order; the next one after `l`.
fn next_h264_level(l: Level) -> Option<Level> {
    const LEVELS: &[(u8, u8)] = &[
        (1, 0),
        (1, 1),
        (1, 2),
        (1, 3),
        (2, 0),
        (2, 1),
        (2, 2),
        (3, 0),
        (3, 1),
        (3, 2),
        (4, 0),
        (4, 1),
        (4, 2),
        (5, 0),
        (5, 1),
        (5, 2),
        (6, 0),
        (6, 1),
        (6, 2),
    ];
    LEVELS
        .iter()
        .map(|&(major, minor)| Level { major, minor })
        .find(|x| *x > l)
}

/// For clips that test an H.264 level: the most reference frames the level allows at the
/// clip's size, so the clip uses what the level permits and not only its label (x264's
/// fast presets use a single reference frame). From the level's MaxDpbMbs (H.264 Table A-1).
fn level_refs(v: &VideoSpec) -> Option<u32> {
    let l = v.level.filter(|_| v.codec == VideoCodec::H264)?;
    let max_dpb_mbs: u32 = match (l.major, l.minor) {
        (1, 0) => 396,
        (1, 1) => 900,
        (1, 2) | (1, 3) | (2, 0) => 2376,
        (2, 1) => 4752,
        (2, 2) | (3, 0) => 8100,
        (3, 1) => 18000,
        (3, 2) => 20480,
        (4, 0) | (4, 1) => 32768,
        (4, 2) => 34816,
        (5, 0) => 110400,
        (5, 1) | (5, 2) => 184320,
        _ => 696320,
    };
    let frame_mbs = v.width.div_ceil(16) * v.height.div_ceil(16);
    Some((max_dpb_mbs / frame_mbs).clamp(1, 16))
}

fn x264_profile(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "constrained baseline" | "baseline" => Some("baseline"),
        "main" => Some("main"),
        "high" => Some("high"),
        _ => None,
    }
}

fn video_encoder(c: VideoCodec) -> Option<&'static str> {
    Some(match c {
        VideoCodec::H264 => "libx264",
        VideoCodec::Hevc => "libx265",
        VideoCodec::Mpeg4 => "mpeg4",
        VideoCodec::Mpeg2 => "mpeg2video",
        VideoCodec::Vp9 => "libvpx-vp9",
        _ => return None,
    })
}

/// Encoder name and the most channels worth testing with it.
fn audio_encoder(c: AudioCodec) -> Option<(&'static str, u32)> {
    Some(match c {
        AudioCodec::Aac => ("aac", 8),
        AudioCodec::Mp3 => ("libmp3lame", 2),
        AudioCodec::Mp2 => ("mp2", 2),
        AudioCodec::Ac3 => ("ac3", 6),
        AudioCodec::Eac3 => ("eac3", 8),
        AudioCodec::Dts => ("dca", 6),
        AudioCodec::TrueHd => ("truehd", 8),
        AudioCodec::Flac => ("flac", 8),
        AudioCodec::Opus => ("libopus", 8),
        AudioCodec::Vorbis => ("libvorbis", 8),
        AudioCodec::Alac => ("alac", 8),
        AudioCodec::Pcm => ("pcm_s16le", 8),
    })
}

/// Container extension for a text subtitle format; `None` for bitmap formats.
fn subtitle_container(s: SubtitleCodec) -> Option<&'static str> {
    match s {
        SubtitleCodec::Subrip | SubtitleCodec::Ass | SubtitleCodec::WebVtt => Some("mkv"),
        SubtitleCodec::MovText => Some("mp4"),
        SubtitleCodec::Pgs | SubtitleCodec::DvdSub | SubtitleCodec::DvbSub => None,
    }
}

// --- Encoding -----------------------------------------------------------------------

fn encode(clip: &Clip, path: &Path, srt: &Path, duration: u32) -> Result<(), String> {
    let v = &clip.video;
    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg(format!(
            "testsrc2=s={}x{}:r={}:d={duration}",
            v.width, v.height, v.fps
        ))
        .args(["-f", "lavfi", "-i"])
        .arg(format!("sine=f=440:sample_rate=48000:d={duration}"));
    if clip.subtitle.is_some() {
        cmd.arg("-i").arg(srt);
    }
    cmd.args(["-map", "0:v", "-map", "1:a"]);

    // Noise makes the picture hard to compress, so the bitrate resembles real video.
    let pix = if v.ten_bit { "yuv420p10le" } else { "yuv420p" };
    cmd.arg("-vf")
        .arg(format!("noise=alls=12:allf=t+u,format={pix}"));
    let bitrate = (u64::from(v.width * v.height * v.fps) / 5).clamp(2_000_000, 40_000_000);
    let (b, maxrate, bufsize) = (bitrate, bitrate * 5 / 4, bitrate * 2);
    cmd.arg("-c:v")
        .arg(video_encoder(v.codec).ok_or("no encoder")?);
    cmd.args([
        "-b:v",
        &b.to_string(),
        "-maxrate",
        &maxrate.to_string(),
        "-bufsize",
        &bufsize.to_string(),
    ]);
    match v.codec {
        VideoCodec::H264 => {
            cmd.args(["-preset", "veryfast"]);
            if let Some(p) = v.h264_profile {
                cmd.args(["-profile:v", p]);
            }
            if let Some(l) = v.level {
                cmd.args(["-level:v", &l.to_string()]);
            }
            if let Some(r) = level_refs(v) {
                cmd.args(["-refs", &r.to_string()]);
            }
        }
        VideoCodec::Hevc => {
            cmd.args(["-preset", "veryfast", "-x265-params", "log-level=error"]);
        }
        VideoCodec::Vp9 => {
            cmd.args(["-deadline", "realtime", "-cpu-used", "8"]);
        }
        _ => {}
    }

    let a = clip.audio;
    let (encoder, _) = audio_encoder(a.codec).ok_or("no audio encoder")?;
    cmd.args(["-c:a", encoder, "-ac", &a.channels.to_string()]);
    if matches!(a.codec, AudioCodec::Dts | AudioCodec::TrueHd) {
        cmd.args(["-strict", "-2"]);
    }
    if a.codec == AudioCodec::Opus && a.channels > 2 {
        cmd.args(["-mapping_family", "1"]);
    }
    cmd.args(["-metadata:s:a:0", "language=eng"]);

    if let Some(s) = clip.subtitle {
        let encoder = match s {
            SubtitleCodec::Subrip => "srt",
            SubtitleCodec::Ass => "ass",
            SubtitleCodec::MovText => "mov_text",
            SubtitleCodec::WebVtt => "webvtt",
            _ => return Err("bitmap subtitles can't be generated".into()),
        };
        cmd.args([
            "-map",
            "2:s",
            "-c:s",
            encoder,
            "-metadata:s:s:0",
            "language=eng",
            "-disposition:s:0",
            "default",
        ]);
    }

    cmd.arg(path).stdin(Stdio::null());
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr)
            .lines()
            .last()
            .unwrap_or("")
            .to_owned())
    }
}

/// File extension for a subtitle format written as a sidecar; `None` for formats that
/// can't be generated from text.
fn sidecar_extension(s: SubtitleCodec) -> Option<&'static str> {
    match s {
        SubtitleCodec::Subrip => Some("srt"),
        SubtitleCodec::Ass => Some("ass"),
        SubtitleCodec::WebVtt => Some("vtt"),
        _ => None,
    }
}

/// Write `<clip>.en.<ext>` next to the clip, converted from the generated subtitles.
fn write_sidecar(s: SubtitleCodec, clip: &Path, srt: &Path) -> Result<(), String> {
    let ext = sidecar_extension(s).ok_or("format can't be generated")?;
    let target = clip.with_extension(format!("en.{ext}"));
    let out = Command::new("ffmpeg")
        .args(["-hide_banner", "-v", "error", "-y", "-i"])
        .arg(srt)
        .arg(&target)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

fn subtitle_text(duration: u32) -> String {
    let mut s = String::new();
    for (i, t) in (0..duration).step_by(2).enumerate() {
        let ts = |sec: u32| format!("00:{:02}:{:02},000", sec / 60, sec % 60);
        writeln!(
            s,
            "{}\n{} --> {}\nSubtitle line {} at {t} s\n",
            i + 1,
            ts(t),
            ts(t + 2),
            i + 1
        )
        .unwrap();
    }
    s
}

fn available_encoders() -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let out = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()?;
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1).map(str::to_owned))
        .collect())
}

// --- Output -------------------------------------------------------------------------

fn render_checklist(
    device: &str,
    p: &DeviceProfile,
    rows: &[(&Clip, String)],
    skipped: &[String],
) -> String {
    let mut s = String::new();
    let name = p.name.as_deref().unwrap_or(device);
    writeln!(s, "# Test clips for {name}\n").unwrap();
    writeln!(
        s,
        "Play each clip on the device for its full length and fill in the **Result** column:\n\
         `ok`, `stutters`, `no picture`, `no sound`, `no subtitles` or `fails to open`.\n\
         In Kodi, press `o` during playback to see the decoder (\"(HW)\" means hardware decoding),\n\
         and Ctrl+Shift+O for the debug overlay with the number of dropped frames.\n\n\
         With Kodi, `tools/kodi-play-clips.sh` can play the clips remotely one by one and write\n\
         your results into this file.\n\n\
         **canplay expects** is what the current profile predicts. Where your result disagrees,\n\
         the profile needs fixing: a `compatible` clip that stutters means a limit is too high,\n\
         a `transcode` clip that plays fine means a limit is too low.\n"
    )
    .unwrap();
    writeln!(
        s,
        "| Clip | Tests | canplay expects | Result | Notes |\n|---|---|---|---|---|"
    )
    .unwrap();
    for (clip, expect) in rows {
        writeln!(s, "| `{}` | {} | {} |  |  |", clip.file, clip.tests, expect).unwrap();
    }
    if !skipped.is_empty() {
        writeln!(s, "\n## Not generated\n").unwrap();
        for k in skipped {
            writeln!(s, "- {k}").unwrap();
        }
    }
    s
}

/// A catalog id, or a path to a profile file.
fn load_device(arg: &str) -> Result<DeviceProfile, Box<dyn std::error::Error>> {
    if arg.ends_with(".toml") {
        return Ok(toml::from_str(&std::fs::read_to_string(arg)?)?);
    }
    catalog::get(arg).map(|e| e.profile.clone()).ok_or_else(|| {
        format!(
            "unknown device {arg:?}; known: {}",
            catalog::ids().collect::<Vec<_>>().join(", ")
        )
        .into()
    })
}

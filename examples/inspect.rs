//! Probe a file, show which tracks canplay would use and, with a device profile,
//! whether the device can play it as it is.
//!
//!   cargo run --example inspect -- Movie.mkv [--device <id or file.toml>] [languages, default: en]
//!
//! `--device` takes a catalog id (`raspberry-pi-3+kodi`) or a profile file.

use canplay::profile::DeviceProfile;
use canplay::*;
use std::path::Path;

const USAGE: &str = "usage: inspect <video> [--device <id or file.toml>] [languages...]";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let path = args.next().ok_or(USAGE)?;
    let mut device: Option<DeviceProfile> = None;
    let mut languages: Vec<String> = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--device" {
            let arg = args.next().ok_or(USAGE)?;
            device = Some(load_device(&arg)?);
        } else {
            languages.push(arg);
        }
    }
    if languages.is_empty() {
        languages.push("en".into());
    }

    let probe = Probe::run(&path)?;

    // Sidecars live next to the video
    let path = Path::new(&path);
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("bad file name")?;
    let dir = path
        .parent()
        .filter(|d| !d.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let siblings: Vec<String> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .collect();
    let sidecars = find_sidecars(name, siblings.iter().map(String::as_str));

    for s in &probe.streams {
        println!(
            "#{:<2} {:<9} {:<18} {:<4} {}",
            s.index,
            format!("{:?}", s.kind).to_lowercase(),
            s.codec_name.as_deref().unwrap_or("-"),
            s.language().unwrap_or("-"),
            s.title().unwrap_or(""),
        );
    }
    for c in &sidecars {
        println!(
            "ext {:<9} {:<18} {:<4} {}",
            "subtitle", c.format, c.language, c.file_name
        );
    }

    let opts = SelectOptions {
        subtitle_languages: languages,
        ..Default::default()
    };
    let sel = select(&probe, &sidecars, &opts);
    println!();
    match &sel.video {
        Some(v) => println!("video:    #{} ({})", v.index, v.reason),
        None => println!("video:    none"),
    }
    match &sel.audio {
        Some(a) => println!(
            "audio:    #{} {} ({})",
            a.index,
            a.language.as_deref().unwrap_or("und"),
            a.reason
        ),
        None => println!("audio:    none"),
    }
    match &sel.subtitle {
        Some(s) => {
            let src = match &s.source {
                SubtitleSource::Embedded { index, .. } => format!("#{index}"),
                SubtitleSource::External { file_name, .. } => file_name.clone(),
            };
            println!(
                "subtitle: {src} {} {} ({})",
                s.language.as_deref().unwrap_or("und"),
                s.variant,
                s.reason
            );
        }
        None => println!("subtitle: none"),
    }
    for n in &sel.notes {
        println!("note:     {n}");
    }

    if let Some(device) = device {
        let r = check(&probe, &sel, &device, &CheckOptions::default());
        let name = device.name.as_deref().unwrap_or("device");
        println!("\n{name}: {}", r.verdict);
        println!(
            "  video {:?}, audio {:?}, subtitles {:?}",
            r.video, r.audio, r.subtitle
        );
        for i in &r.issues {
            println!("  - {i}");
        }
        for n in &r.notes {
            println!("  note: {n}");
        }
    }
    Ok(())
}

/// A catalog id, or a path to a profile file.
fn load_device(arg: &str) -> Result<DeviceProfile, Box<dyn std::error::Error>> {
    if arg.ends_with(".toml") {
        return Ok(toml::from_str(&std::fs::read_to_string(arg)?)?);
    }
    match catalog::get(arg) {
        Some(entry) => Ok(entry.profile.clone()),
        None => {
            let known: Vec<_> = catalog::ids().collect();
            Err(format!("unknown device {arg:?}; known: {}", known.join(", ")).into())
        }
    }
}

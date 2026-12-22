//! `listen.ps1` cuts up made-up speech. It plays at the speed of speech, so the cases run side by side.
#![cfg(windows)]

use std::{
    path::Path,
    process::{Command, Stdio},
};

const RATE: usize = 16_000;

/// A WAV file of speech, where each number is so many milliseconds of voice, or of silence if below zero.
fn wav(parts: &[i32]) -> Vec<u8> {
    let mut sound = vec![];
    for ms in parts {
        for i in 0..RATE * ms.unsigned_abs() as usize / 1_000 {
            // Speech always has gaps: 60 ms in each half second.
            let voiced = *ms > 0 && i % (RATE / 2) >= RATE * 60 / 1_000;
            let level = if voiced { (i as f64 * 0.2).sin() * 6_000.0 } else { 0.0 };
            sound.extend((level as i16).to_le_bytes());
        }
    }
    let mut file = b"RIFF".to_vec();
    file.extend((36 + sound.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1u16, 1].map(u16::to_le_bytes).concat());
    file.extend([RATE as u32, RATE as u32 * 2].map(u32::to_le_bytes).concat());
    file.extend([2u16, 16].map(u16::to_le_bytes).concat());
    file.extend(b"data");
    file.extend((sound.len() as u32).to_le_bytes());
    file.extend(sound);
    file
}

/// What the recorder prints about finished clips: `clip`, `more` for one that goes on, or `end`.
fn cut(name: &str, parts: &[i32]) -> Vec<String> {
    let file = std::env::temp_dir().join(format!("pulse-listen-{}-{name}.wav", std::process::id()));
    std::fs::write(&file, wav(parts)).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../listen.ps1");
    let out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .arg("-File")
        .arg(&file)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let mut said = vec![];
    for line in String::from_utf8(out.stdout).unwrap().lines() {
        let (mark, path) = ["part ", "more "]
            .iter()
            .find_map(|mark| Some((mark.trim(), line.strip_prefix(mark)?)))
            .unwrap_or(("clip", line));
        if line == "end" {
            said.push("end".into());
            continue;
        }
        std::fs::remove_file(path).unwrap();
        if mark != "part" {
            said.push(mark.to_string());
        }
    }
    said
}

#[test]
fn a_breath_cuts_a_long_sentence_and_only_a_real_pause_ends_it() {
    let cases: &[(&str, &[i32], &[&str])] = &[
        ("short", &[-500, 1_500, -1_000, 1_500, -1_000], &["clip", "clip"]),
        ("breath", &[-500, 4_500, -300, 1_500, -1_000], &["more", "clip"]),
        ("stops", &[-500, 4_500, -1_200, 1_500, -1_000], &["more", "end", "clip"]),
        ("endless", &[-500, 9_000, -1_000], &["more", "clip"]),
        ("click", &[-500, 4_500, -300, 120, -1_000], &["more", "end"]),
    ];
    std::thread::scope(|all| {
        let runs: Vec<_> = cases.iter().map(|(name, parts, _)| all.spawn(|| cut(name, parts))).collect();
        for (run, (name, _, want)) in runs.into_iter().zip(cases) {
            assert_eq!(run.join().unwrap(), *want, "{name}");
        }
    });
}

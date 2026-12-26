//! `listen.ps1` cuts up made-up speech. It plays at the speed of speech, so the cases run side by side.
#![cfg(windows)]

use std::{
    io::{Read, Write},
    net::TcpListener,
    path::Path,
    process::{Command, Stdio},
    sync::mpsc::{Receiver, channel},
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

/// What `listen.ps1` prints about this speech.
fn listen(name: &str, parts: &[i32], more: &[&str]) -> String {
    let file = std::env::temp_dir().join(format!("pulse-listen-{}-{name}.wav", std::process::id()));
    std::fs::write(&file, wav(parts)).unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../listen.ps1");
    let out = Command::new("powershell")
        .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .arg("-File")
        .arg(&file)
        .args(more)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8(out.stdout).unwrap()
}

/// A recognizer at this address, which answers with the number of the question, on as many lines as whisper would.
/// It tells of each question how much there was in it, in bytes, or 0 if that was no sound.
fn recognizer() -> (String, Receiver<usize>) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/inference", server.local_addr().unwrap());
    let (asked, asks) = channel();
    std::thread::spawn(move || {
        for (n, stream) in (1..).zip(server.incoming()) {
            let mut stream = stream.unwrap();
            let (mut got, mut some) = (vec![], [0; 65_536]);
            while !got.ends_with(b"--\r\n") {
                match stream.read(&mut some).unwrap() {
                    0 => break,
                    read => got.extend(&some[..read]),
                }
            }
            let _ = asked.send(if got.windows(4).any(|four| four == b"RIFF") { got.len() } else { 0 });
            let words = format!(" \u{e1}{n}\n sí\n");
            let head = format!("HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", words.len());
            stream.write_all((head + &words).as_bytes()).unwrap();
        }
    });
    (address, asks)
}

/// What the lines about finished speech start with: `said`, `held`, `more` for one that goes on, or `end`.
fn cut(name: &str, parts: &[i32], more: &[&str]) -> Vec<String> {
    let (address, _asks) = recognizer();
    let out = listen(name, parts, &[&["-Server", &address], more].concat());
    let marks = out.lines().map(|line| line.split(' ').next().unwrap().to_string());
    marks.filter(|mark| mark != "part").collect()
}

#[test]
fn a_breath_cuts_a_long_sentence_and_only_a_real_pause_ends_it() {
    let held: &[&str] = &["-Held"];
    // Its name, the speech, more arguments and what is printed.
    type Case<'a> = (&'a str, &'a [i32], &'a [&'a str], &'a [&'a str]);
    let cases: &[Case] = &[
        ("short", &[-500, 1_500, -1_000, 1_500, -1_000], &[], &["said", "said"]),
        ("breath", &[-500, 4_500, -300, 1_500, -1_000], &[], &["more", "said"]),
        ("stops", &[-500, 4_500, -1_200, 1_500, -1_000], &[], &["more", "end", "said"]),
        ("endless", &[-500, 9_000, -1_000], &[], &["more", "said"]),
        ("click", &[-500, 4_500, -300, 120, -1_000], &[], &["more", "end"]),
        ("tap", &[200], held, &[]),
        ("late-tap", &[-400, 200], &["-Held", "-HeldAfter", "400"], &[]),
        ("held", &[1_500, -1_000, 1_500], held, &["held"]),
        ("long", &[4_500, -300, 1_500], held, &["more", "held"]),
        // Only the last clip says that the key was held, so there is one even with nothing in it.
        ("cut", &[4_500, -210], held, &["more", "held"]),
    ];
    std::thread::scope(|all| {
        let runs: Vec<_> = cases.iter().map(|(name, parts, more, _)| all.spawn(|| cut(name, parts, more))).collect();
        for (run, (name, _, _, want)) in runs.into_iter().zip(cases) {
            assert_eq!(run.join().unwrap(), *want, "{name}");
        }
    });
}

#[test]
fn a_recognizer_gets_the_sound_and_is_not_asked_again_after_the_pause() {
    let (address, asks) = recognizer();
    let out = listen("asked", &[-500, 1_500, -1_000], &["-Server", &address]);
    let lines: Vec<&str> = out.lines().collect();
    let (last, looks) = lines.split_last().unwrap();
    assert!(!looks.is_empty() && looks.iter().all(|line| line.starts_with("part \u{e1}")), "{out}");
    assert_eq!(last.strip_prefix("said "), looks[looks.len() - 1].strip_prefix("part "), "the last look had it all");
    let asks: Vec<usize> = asks.try_iter().collect();
    assert_eq!(asks.len(), looks.len(), "{out}");
    assert!(asks.iter().all(|sound| *sound > 0));
}

#[test]
fn what_was_begun_while_the_key_went_down_is_in_the_held_clip() {
    let (address, asks) = recognizer();
    // The voice begins 60 ms after the silence, so there are 60 ms of it before the key.
    let held = ["-Server", &address, "-Held", "-HeldAfter", "620"];
    let out = listen("begun", &[-500, 1_500], &held);
    let last = out.lines().last().unwrap();
    assert!(last.starts_with("held "), "{out}");
    // The key was down for 1380 ms, and 120 ms before that was the end of the silence.
    let sound = asks.try_iter().last().unwrap() / (RATE * 2 / 1_000);
    assert!((1_500..1_900).contains(&sound), "{sound} ms");
}

#[test]
fn a_recognizer_that_is_gone_is_told_from_silence() {
    let out = listen("gone", &[-500, 1_500, -1_000], &["-Server", "http://127.0.0.1:9/inference"]);
    let lines: Vec<&str> = out.lines().map(str::trim).collect();
    assert!(lines.starts_with(&["missed part"]) && lines.ends_with(&["missed said"]), "{out}");
}

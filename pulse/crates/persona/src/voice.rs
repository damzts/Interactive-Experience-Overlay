//! Turns a line into a sound file with a program the host chooses. The line goes in on
//! stdin, never on the command line, and clips are cached by program and text.

use pulse_link::{
    Grant, Node, Out,
    program::{self, Answers, finish},
    steady_ms,
};
use pulse_wire::{
    Signal, cue, part,
    persona::{self, Done, Outcome, Speak},
};
use serde_json::json;
use std::{
    collections::HashMap,
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::Duration,
};

const TIMEOUT: Duration = Duration::from_secs(15);

/// How long a WAV file plays, from its `fmt ` and `data` chunks.
pub fn wav_ms(wav: &[u8]) -> Option<u64> {
    let mut rest = wav.strip_prefix(b"RIFF")?.get(4..)?.strip_prefix(b"WAVE")?;
    let le = |b: &[u8]| u64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut bytes_per_second = None;
    while rest.len() >= 8 {
        let (id, size, body) = (&rest[..4], le(&rest[4..8]) as usize, &rest[8..]);
        if id == b"fmt " {
            bytes_per_second = body.get(8..12).map(le).filter(|&rate| rate > 0);
        } else if id == b"data" {
            return Some(size.min(body.len()) as u64 * 1_000 / bytes_per_second?);
        }
        // Chunks are padded to an even length.
        rest = body.get(size + size % 2..)?;
    }
    None
}

/// FNV-1a over the programs and the text: a new voice never serves the old one's clips.
/// `server` counts, because that is where a voice that stays loaded is chosen.
pub fn clip_name(command: &[String], server: &[String], text: &str) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in command.iter().chain(server).flat_map(|part| part.bytes().chain([0])).chain(text.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
    }
    format!("{hash:016x}.wav")
}

/// What the clips may take on disk, some hundreds of lines.
pub const CACHE_BYTES: u64 = 200_000_000;

/// Whether `clip` gave a file this name, finished or not.
fn is_clip(name: &str) -> bool {
    let hash = name.strip_prefix("part-").unwrap_or(name).strip_suffix(".wav");
    hash.is_some_and(|h| h.len() == 16 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
}

/// Deletes the oldest clips until the rest fit in `limit` bytes, and says how many. Links are
/// left alone, and so is a cache that is itself a link.
pub fn prune(cache: &Path, limit: u64) -> usize {
    if !cache.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return 0;
    }
    let mut clips: Vec<_> = std::fs::read_dir(cache)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_str().is_some_and(is_clip))
        // Of the entry itself, so a link is not a file here.
        .filter_map(|entry| entry.metadata().ok().filter(|m| m.is_file()).map(|m| (m, entry.path())))
        .filter_map(|(m, path)| Some((m.modified().ok()?, m.len(), path)))
        .collect();
    clips.sort();
    let mut total: u64 = clips.iter().map(|(_, bytes, _)| bytes).sum();
    let mut deleted = 0;
    for (_, bytes, path) in clips {
        if total <= limit {
            break;
        }
        match std::fs::remove_file(&path) {
            Ok(()) => (total, deleted) = (total - bytes, deleted + 1),
            Err(why) => tracing::warn!(%why, "cannot delete {}", path.display()),
        }
    }
    deleted
}

pub struct Clip {
    /// Its name in the cache.
    pub file: String,
    pub ms: u64,
    /// Whether the program made it now, and it is not from the cache.
    pub made: bool,
    pub volume: f64,
}

#[derive(Debug, Clone)]
pub struct Synth {
    /// Program and arguments. `{out}` is replaced by the file to write.
    pub command: Vec<String>,
    /// The program that stays up for `command` to ask, with its arguments, or empty.
    pub server: Vec<String>,
    /// How loud the page plays the clips. It is not in the files, so one from the cache is right after a change.
    pub volume: f64,
    pub answers: Arc<Answers>,
    /// Where the program runs, so the config can name files beside itself.
    pub home: PathBuf,
    pub cache: PathBuf,
}

impl Synth {
    fn run(&self, text: &str, out: &Path) -> Result<(), String> {
        let out = out.to_string_lossy();
        let command: Vec<String> = self.command.iter().map(|p| p.replace("{out}", &out)).collect();
        let name = command.first().ok_or("the voice command is empty")?;
        let mut child = program::program(&command, &self.home)
            .map_err(|e| e.to_string())?
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run {name}: {e}"))?;
        // Dropping stdin after the write ends the input.
        child.stdin.take().ok_or("no stdin")?.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        match finish(&mut child, TIMEOUT).map_err(|e| e.to_string())? {
            Some(status) if status.success() => Ok(()),
            Some(status) => Err(format!("{name} failed: {status}")),
            None => Err(format!("{name} took too long")),
        }
    }

    /// The clip, made if the cache does not have it.
    /// Blocks, so call it off the async runtime.
    pub fn clip(&self, text: &str) -> Result<Clip, String> {
        let name = clip_name(&self.command, &self.server, text);
        let file = self.cache.join(&name);
        let made = !file.exists();
        if made {
            std::fs::create_dir_all(&self.cache).map_err(|e| e.to_string())?;
            // Written aside and renamed, so a killed program leaves no half clip.
            let part = self.cache.join(format!("part-{name}"));
            self.run(text, &part)?;
            std::fs::rename(&part, &file).map_err(|e| format!("the voice wrote no file: {e}"))?;
        }
        let ms = wav_ms(&std::fs::read(&file).map_err(|e| e.to_string())?).ok_or("the voice wrote no WAV")?;
        Ok(Clip { file: name, ms, made, volume: self.volume })
    }
}

/// Speaks each line aloud. The program runs on its own thread, so a slow voice never
/// holds up the bus, and the caption is already on screen while it works.
pub struct VoiceNode {
    /// The id of the main persona, whose voice the ones without their own have.
    main: String,
    /// By the id of each persona that has its own.
    voices: HashMap<String, Synth>,
    making: Vec<Making>,
    /// Why the last line had no sound.
    down: Option<String>,
}

/// A line whose clip is being made.
struct Making {
    line_id: String,
    /// The `n` of its `speak`.
    speak: u64,
    said_at: u64,
    /// How the line ended. It may do so before its clip is there.
    ended: Option<Outcome>,
    answers: Arc<Answers>,
    ready: Receiver<Result<Clip, String>>,
}

impl VoiceNode {
    /// The servers that the voices ask are not its own, so they stay up when it does not.
    pub fn new(main: &str, voices: HashMap<String, Synth>) -> Self {
        Self { main: main.into(), voices, making: vec![], down: None }
    }
}

impl Node for VoiceNode {
    const WHO: &str = "voice";
    const MAY: Grant =
        Grant { say: &[cue::AUDIO, cue::STOP, part::STATUS], hear: &[persona::SPEAK, persona::DONE], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(30))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == persona::SPEAK {
            if let Some(speak) = sig.read::<Speak>()
                && let Some(synth) = self.voices.get(&speak.persona).or(self.voices.get(&self.main)).cloned()
            {
                let (send, ready) = channel();
                let answers = synth.answers.clone();
                std::thread::spawn(move || send.send(synth.clip(&speak.text)));
                let (line_id, speak, said_at) = (speak.line_id, sig.n, steady_ms());
                self.making.push(Making { line_id, speak, said_at, ended: None, answers, ready });
            }
        } else if let Some(done) = sig.read::<Done>() {
            // A line is over long before its program gives up on a server that hangs. So what comes of the
            // clip still counts, but it is too late to play.
            for made in self.making.iter_mut().filter(|made| made.line_id == done.line_id) {
                made.ended = Some(done.outcome);
            }
            if done.outcome == Outcome::Dropped {
                out.say(cue::STOP, json!(cue::Stop { line_id: done.line_id }));
            }
        }
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        let was = self.down.clone();
        self.making.retain(|Making { line_id, speak, said_at, ended, answers, ready }| match ready.try_recv() {
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
            Ok(Err(_)) if *ended == Some(Outcome::Dropped) => false,
            Ok(Err(why)) => {
                answers.no_clip(*said_at);
                tracing::warn!(%why, "a line was not voiced");
                self.down = Some(why);
                false
            }
            Ok(Ok(Clip { file, ms: duration_ms, made, volume })) => {
                if made {
                    answers.clip();
                }
                self.down = None;
                if ended.is_none() {
                    let (line_id, url) = (line_id.clone(), format!("/cue/{file}"));
                    let audio = cue::Audio { line_id, url, duration_ms, volume };
                    out.answer(*speak, cue::AUDIO, json!(audio));
                }
                false
            }
        });
        if self.down != was {
            out.say(part::STATUS, json!(part::Status { down: self.down.clone() }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    use std::process::Command;

    fn wav(data: u32, claimed: u32) -> Vec<u8> {
        let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        w.extend(16u32.to_le_bytes());
        w.extend([1, 0, 1, 0]);
        w.extend(8_000u32.to_le_bytes());
        w.extend(16_000u32.to_le_bytes());
        w.extend([2, 0, 16, 0]);
        w.extend(b"data");
        w.extend(claimed.to_le_bytes());
        w.extend(vec![0; data as usize]);
        w
    }

    #[test]
    fn length_comes_from_the_file() {
        assert_eq!(wav_ms(&wav(24_000, 24_000)), Some(1_500));
        assert_eq!(wav_ms(&wav(16_000, u32::MAX)), Some(1_000), "an unfinished header");
        for junk in [&b""[..], b"RIFF", b"RIFF\0\0\0\0WAVE", b"not a wav file at all"] {
            assert_eq!(wav_ms(junk), None);
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("pulse-voice-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Ten bytes, written `age` seconds ago.
    fn put(dir: &Path, name: &str, age: u64) {
        let mut file = std::fs::File::create(dir.join(name)).unwrap();
        file.write_all(&[0; 10]).unwrap();
        file.set_modified(std::time::SystemTime::now() - Duration::from_secs(age)).unwrap();
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<_> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    #[test]
    fn the_oldest_clips_go_and_nothing_else_does() {
        let dir = folder("prune");
        let clip = |text: &str| clip_name(&["say".into()], &[], text);
        let (old, middle, new) = (clip("old"), clip("middle"), clip("new"));
        put(&dir, &old, 300);
        put(&dir, &format!("part-{middle}"), 200);
        put(&dir, &new, 100);
        let others = ["0123456789abcdef.txt", "mine.wav", "0123456789ABCDEF.wav", "part-a.wav"];
        for name in others {
            put(&dir, name, 900);
        }
        assert_eq!(prune(&dir, 30), 0, "it fits");
        assert_eq!(prune(&dir, 29), 1);
        assert!(!dir.join(&old).exists());
        assert_eq!(prune(&dir, 10), 1);
        let mut left: Vec<String> = others.map(String::from).into_iter().chain([new]).collect();
        left.sort();
        assert_eq!(names(&dir), left);
        assert_eq!(prune(&dir.join("none"), 0), 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_link_out_of_the_cache_is_not_followed() {
        let (dir, outside) = (folder("links"), folder("outside"));
        put(&outside, "0123456789abcdef.wav", 0);
        let link = |at: &Path| {
            #[cfg(unix)]
            std::os::unix::fs::symlink(&outside, at).unwrap();
            // A junction, because Windows lets not everyone make a symbolic link.
            #[cfg(windows)]
            assert!(Command::new("cmd").args(["/c", "mklink", "/J"]).args([at, &outside]).status().unwrap().success());
        };
        link(&dir.join("fedcba9876543210.wav"));
        link(&dir.join("cache"));
        assert_eq!((prune(&dir, 0), prune(&dir.join("cache"), 0)), (0, 0));
        assert_eq!(names(&dir).len(), 2);
        assert_eq!(names(&outside).len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
        std::fs::remove_dir_all(outside).unwrap();
    }

    #[test]
    fn a_clip_is_named_by_voice_and_text() {
        let zira = ["say".to_string(), "Zira".to_string()];
        assert_eq!(clip_name(&zira, &[], "hi"), clip_name(&zira, &[], "hi"));
        assert_ne!(clip_name(&zira, &[], "hi"), clip_name(&zira, &[], "ho"));
        assert_ne!(clip_name(&zira, &[], "hi"), clip_name(&["say".into(), "David".into()], &[], "hi"));
        let ask = ["ask".to_string()];
        let voice = |n: &str| clip_name(&ask, &["serve".into(), n.into()], "hi");
        assert_ne!(voice("1"), voice("2"), "the voice is chosen in the server's arguments");
    }
}

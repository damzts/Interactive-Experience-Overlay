//! Turns a line into a sound file with a program the host chooses. The line goes in on
//! stdin, never on the command line, and clips are cached by program and text.

use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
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

#[derive(Debug, Clone)]
pub struct Synth {
    /// Program and arguments. `{out}` is replaced by the file to write.
    pub command: Vec<String>,
    /// The program that stays up for `command` to ask, with its arguments, or empty.
    pub server: Vec<String>,
    /// Where the program runs, so the config can name files beside itself.
    pub home: PathBuf,
    pub cache: PathBuf,
}

impl Synth {
    fn run(&self, text: &str, out: &Path) -> Result<(), String> {
        let out = out.to_string_lossy();
        let command: Vec<String> = self.command.iter().map(|p| p.replace("{out}", &out)).collect();
        let program = command.first().ok_or("the voice command is empty")?;
        let mut child = crate::program::program(&command, &self.home)
            .map_err(|e| e.to_string())?
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .spawn()
            .map_err(|e| format!("cannot run {program}: {e}"))?;
        // Dropping stdin after the write ends the input.
        child.stdin.take().ok_or("no stdin")?.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
        let started = Instant::now();
        loop {
            match child.try_wait().map_err(|e| e.to_string())? {
                Some(status) if status.success() => return Ok(()),
                Some(status) => return Err(format!("{program} failed: {status}")),
                None if started.elapsed() > TIMEOUT => {
                    let _ = child.kill();
                    return Err(format!("{program} took too long"));
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    /// The clip's file name and length, making it if the cache does not have it.
    /// Blocks, so call it off the async runtime.
    pub fn clip(&self, text: &str) -> Result<(String, u64), String> {
        let name = clip_name(&self.command, &self.server, text);
        let file = self.cache.join(&name);
        if !file.exists() {
            std::fs::create_dir_all(&self.cache).map_err(|e| e.to_string())?;
            // Written aside and renamed, so a killed program leaves no half clip.
            let part = self.cache.join(format!("part-{name}"));
            self.run(text, &part)?;
            std::fs::rename(&part, &file).map_err(|e| format!("the voice wrote no file: {e}"))?;
        }
        let ms = wav_ms(&std::fs::read(&file).map_err(|e| e.to_string())?).ok_or("the voice wrote no WAV")?;
        Ok((name, ms))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

//! The host's mic, as two programs any recognizer can be fitted into. The recorder
//! prints the path of one WAV file for each thing said, after `held ` if a key was held to
//! say it to her, and after `part ` if it is not finished. The transcriber is given that path
//! and prints what was said, which this node reports as `host.heard`, or as `host.hearing`
//! when unfinished. A third program may stay up for the transcriber to ask. It cannot command anything itself: the host gate decides what a heard
//! line means.

use pulse_link::{Grant, Node, Out};
use pulse_wire::host::{self, Heard, Hearing};
use serde_json::json;
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

/// What a recording is of.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Take {
    /// Not finished yet.
    Part,
    Said,
    /// Said with the key held.
    Held,
}

pub struct HostMic {
    lines: Receiver<(Take, String)>,
    /// Holds the stdin of the recorder and the server open. They end when that closes.
    _running: Vec<Child>,
    gone: bool,
}

impl HostMic {
    /// Runs the programs in `home`.
    pub fn start(
        record: &[String],
        server: Option<&[String]>,
        transcribe: &[String],
        home: &Path,
    ) -> std::io::Result<Self> {
        let server =
            server.map(|s| program(s, home)?.stdin(Stdio::piped()).stdout(Stdio::null()).spawn()).transpose()?;
        let mut child = program(record, home)?.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let output = child.stdout.take().expect("piped above");
        let (transcribe, home) = (transcribe.to_vec(), home.to_path_buf());
        // Checked now, so a bad config fails at start-up and not at the first word.
        program(&transcribe, &home)?;
        let (record, recordings) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if record.send(line).is_err() {
                    break;
                }
            }
        });
        let (send, lines) = channel();
        std::thread::spawn(move || {
            let mut waiting = VecDeque::new();
            while let Some(line) = waiting.pop_front().or_else(|| recordings.recv().ok()) {
                waiting.extend(recordings.try_iter());
                let (take, wav) = recorded(&line);
                // Speech has moved on, so only the newest look at it is worth the time.
                if take == Take::Part && !waiting.is_empty() {
                    forget(&home, wav);
                    continue;
                }
                let text = run_transcriber(&transcribe, &home, wav, take);
                if send.send((take, text)).is_err() {
                    break;
                }
            }
        });
        Ok(Self { lines, _running: server.into_iter().chain([child]).collect(), gone: false })
    }
}

fn program(command: &[String], home: &Path) -> std::io::Result<Command> {
    let [name, args @ ..] = command else {
        return Err(std::io::Error::other("a [mic] command is empty"));
    };
    // A path, unlike a bare name, is relative to the config's folder on every system.
    let local = home.join(name);
    let mut command =
        Command::new(if name.contains(['/', '\\']) && local.is_file() { local.as_path() } else { Path::new(name) });
    command.args(args);
    if !home.as_os_str().is_empty() {
        command.current_dir(home);
    }
    Ok(command)
}

/// The recording a line of the recorder names, and what it is of.
fn recorded(line: &str) -> (Take, &str) {
    let line = line.trim();
    let marked = |mark, take| line.strip_prefix(mark).map(|wav| (take, wav));
    marked("held ", Take::Held).or_else(|| marked("part ", Take::Part)).unwrap_or((Take::Said, line))
}

/// The recording is the host's voice and is not kept.
fn forget(home: &Path, wav: &str) {
    if wav.ends_with(".wav") {
        let _ = std::fs::remove_file(home.join(wav));
    }
}

/// What the transcriber makes of one recording, which is then deleted. Empty when it
/// heard nothing or failed, and the log says which.
fn run_transcriber(transcribe: &[String], home: &Path, wav: &str, take: Take) -> String {
    let mut command: Vec<String> = transcribe.iter().map(|arg| arg.replace("{wav}", wav)).collect();
    if command == transcribe {
        command.push(wav.into());
    }
    let run = program(&command, home).and_then(|mut command| command.stdin(Stdio::null()).output());
    forget(home, wav);
    match run {
        Err(why) => {
            tracing::warn!(%why, "the transcriber did not run");
            String::new()
        }
        Ok(out) => {
            // Line breaks are only how a transcriber wraps what was said.
            let said = String::from_utf8_lossy(&out.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
            let notes = String::from_utf8_lossy(&out.stderr);
            match out.status.success() {
                true if take == Take::Part => {}
                true => tracing::info!(%said, notes = %notes.trim(), "mic heard"),
                false => tracing::warn!(notes = %notes.trim(), "the transcriber failed"),
            }
            said
        }
    }
}

impl Node for HostMic {
    const WHO: &str = "host-mic";
    const MAY: Grant = Grant { say: &[host::HEARD, host::HEARING], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(50))
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        loop {
            match self.lines.try_recv() {
                Ok((_, text)) if text.is_empty() => {}
                Ok((Take::Part, text)) => out.say(host::HEARING, json!(Hearing { text })),
                Ok((take, text)) => out.say(host::HEARD, json!(Heard { text, held: take == Take::Held })),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !std::mem::replace(&mut self.gone, true) {
                        tracing::warn!("the mic recorder stopped");
                    }
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| a.to_string()).collect()
    }

    #[test]
    fn the_recorder_marks_what_a_recording_is_of() {
        assert_eq!(recorded("part 3.wav"), (Take::Part, "3.wav"));
        assert_eq!(recorded("held C:\\my mic\\1.wav\r"), (Take::Held, "C:\\my mic\\1.wav"));
        assert_eq!(recorded("cache/mic/2.wav"), (Take::Said, "cache/mic/2.wav"));
    }

    #[test]
    fn a_transcriber_is_any_program_that_takes_a_file_and_prints_text() {
        let home = std::env::temp_dir().join(format!("pulse-mic-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("a.wav"), "how are\nyou\n").unwrap();
        // Prints the file it is given, which stands in for recognizing it.
        let cat: &[&str] = if cfg!(windows) { &["cmd", "/c", "type"] } else { &["cat"] };
        assert_eq!(run_transcriber(&words(cat), &home, "a.wav", Take::Said), "how are you");
        assert!(!home.join("a.wav").exists(), "the recording is deleted");
        assert_eq!(run_transcriber(&words(&["no-such-program"]), &home, "b.wav", Take::Said), "");
        std::fs::write(home.join("c.wav"), "fine").unwrap();
        let named: Vec<String> = cat.iter().map(|a| a.to_string()).chain(["{wav}".into()]).collect();
        assert_eq!(run_transcriber(&named, &home, "c.wav", Take::Part), "fine");
        std::fs::remove_dir_all(home).unwrap();
    }
}

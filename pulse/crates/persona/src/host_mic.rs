//! The host's mic, as two programs any recognizer can be fitted into. The recorder
//! listens while a key is held and prints the path of one WAV file per press. The
//! transcriber is given that path and prints what was said, which this node reports as
//! `host.heard`. It cannot command anything itself: the host gate decides what a heard
//! line means.

use pulse_link::{Node, Out};
use pulse_wire::host::{self, Heard};
use serde_json::json;
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

pub struct HostMic {
    lines: Receiver<String>,
    /// Holds the recorder's stdin open. It ends when that closes.
    _recorder: Option<Child>,
    gone: bool,
}

impl HostMic {
    /// Runs both programs in `home`.
    pub fn start(record: &[String], transcribe: &[String], home: &Path) -> std::io::Result<Self> {
        let mut child = program(record, home)?.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
        let output = child.stdout.take().expect("piped above");
        let (transcribe, home) = (transcribe.to_vec(), home.to_path_buf());
        // Checked now, so a bad config fails at start-up and not at the first word.
        program(&transcribe, &home)?;
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for wav in BufReader::new(output).lines().map_while(Result::ok) {
                let said = run_transcriber(&transcribe, &home, wav.trim());
                if send.send(said).is_err() {
                    break;
                }
            }
        });
        Ok(Self { lines, _recorder: Some(child), gone: false })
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

/// What the transcriber makes of one recording, which is then deleted. Empty when it
/// heard nothing or failed, and the log says which.
fn run_transcriber(transcribe: &[String], home: &Path, wav: &str) -> String {
    let run = program(transcribe, home).and_then(|mut command| command.arg(wav).stdin(Stdio::null()).output());
    // The recording is the host's voice and is not kept.
    if wav.ends_with(".wav") {
        let _ = std::fs::remove_file(home.join(wav));
    }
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
                true => tracing::info!(%said, notes = %notes.trim(), "mic heard"),
                false => tracing::warn!(notes = %notes.trim(), "the transcriber failed"),
            }
            said
        }
    }
}

impl Node for HostMic {
    fn who(&self) -> &'static str {
        "host-mic"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[]
    }

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(50))
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        loop {
            match self.lines.try_recv() {
                Ok(line) => {
                    let text = line.trim();
                    if !text.is_empty() {
                        out.say(host::HEARD, json!(Heard { text: text.into() }));
                    }
                }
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
    fn a_transcriber_is_any_program_that_takes_a_file_and_prints_text() {
        let home = std::env::temp_dir().join(format!("pulse-mic-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("a.wav"), "how are\nyou\n").unwrap();
        // Prints the file it is given, which stands in for recognizing it.
        let cat: &[&str] = if cfg!(windows) { &["cmd", "/c", "type"] } else { &["cat"] };
        assert_eq!(run_transcriber(&words(cat), &home, "a.wav"), "how are you");
        assert!(!home.join("a.wav").exists(), "the recording is deleted");
        assert_eq!(run_transcriber(&words(&["no-such-program"]), &home, "b.wav"), "");
        std::fs::remove_dir_all(home).unwrap();
    }
}

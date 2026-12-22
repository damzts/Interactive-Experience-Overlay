//! The host's mic. A program listens while a key is held and prints one command word per
//! line, and this node reports each as `host.heard`. It cannot command anything itself:
//! the host gate decides what a heard word may do.

use crate::host_gate::MIC_COMMANDS;
use pulse_link::{Node, Out, now_ms};
use pulse_wire::{
    Signal,
    host::{self, Heard},
    persona::{self, Done, Speak},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Child, Command, Stdio},
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

/// How long past its estimate a line may run before its `done` is given up on.
const DONE_GRACE_MS: u64 = 30_000;

pub struct HostMic {
    words: Receiver<String>,
    /// Holds the program's stdin open. The program ends when it closes.
    _program: Option<Child>,
    /// The line being said, and when to stop waiting for its `done`.
    speaking: Option<(String, u64)>,
    gone: bool,
}

impl HostMic {
    /// Runs `command` in `home`.
    pub fn start(command: &[String], home: &Path) -> std::io::Result<Self> {
        let [program, args @ ..] = command else {
            return Err(std::io::Error::other("[mic] command is empty"));
        };
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::piped()).stdout(Stdio::piped());
        if !home.as_os_str().is_empty() {
            command.current_dir(home);
        }
        let mut child = command.spawn()?;
        let output = child.stdout.take().expect("piped above");
        let (send, words) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { words, _program: Some(child), speaking: None, gone: false })
    }

    /// The word to report, if it may be heard now. While the persona speaks her own voice
    /// could reach the mic, so only the word that silences her counts.
    fn admit(&self, line: &str, now: u64) -> Option<String> {
        let word = line.trim().to_ascii_lowercase();
        let talking = self.speaking.as_ref().is_some_and(|(_, until)| now < *until);
        (MIC_COMMANDS.contains(&word.as_str()) && (!talking || word == "shush")).then_some(word)
    }
}

impl Node for HostMic {
    fn who(&self) -> &'static str {
        "host-mic"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[persona::SPEAK, persona::DONE]
    }

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(50))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        let body = Value::clone(&sig.body);
        if sig.topic == persona::SPEAK {
            if let Ok(speak) = serde_json::from_value::<Speak>(body) {
                self.speaking = Some((speak.line_id, now_ms().saturating_add(speak.est_ms + DONE_GRACE_MS)));
            }
        } else if let Ok(done) = serde_json::from_value::<Done>(body)
            && self.speaking.as_ref().is_some_and(|(id, _)| *id == done.line_id)
        {
            self.speaking = None;
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        loop {
            match self.words.try_recv() {
                Ok(line) => {
                    if let Some(text) = self.admit(&line, now) {
                        out.say(host::HEARD, json!(Heard { text }));
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if !std::mem::replace(&mut self.gone, true) {
                        tracing::warn!("the mic program stopped");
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

    #[test]
    fn only_listed_words_count_and_only_shush_while_she_talks() {
        let mut mic = HostMic { words: channel().1, _program: None, speaking: None, gone: false };
        assert_eq!(mic.admit(" Clear\r", 0).as_deref(), Some("clear"));
        assert_eq!(mic.admit("say buy my coin", 0), None);
        mic.speaking = Some(("a".into(), 100));
        assert_eq!(mic.admit("clear", 99), None);
        assert_eq!(mic.admit("shush", 99).as_deref(), Some("shush"));
        assert_eq!(mic.admit("clear", 100).as_deref(), Some("clear"), "a lost done does not mute for good");
    }
}

//! The host's mic. A program listens while a key is held and prints what was said, and
//! this node reports each line as `host.heard`. It cannot command anything itself: the
//! host gate decides what a heard line means.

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
    /// Holds the program's stdin open. The program ends when it closes.
    _program: Option<Child>,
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
        let (send, lines) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(output).lines().map_while(Result::ok) {
                if send.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self { lines, _program: Some(child), gone: false })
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
                        tracing::warn!("the mic program stopped");
                    }
                    break;
                }
            }
        }
    }
}

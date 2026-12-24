//! The host's mic, as two programs any recognizer can be fitted into. The recorder
//! prints the path of one WAV file for each thing said, after `held ` if a key was held to
//! say it to her, and after `part ` if it is not finished. A sentence can come in several files: all
//! but the last follow `more `, and `end` or `drop` can take the place of the last. The transcriber is given that path
//! and prints what was said, which this node reports as `host.heard`, or as `host.hearing`
//! when unfinished. A third program may stay up for the transcriber to ask. It cannot command anything itself: the host gate decides what a heard
//! line means.

use pulse_core::system;
use pulse_link::{
    Grant, Node, Out, PRIVATE,
    program::{Running, finish, program},
};
use pulse_wire::host::{self, Heard, Hearing};
use serde_json::json;
use std::{
    collections::VecDeque,
    io::{BufRead, BufReader, Read},
    path::Path,
    process::{Command, Output, Stdio},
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
    /// The sentence goes on in the next recording.
    More,
    /// Nothing followed the last recording.
    End,
    /// The sentence that was begun is to be forgotten.
    Drop,
}

/// How long the transcriber may take for one recording. The longest has 15 seconds of sound, and
/// one that loads its model each time needs some more.
fn limit() -> Duration {
    Duration::from_secs(system::get().mic.transcribe_seconds)
}

/// Enough for any command. Of a longer sentence the end is kept, because her name may be in it.
const MOST_BEFORE: usize = 40;

/// Puts together the sentences that the recorder cut.
#[derive(Default)]
struct Sentence {
    before: Vec<String>,
}

impl Sentence {
    /// What to report for a finished recording.
    fn hear(&mut self, take: Take, text: String) -> Option<Heard> {
        if take == Take::Drop {
            self.before.clear();
            return None;
        }
        let more = take == Take::More;
        if more && !text.is_empty() {
            self.before.push(text.clone());
            if self.before.len() > MOST_BEFORE {
                self.before.remove(0);
            }
        }
        let before = if more { vec![] } else { std::mem::take(&mut self.before) };
        let heard = Heard { text, held: take == Take::Held, more, before };
        (!heard.text.is_empty() || !heard.before.is_empty()).then_some(heard)
    }
}

pub struct HostMic {
    lines: Receiver<(Take, String)>,
    sentence: Sentence,
    _recorder: Running,
}

impl HostMic {
    /// Runs the programs in `home`.
    pub fn start(record: &[String], transcribe: &[String], home: &Path) -> std::io::Result<Self> {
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
                let text = match take {
                    Take::End | Take::Drop => String::new(),
                    _ => run_transcriber(&transcribe, &home, wav, take, limit()),
                };
                if send.send((take, text)).is_err() {
                    break;
                }
            }
        });
        Ok(Self { lines, sentence: Sentence::default(), _recorder: Running(child) })
    }
}

/// The recording a line of the recorder names, and what it is of.
fn recorded(line: &str) -> (Take, &str) {
    let line = line.trim();
    match line {
        "end" => return (Take::End, ""),
        "drop" => return (Take::Drop, ""),
        _ => {}
    }
    let marks = [("held ", Take::Held), ("part ", Take::Part), ("more ", Take::More)];
    marks.into_iter().find_map(|(mark, take)| Some((take, line.strip_prefix(mark)?))).unwrap_or((Take::Said, line))
}

/// The recording is the host's voice and is not kept.
fn forget(home: &Path, wav: &str) {
    if wav.ends_with(".wav") {
        let _ = std::fs::remove_file(home.join(wav));
    }
}

/// How a program ended, and all it printed. Nothing if it was stopped at the limit.
fn output(mut command: Command, limit: Duration) -> std::io::Result<Option<Output>> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    // Read meanwhile, because a program waits when nobody takes what it prints. On threads that are
    // left behind if a program that this one started keeps the pipe open.
    fn read(mut from: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
        let (send, all) = channel();
        std::thread::spawn(move || {
            let mut text = vec![];
            let _ = from.read_to_end(&mut text);
            send.send(text)
        });
        all
    }
    let (said, notes) = (read(child.stdout.take().expect("piped")), read(child.stderr.take().expect("piped")));
    let Some(status) = finish(&mut child, limit)? else { return Ok(None) };
    let (stdout, stderr) = (said.recv_timeout(limit), notes.recv_timeout(limit));
    Ok(stdout.ok().zip(stderr.ok()).map(|(stdout, stderr)| Output { status, stdout, stderr }))
}

/// What the transcriber makes of one recording, which is then deleted. Empty when it
/// heard nothing or failed, and the log says which.
fn run_transcriber(transcribe: &[String], home: &Path, wav: &str, take: Take, limit: Duration) -> String {
    let mut command: Vec<String> = transcribe.iter().map(|arg| arg.replace("{wav}", wav)).collect();
    if command == transcribe {
        command.push(wav.into());
    }
    let run = program(&command, home).and_then(|command| output(command, limit));
    forget(home, wav);
    match run {
        Err(why) => {
            tracing::warn!(%why, "the transcriber did not run");
            String::new()
        }
        Ok(None) => {
            tracing::warn!("the transcriber took too long and was stopped");
            String::new()
        }
        Ok(Some(out)) => {
            // Line breaks are only how a transcriber wraps what was said.
            let said = String::from_utf8_lossy(&out.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
            let notes = String::from_utf8_lossy(&out.stderr);
            match out.status.success() {
                true if take == Take::Part => {}
                true => tracing::info!(target: PRIVATE, %said, notes = %notes.trim(), "mic heard"),
                false => tracing::warn!(target: PRIVATE, notes = %notes.trim(), "the transcriber failed"),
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
                Ok((Take::Part, text)) if text.is_empty() => {}
                Ok((Take::Part, text)) => out.say(host::HEARING, json!(Hearing { text })),
                Ok((take, text)) => {
                    if let Some(heard) = self.sentence.hear(take, text) {
                        out.say(host::HEARD, json!(heard));
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    out.fail("the mic recorder ended");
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
        assert_eq!(recorded("more 4.wav"), (Take::More, "4.wav"));
        assert_eq!(recorded("end\r"), (Take::End, ""));
        assert_eq!(recorded("drop"), (Take::Drop, ""));
    }

    #[test]
    fn a_cut_sentence_is_shown_at_once_and_whole_at_its_end() {
        let mut sentence = Sentence::default();
        let mut hear =
            |take, text: &str| sentence.hear(take, text.into()).map(|h| (h.text, h.more, h.before.join("|")));
        let is = |text: &str, more, before: &str| Some((text.to_string(), more, before.to_string()));
        assert_eq!(hear(Take::More, "one"), is("one", true, ""));
        assert_eq!(hear(Take::More, ""), None, "nothing was recognized");
        assert_eq!(hear(Take::More, "two"), is("two", true, ""));
        assert_eq!(hear(Take::Said, "three"), is("three", false, "one|two"));
        assert_eq!(hear(Take::Said, "new"), is("new", false, ""), "after a real pause");
        assert_eq!(hear(Take::More, "one"), is("one", true, ""));
        assert_eq!(hear(Take::End, ""), is("", false, "one"));
        assert_eq!(hear(Take::More, "one"), is("one", true, ""));
        assert_eq!(hear(Take::Drop, ""), None);
        assert_eq!(hear(Take::Said, "new"), is("new", false, ""), "the mic was closed in between");
        for n in 0..100 {
            hear(Take::More, &n.to_string());
        }
        let (_, _, before) = hear(Take::End, "").unwrap();
        assert!(before.starts_with("60|") && before.ends_with("|99"), "{before}");
    }

    #[test]
    fn a_transcriber_is_any_program_that_takes_a_file_and_prints_text() {
        let home = std::env::temp_dir().join(format!("pulse-mic-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join("a.wav"), "how are\nyou\n").unwrap();
        // Prints the file it is given, which stands in for recognizing it.
        let cat: &[&str] = if cfg!(windows) { &["cmd", "/c", "type"] } else { &["cat"] };
        assert_eq!(run_transcriber(&words(cat), &home, "a.wav", Take::Said, limit()), "how are you");
        assert!(!home.join("a.wav").exists(), "the recording is deleted");
        assert_eq!(run_transcriber(&words(&["no-such-program"]), &home, "b.wav", Take::Said, limit()), "");
        std::fs::write(home.join("c.wav"), "fine").unwrap();
        let named: Vec<String> = cat.iter().map(|a| a.to_string()).chain(["{wav}".into()]).collect();
        assert_eq!(run_transcriber(&named, &home, "c.wav", Take::Part, limit()), "fine");
        std::fs::write(home.join("d.wav"), "").unwrap();
        let hang: &[&str] = match cfg!(windows) {
            true => &["powershell", "-NoProfile", "-Command", "Start-Sleep 9 # {wav}"],
            false => &["sh", "-c", "exec sleep 9 # {wav}"],
        };
        let started = std::time::Instant::now();
        assert_eq!(run_transcriber(&words(hang), &home, "d.wav", Take::Said, Duration::from_millis(300)), "");
        assert!(started.elapsed() < Duration::from_secs(5), "one that hangs is stopped");
        assert!(!home.join("d.wav").exists());
        std::fs::remove_dir_all(home).unwrap();
    }
}

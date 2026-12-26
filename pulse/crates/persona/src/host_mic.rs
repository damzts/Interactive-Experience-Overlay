//! Hears the host's mic, through a program that any recognizer can be fitted into. It prints what was
//! said, one line for each thing, after `said `, after `held ` if a key was held to say it to her, and
//! after `part ` if it is not finished. A sentence can come in several lines: all but the last follow
//! `more `, and `end` or `drop` can take the place of the last. `missed ` before one of these, without
//! words, says that its recognizer gave no answer, which silence is not. This node reports the words as `host.heard`, or as `host.hearing` when unfinished.
//!
//! It cannot command anything: the host gate decides what a heard line means.

use pulse_link::{
    Grant, Node, Out, PRIVATE,
    program::{Answers, Running, program},
    steady_ms,
};
use pulse_wire::host::{self, Heard, Hearing};
use serde_json::json;
use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::Stdio,
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::Duration,
};

/// What a line is of.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Take {
    /// Not finished yet.
    Part,
    Said,
    /// Said with the key held.
    Held,
    /// The sentence goes on in the next line.
    More,
    /// Nothing followed the last line.
    End,
    /// The sentence that was begun is to be forgotten.
    Drop,
}

/// Enough for any command. Of a longer sentence the end is kept, because her name may be in it.
const MOST_BEFORE: usize = 40;

/// Puts together the sentences that the listener cut.
#[derive(Default)]
struct Sentence {
    before: Vec<String>,
}

impl Sentence {
    /// What to report for a finished line.
    fn hear(&mut self, take: Take, text: String) -> Option<Heard> {
        match take {
            Take::Drop => {
                self.before.clear();
                return None;
            }
            // Unfinished words are only shown.
            Take::Part => return None,
            Take::Said | Take::Held | Take::More | Take::End => {}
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
    _listener: Running,
}

/// Starts a program in `home` whose lines go to `each`, until it says that nobody wants them.
fn lines_of(
    command: &[String],
    home: &Path,
    mut each: impl FnMut(String) -> bool + Send + 'static,
) -> std::io::Result<Running> {
    let mut child = program(command, home)?.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn()?;
    let output = child.stdout.take().expect("piped above");
    std::thread::spawn(move || {
        for line in BufReader::new(output).split(b'\n').map_while(Result::ok) {
            // One bad letter must not end the mic.
            if !each(String::from_utf8_lossy(&line).trim().to_string()) {
                break;
            }
        }
    });
    Ok(Running(child))
}

impl HostMic {
    /// Runs one program in `home` that prints what was said. `answers` learns whether its recognizer answers.
    pub fn listen(command: &[String], home: &Path, answers: Arc<Answers>) -> std::io::Result<Self> {
        let (send, lines) = channel();
        let listener = lines_of(command, home, move |line| {
            let missed = line.strip_prefix("missed ");
            let Some((take, words)) = heard(missed.unwrap_or(&line)) else {
                tracing::warn!("the listener printed a line that does not say what it is");
                return true;
            };
            match take {
                _ if missed.is_some() => {
                    answers.missed(steady_ms());
                    tracing::warn!("the recognizer gave no answer");
                }
                // Nobody was asked for these.
                Take::End | Take::Drop => {}
                Take::Part => answers.answered(),
                Take::Said | Take::Held | Take::More => {
                    answers.answered();
                    tracing::info!(target: PRIVATE, said = words, "mic heard");
                }
            }
            send.send((take, words.to_string())).is_ok()
        })?;
        Ok(Self { lines, sentence: Sentence::default(), _listener: listener })
    }
}

/// What a line of the listener is of, and the words. Nothing if it does not start with a mark, because
/// what it is cannot be guessed from words.
fn heard(line: &str) -> Option<(Take, &str)> {
    let (mark, words) = line.split_once(' ').unwrap_or((line, ""));
    let take = match mark {
        "part" => Take::Part,
        "said" => Take::Said,
        "held" => Take::Held,
        "more" => Take::More,
        "end" => Take::End,
        "drop" => Take::Drop,
        _ => return None,
    };
    Some((take, words.trim()))
}

impl Node for HostMic {
    const WHO: &str = "host-mic";
    const MAY: Grant = Grant { say: &[host::HEARD, host::HEARING], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(20))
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
                    out.fail("the program that listens to the mic ended");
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
    fn the_listener_says_what_each_line_is() {
        assert_eq!(heard("said the end"), Some((Take::Said, "the end")));
        assert_eq!(heard("held "), Some((Take::Held, "")), "nothing more was said before the key was let go");
        assert_eq!(heard("part a"), Some((Take::Part, "a")));
        assert_eq!(heard("more a"), Some((Take::More, "a")));
        assert_eq!(heard("end"), Some((Take::End, "")));
        assert_eq!(heard("drop"), Some((Take::Drop, "")));
        assert_eq!(heard("ending soon"), None, "words are not taken for a mark");
        assert_eq!(heard(""), None);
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
        assert_eq!(hear(Take::Held, ""), is("", false, "one"), "a failure at the end does not lose the sentence");
        assert_eq!(hear(Take::More, "one"), is("one", true, ""));
        assert_eq!(hear(Take::Drop, ""), None);
        assert_eq!(hear(Take::Said, "new"), is("new", false, ""), "the mic was closed in between");
        for n in 0..100 {
            hear(Take::More, &n.to_string());
        }
        let (_, _, before) = hear(Take::End, "").unwrap();
        assert!(before.starts_with("60|") && before.ends_with("|99"), "{before}");
    }
}

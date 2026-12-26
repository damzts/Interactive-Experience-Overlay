//! Decides which line is said next, one at a time. The mouth is idle or speaking one line; everything else
//! waits in a queue or is dropped, and every line ends in exactly one `done`. `Mouth`
//! reads no clock: the time comes in with each call.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{
    system,
    text::{denied, fold},
};
use pulse_wire::{
    Signal, cue,
    host::{self, Cmd, Command},
    persona::{self, Done, Kind, Mood, Offer, Outcome, Speak},
    stage::{self, VoiceProps},
    twitch::{self, Origin, Removed},
};
use serde_json::json;
use std::{
    collections::{HashMap, VecDeque},
    time::Duration,
};

/// Room for the longest answer that a persona may give, and the name of a viewer before it.
const MAX_CHARS: usize = 300;
/// Silence after a voiced line.
const VOICE_TAIL_MS: u64 = 300;

/// Never waits in line: it is said into silence or not at all.
fn is_filler(kind: Kind) -> bool {
    matches!(kind, Kind::Thought)
}

/// A queued line older than this is no longer worth saying.
fn max_age_ms(kind: Kind) -> u64 {
    let mouth = &system::get().mouth;
    1_000
        * match kind {
            Kind::Attention | Kind::Digest => mouth.late_seconds,
            Kind::Reply => mouth.reply_late_seconds,
            Kind::Read => mouth.read_late_seconds,
            Kind::Thought => 0,
        }
}

/// Least time between two accepted lines of one kind.
fn kind_gap_ms(kind: Kind) -> u64 {
    let mouth = &system::get().mouth;
    1_000
        * match kind {
            Kind::Attention => 0,
            Kind::Digest => mouth.recap_gap_seconds,
            Kind::Reply => mouth.reply_gap_seconds,
            Kind::Read => mouth.read_gap_seconds,
            Kind::Thought => mouth.idle_gap_seconds,
        }
}

/// Whether a line that comes too soon waits for its time. Somebody paid for it or decided it, so it is not dropped for
/// that. It still goes stale.
fn waits(kind: Kind) -> bool {
    matches!(kind, Kind::Reply | Kind::Attention)
}

/// How long a caption stays up: long enough to read it.
pub fn est_ms(text: &str) -> u64 {
    (1_500 + 60 * text.chars().count() as u64).clamp(2_000, 18_000)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub id: String,
    pub text: String,
    pub kind: Kind,
    pub mood: Mood,
    pub source: String,
    /// The host asked for it, so the limits that keep chat in check do not apply.
    pub asked: bool,
    /// Who says it, or nobody for the main persona.
    pub persona: Option<String>,
    /// The chat message it is about.
    pub about: Option<Origin>,
}

#[derive(Debug, PartialEq)]
pub enum Act {
    Speak(Speak),
    /// `spoke` is the `n` of the line's `speak`, if it had one.
    Done {
        done: Done,
        spoke: Option<u64>,
    },
}

struct Queued {
    line: Line,
    at: u64,
}

struct Playing {
    line: Line,
    until: u64,
    /// Filled in once the hub has numbered the `speak`.
    n: Option<u64>,
}

#[derive(Default)]
pub struct Mouth {
    /// The main persona, who says what names nobody.
    main: String,
    deny: Vec<String>,
    queue: Vec<Queued>,
    playing: Option<Playing>,
    /// Folded text of accepted lines, for the repeat check.
    recent: Vec<(String, u64)>,
    /// When a line of each kind was last accepted, or begun for the kinds that wait.
    last_kind: HashMap<Kind, u64>,
    last_source: HashMap<String, u64>,
}

impl Mouth {
    pub fn new(main: &str, deny: &[String]) -> Self {
        Self { main: main.into(), deny: deny.to_vec(), ..Default::default() }
    }

    fn speaker(&self, line: &Line) -> String {
        line.persona.as_ref().unwrap_or(&self.main).clone()
    }

    fn done(&self, line: &Line, why: Option<&str>, spoke: Option<u64>) -> Act {
        let outcome = if why.is_some() { Outcome::Dropped } else { Outcome::Spoken };
        let done = Done { persona: self.speaker(line), line_id: line.id.clone(), outcome, why: why.map(Into::into) };
        Act::Done { done, spoke }
    }

    /// Why this line must not be queued. It is dropped whole, never rewritten.
    fn refusal(&self, line: &Line, now: u64) -> Option<&'static str> {
        let limits = &system::get().mouth;
        let text = fold(&line.text);
        let soon = |last: Option<&u64>, gap: u64| last.is_some_and(|at| now.saturating_sub(*at) < gap);
        let open = self.playing.iter().map(|p| &p.line).chain(self.queue.iter().map(|q| &q.line));
        if text.is_empty() {
            Some("empty")
        } else if line.text.chars().count() > MAX_CHARS {
            Some("too_long")
        } else if denied(&text, &self.deny) {
            Some("denied")
        } else if open.into_iter().any(|l| fold(&l.text) == text)
            || (!line.asked
                && self
                    .recent
                    .iter()
                    .any(|(t, at)| *t == text && now.saturating_sub(*at) < limits.repeat_seconds * 1_000))
        {
            Some("duplicate")
        } else if is_filler(line.kind) && (self.playing.is_some() || !self.queue.is_empty()) {
            Some("busy")
        } else if !line.asked
            && !waits(line.kind)
            && (soon(self.last_kind.get(&line.kind), kind_gap_ms(line.kind))
                || soon(self.last_source.get(&line.source), limits.gap_seconds * 1_000))
        {
            Some("rate")
        } else {
            None
        }
    }

    /// Makes room for `line` by evicting the newest of the least urgent below it. What the host asked for goes before the
    /// rest of its kind.
    fn evict_below(&mut self, line: &Line) -> Option<Line> {
        let rank = |line: &Line| (line.kind, line.asked);
        let (i, lowest) = self.queue.iter().enumerate().rev().min_by_key(|(_, q)| rank(&q.line))?;
        (rank(&lowest.line) < rank(line)).then(|| self.queue.remove(i).line)
    }

    /// Whether a line that waits may begin.
    fn is_due(&self, line: &Line, now: u64) -> bool {
        let last = self.last_kind.get(&line.kind);
        line.asked || !waits(line.kind) || last.is_none_or(|at| now.saturating_sub(*at) >= kind_gap_ms(line.kind))
    }

    pub fn offer(&mut self, line: Line, now: u64) -> Vec<Act> {
        let mut acts = self.tick(now);
        if let Some(why) = self.refusal(&line, now) {
            acts.push(self.done(&line, Some(why), None));
            return acts;
        }
        let limits = &system::get().mouth;
        if self.queue.len() >= limits.queue {
            match self.evict_below(&line) {
                Some(evicted) => acts.push(self.done(&evicted, Some("full"), None)),
                None => {
                    acts.push(self.done(&line, Some("full"), None));
                    return acts;
                }
            }
        }
        self.recent.retain(|(_, at)| now.saturating_sub(*at) < limits.repeat_seconds * 1_000);
        self.recent.push((fold(&line.text), now));
        if !waits(line.kind) {
            self.last_kind.insert(line.kind, now);
        }
        self.last_source.insert(line.source.clone(), now);
        self.queue.push(Queued { line, at: now });
        acts.extend(self.tick(now));
        acts
    }

    /// Finishes a line whose time is up, forgets stale ones, and starts the next.
    pub fn tick(&mut self, now: u64) -> Vec<Act> {
        let mut acts = vec![];
        if let Some(p) = self.playing.take_if(|p| p.until <= now) {
            acts.push(self.done(&p.line, None, p.n));
        }
        let (stale, fresh): (Vec<_>, Vec<_>) = std::mem::take(&mut self.queue)
            .into_iter()
            .partition(|q| now.saturating_sub(q.at) > max_age_ms(q.line.kind) && !is_filler(q.line.kind));
        self.queue = fresh;
        acts.extend(stale.iter().map(|q| self.done(&q.line, Some("stale"), None)));
        if self.playing.is_none() {
            // Highest kind first, oldest first within it.
            let due = self.queue.iter().enumerate().rev().filter(|(_, q)| self.is_due(&q.line, now));
            if let Some((i, _)) = due.max_by_key(|(_, q)| q.line.kind) {
                let line = self.queue.remove(i).line;
                if waits(line.kind) {
                    self.last_kind.insert(line.kind, now);
                }
                let est_ms = est_ms(&line.text);
                acts.push(Act::Speak(Speak {
                    persona: self.speaker(&line),
                    line_id: line.id.clone(),
                    text: line.text.clone(),
                    kind: line.kind,
                    mood: line.mood,
                    est_ms,
                }));
                self.playing = Some(Playing { line, until: now.saturating_add(est_ms), n: None });
            }
        }
        acts
    }

    /// The hub numbered our `speak`, so its `done` can point back to it.
    pub fn committed(&mut self, line_id: &str, n: u64) {
        if let Some(p) = self.playing.as_mut().filter(|p| p.line.id == line_id) {
            p.n = Some(n);
        }
    }

    /// The voice has the clip: pace on its real length instead of the estimate.
    pub fn voiced(&mut self, line_id: &str, now: u64, duration_ms: u64) {
        if let Some(p) = self.playing.as_mut().filter(|p| p.line.id == line_id) {
            p.until = now.saturating_add(duration_ms.min(system::get().longest_clip_ms()) + VOICE_TAIL_MS);
        }
    }

    /// Drops the lines that wait and are about chat that was removed.
    pub fn forget(&mut self, removed: &Removed) -> Vec<Act> {
        let gone = |q: &mut Queued| q.line.about.as_ref().is_some_and(|from| removed.covers(from));
        let gone: Vec<_> = self.queue.extract_if(.., gone).collect();
        gone.iter().map(|q| self.done(&q.line, Some("removed"), None)).collect()
    }

    pub fn is_quiet(&self) -> bool {
        self.playing.is_none() && self.queue.is_empty()
    }

    /// The host's stop button: the one thing that cuts a line.
    pub fn shush(&mut self) -> Vec<Act> {
        let playing = self.playing.take().map(|p| self.done(&p.line, Some("shush"), p.n));
        let queued: Vec<_> = std::mem::take(&mut self.queue);
        playing.into_iter().chain(queued.iter().map(|q| self.done(&q.line, Some("shush"), None))).collect()
    }
}

/// How many commands of the host the mouth remembers, to know the lines that answer them.
const COMMANDS: usize = 64;

pub struct MouthNode {
    mouth: Mouth,
    /// The `n` of the last commands.
    commands: VecDeque<u64>,
    /// Whether nobody talks, as it is on stage.
    quiet: Option<bool>,
    /// The end of a line that the mouth before this one left open, and the `n` of its `speak`.
    left: Option<(Done, u64)>,
}

impl MouthNode {
    /// `main` is the id of the persona who says what names nobody.
    pub fn new(main: &str, deny: &[String]) -> Self {
        Self { mouth: Mouth::new(main, deny), commands: VecDeque::new(), quiet: None, left: None }
    }

    /// Takes over from a mouth that stopped. A line that has no `done` in the log gets one, because
    /// the voice, the caption and the sources wait for it.
    pub fn after<'a>(mut self, log: impl Iterator<Item = &'a Signal>) -> Self {
        for sig in log {
            if Cmd::of(sig).is_some() {
                self.commanded(sig);
            } else if sig.topic == persona::SPEAK {
                self.left = sig.read::<Speak>().map(|Speak { persona, line_id, .. }| {
                    let why = Some("restart".into());
                    (Done { persona, line_id, outcome: Outcome::Dropped, why }, sig.n)
                });
            } else if sig.topic == persona::DONE {
                self.left.take_if(|(open, _)| sig.body["line_id"] == open.line_id.as_str());
            }
        }
        self
    }

    /// A program of the owner may command too, but what comes of that keeps to the limits.
    fn commanded(&mut self, sig: &Signal) {
        if sig.from != host::GATE {
            return;
        }
        self.commands.push_back(sig.n);
        if self.commands.len() > COMMANDS {
            self.commands.pop_front();
        }
    }
}

fn say(acts: Vec<Act>, out: &mut Out) {
    for act in acts {
        match act {
            Act::Speak(speak) => out.say(persona::SPEAK, json!(speak)),
            Act::Done { done, spoke } => {
                if let Some(why) = &done.why {
                    tracing::info!(line = %done.line_id, %why, "a line was dropped");
                }
                match spoke {
                    Some(n) => out.answer(n, persona::DONE, json!(done)),
                    None => out.say(persona::DONE, json!(done)),
                }
            }
        }
    }
}

impl Node for MouthNode {
    const WHO: &str = "mouth";
    const MAY: Grant = Grant {
        say: &[persona::SPEAK, persona::DONE, stage::PUT],
        hear: &["persona.offer.*", "do.*", persona::SPEAK, cue::AUDIO, twitch::REMOVED],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(kind) = Kind::from_offer_topic(&sig.topic) {
            if let Some(Offer { line_id, text, persona, mood, about }) = sig.read() {
                let asked = sig.re.is_some_and(|re| self.commands.contains(&re));
                let line = Line { id: line_id, text, kind, mood, source: sig.from.clone(), asked, persona, about };
                say(self.mouth.offer(line, steady_ms()), out);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = sig.read::<Speak>() {
                self.mouth.committed(&speak.line_id, sig.n);
            }
        } else if sig.topic == cue::AUDIO {
            if let Some(audio) = sig.read::<cue::Audio>() {
                self.mouth.voiced(&audio.line_id, steady_ms(), audio.duration_ms);
            }
        } else if sig.topic == twitch::REMOVED {
            if let Some(removed) = sig.read() {
                say(self.mouth.forget(&removed), out);
            }
        } else if let Some(cmd) = Cmd::of(sig) {
            self.commanded(sig);
            match cmd.cmd {
                Command::Say => {
                    let id = format!("say-{}", sig.n);
                    let line = Line {
                        id,
                        text: cmd.args,
                        kind: Kind::Attention,
                        mood: Mood::Neutral,
                        source: sig.from.clone(),
                        asked: sig.from == host::GATE,
                        persona: None,
                        about: None,
                    };
                    say(self.mouth.offer(line, steady_ms()), out);
                }
                Command::Shush => say(self.mouth.shush(), out),
                _ => {}
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some((done, speak)) = self.left.take() {
            out.answer(speak, persona::DONE, json!(done));
        }
        say(self.mouth.tick(now), out);
        let quiet = self.mouth.is_quiet();
        if self.quiet.replace(quiet) != Some(quiet) {
            out.say(stage::PUT, json!({"id": "voice", "kind": "voice", "props": VoiceProps { quiet }}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_host_is_said_whatever_the_limits_are() {
        let mut node = MouthNode::new("ene", &[]);
        let mut says = |n: u64, from: &str| {
            let mut out = Out::new(Some(n));
            let (topic, body) = (host::DO_SAY.into(), json!({ "args": format!("line {n}") }));
            node.on_signal(&Signal { n, at: 0, topic, from: from.into(), re: None, root: n, depth: 0, body }, &mut out);
            let own = format!("say-{n}");
            out.drain().iter().filter(|(topic, body, _)| topic == persona::DONE && body["line_id"] == own).count()
        };
        let dropped = (1..40).map(|n| says(n, "lamp")).sum::<usize>();
        assert!(dropped > 0, "a program is held back");
        assert_eq!(says(50, "lamp"), 1);
        assert_eq!(says(51, host::GATE), 0, "the host never is");
    }
}

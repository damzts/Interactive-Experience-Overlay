//! One output, many sources. The mouth is idle or speaking one line; everything else
//! waits in a queue or is dropped, and every line ends in exactly one `done`. It reads
//! no clock: the time comes in with each call.

use pulse_wire::{
    persona::{Done, Kind, Mood, Outcome, Speak},
    twitch::{Origin, Removed},
};
use std::collections::HashMap;

/// The source name of the host's own lines, which skip rate limits.
pub const HOST: &str = "host";

pub(crate) const MAX_CHARS: usize = 200;
const MAX_QUEUED: usize = 16;
const SOURCE_GAP_MS: u64 = 1_000;
const REPEAT_MS: u64 = 60_000;
/// Silence after a voiced line, and the longest a clip may hold the mouth.
const VOICE_TAIL_MS: u64 = 300;
const MAX_CLIP_MS: u64 = 30_000;

/// Never waits in line: it is said into silence or not at all.
fn is_filler(kind: Kind) -> bool {
    matches!(kind, Kind::Thought | Kind::Banter)
}

/// A queued line older than this is no longer worth saying.
fn max_age_ms(kind: Kind) -> u64 {
    match kind {
        Kind::Attention | Kind::Digest => 60_000,
        Kind::Reply => 30_000,
        Kind::Read => 20_000,
        Kind::Thought | Kind::Banter => 0,
    }
}

/// Least time between two accepted lines of one kind.
fn kind_gap_ms(kind: Kind) -> u64 {
    match kind {
        // The lines of a scene follow each other, and `banter` decides how often there is one.
        Kind::Attention | Kind::Banter => 0,
        Kind::Digest => 30_000,
        Kind::Reply => 3_000,
        Kind::Read => 10_000,
        Kind::Thought => 20_000,
    }
}

/// How long a caption stays up: long enough to read it.
pub fn est_ms(text: &str) -> u64 {
    (1_500 + 60 * text.chars().count() as u64).clamp(2_000, 12_000)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub id: String,
    pub text: String,
    pub kind: Kind,
    pub mood: Mood,
    pub source: String,
    /// Who says it, or nobody for the lead.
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
    /// The lead, who says what names nobody.
    persona: String,
    deny: Vec<String>,
    queue: Vec<Queued>,
    playing: Option<Playing>,
    /// Folded text of accepted lines, for the repeat check.
    recent: Vec<(String, u64)>,
    last_kind: HashMap<Kind, u64>,
    last_source: HashMap<String, u64>,
}

fn fold(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

impl Mouth {
    pub fn new(persona: &str, deny: &[String]) -> Self {
        let deny = deny.iter().map(|d| fold(d)).filter(|d| !d.is_empty()).collect();
        Self { persona: persona.into(), deny, ..Default::default() }
    }

    fn speaker(&self, line: &Line) -> String {
        line.persona.as_ref().unwrap_or(&self.persona).clone()
    }

    fn done(&self, line: &Line, why: Option<&str>, spoke: Option<u64>) -> Act {
        let outcome = if why.is_some() { Outcome::Dropped } else { Outcome::Spoken };
        let done = Done { persona: self.speaker(line), line_id: line.id.clone(), outcome, why: why.map(Into::into) };
        Act::Done { done, spoke }
    }

    /// Why this line must not be queued. It is dropped whole, never rewritten.
    fn refusal(&self, line: &Line, now: u64) -> Option<&'static str> {
        let text = fold(&line.text);
        let host = line.source == HOST;
        let soon = |last: Option<&u64>, gap: u64| last.is_some_and(|at| now.saturating_sub(*at) < gap);
        let open = self.playing.iter().map(|p| &p.line).chain(self.queue.iter().map(|q| &q.line));
        if text.is_empty() {
            Some("empty")
        } else if line.text.chars().count() > MAX_CHARS {
            Some("too_long")
        } else if self.deny.iter().any(|d| text.contains(d)) {
            Some("denied")
        } else if open.into_iter().any(|l| fold(&l.text) == text)
            || (!host && self.recent.iter().any(|(t, at)| *t == text && now.saturating_sub(*at) < REPEAT_MS))
        {
            Some("duplicate")
        } else if is_filler(line.kind) && (self.playing.is_some() || !self.queue.is_empty()) {
            Some("busy")
        } else if !host
            && (soon(self.last_kind.get(&line.kind), kind_gap_ms(line.kind))
                || soon(self.last_source.get(&line.source), SOURCE_GAP_MS))
        {
            Some("rate")
        } else {
            None
        }
    }

    /// Makes room for `kind` by evicting the newest line of the lowest kind below it.
    fn evict_below(&mut self, kind: Kind) -> Option<Line> {
        let (i, lowest) = self.queue.iter().enumerate().rev().min_by_key(|(_, q)| q.line.kind)?;
        (lowest.line.kind < kind).then(|| self.queue.remove(i).line)
    }

    pub fn offer(&mut self, line: Line, now: u64) -> Vec<Act> {
        let mut acts = self.tick(now);
        if let Some(why) = self.refusal(&line, now) {
            acts.push(self.done(&line, Some(why), None));
            return acts;
        }
        if self.queue.len() >= MAX_QUEUED {
            match self.evict_below(line.kind) {
                Some(evicted) => acts.push(self.done(&evicted, Some("full"), None)),
                None => {
                    acts.push(self.done(&line, Some("full"), None));
                    return acts;
                }
            }
        }
        self.recent.retain(|(_, at)| now.saturating_sub(*at) < REPEAT_MS);
        self.recent.push((fold(&line.text), now));
        self.last_kind.insert(line.kind, now);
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
            let next = self.queue.iter().enumerate().rev().max_by_key(|(_, q)| q.line.kind).map(|(i, _)| i);
            if let Some(i) = next {
                let line = self.queue.remove(i).line;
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
            p.until = now.saturating_add(duration_ms.min(MAX_CLIP_MS) + VOICE_TAIL_MS);
        }
    }

    /// Drops the lines that wait and are about chat that was removed.
    pub fn forget(&mut self, removed: &Removed) -> Vec<Act> {
        let gone = |q: &mut Queued| q.line.about.as_ref().is_some_and(|from| removed.covers(from));
        let gone: Vec<_> = self.queue.extract_if(.., gone).collect();
        gone.iter().map(|q| self.done(&q.line, Some("removed"), None)).collect()
    }

    /// The host's stop button: the one thing that cuts a line.
    pub fn shush(&mut self) -> Vec<Act> {
        let playing = self.playing.take().map(|p| self.done(&p.line, Some("shush"), p.n));
        let queued: Vec<_> = std::mem::take(&mut self.queue);
        playing.into_iter().chain(queued.iter().map(|q| self.done(&q.line, Some("shush"), None))).collect()
    }
}

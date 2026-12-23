//! When the lines of a huddle are said. They wait for a quiet moment, and whoever else speaks goes
//! first. What a huddle ends in can stand alone, so it is still said after an interruption, and the
//! talk before it is not. It reads no clock.

use pulse_wire::persona::Outcome;
use std::collections::VecDeque;

/// How long nobody must have talked before the first line.
const START_MS: u64 = 3_000;
/// Between two lines.
const PAUSE_MS: u64 = 400;
/// What found no quiet moment by then is not said.
const HOLD_MS: u64 = 5 * 60_000;
/// The mouth takes up an offer at once, or never.
const OFFER_MS: u64 = 2_000;
/// How often the mouth may refuse in a row.
const TRIES: u8 = 3;

/// What there is to say, in order. The last one is what it ends in.
pub(crate) struct Floor<T> {
    lines: VecDeque<T>,
    /// The first line has been said.
    begun: bool,
    stale_at: u64,
    /// The line that the mouth was offered, and when. It leaves `lines` once it is said.
    offered: Option<(String, u64)>,
    refused: u8,
    /// The line being said, whoever's it is.
    saying: Option<String>,
    said_at: Option<u64>,
    host_at: Option<u64>,
    /// A vote is open until then.
    vote_until: u64,
    made: u64,
}

impl<T> Default for Floor<T> {
    fn default() -> Self {
        Self {
            lines: VecDeque::new(),
            begun: false,
            stale_at: 0,
            offered: None,
            refused: 0,
            saying: None,
            said_at: None,
            host_at: None,
            vote_until: 0,
            made: 0,
        }
    }
}

impl<T: Clone> Floor<T> {
    pub fn end(&mut self) {
        self.lines.clear();
        self.offered = None;
        self.begun = false;
        self.refused = 0;
    }

    pub fn busy(&self) -> bool {
        !self.lines.is_empty()
    }

    fn quiet(&self, now: u64, ms: u64) -> bool {
        let long_ago = |at: Option<u64>| at.is_none_or(|at| now.saturating_sub(at) >= ms);
        self.saying.is_none() && long_ago(self.said_at) && long_ago(self.host_at) && now >= self.vote_until
    }

    pub fn begin(&mut self, lines: impl IntoIterator<Item = T>, now: u64) {
        self.end();
        self.lines = lines.into_iter().collect();
        self.stale_at = now.saturating_add(HOLD_MS);
    }

    /// Somebody else speaks, so the talk is over. Its end waits for the next quiet moment.
    fn interrupted(&mut self, now: u64) {
        if self.begun {
            self.lines.drain(..self.lines.len().saturating_sub(1));
            self.begun = false;
            self.stale_at = now.saturating_add(HOLD_MS);
        }
    }

    fn refused(&mut self, now: u64) {
        self.offered = None;
        self.refused += 1;
        self.interrupted(now);
        if self.refused >= TRIES {
            self.end();
        }
    }

    /// The next line and its id, if it may be said now.
    pub fn next(&mut self, now: u64) -> Option<(String, T)> {
        if let Some((id, at)) = &self.offered {
            if self.saying.as_ref() != Some(id) && now.saturating_sub(*at) >= OFFER_MS {
                self.refused(now);
            }
            return None;
        }
        if !self.begun && now >= self.stale_at {
            self.end();
        }
        let line = self.lines.front()?.clone();
        if !self.quiet(now, if self.begun { PAUSE_MS } else { START_MS }) {
            return None;
        }
        self.made += 1;
        let id = format!("huddle-{}", self.made);
        self.offered = Some((id.clone(), now));
        Some((id, line))
    }

    /// The mouth began a line. It comes back if it is one of these.
    pub fn speaking(&mut self, line_id: &str, now: u64) -> Option<T> {
        self.saying = Some(line_id.into());
        if self.offered.as_ref().is_some_and(|(id, _)| id == line_id) {
            self.refused = 0;
            let line = self.lines.pop_front();
            self.begun = self.busy();
            return line;
        }
        self.interrupted(now);
        None
    }

    pub fn finished(&mut self, line_id: &str, outcome: Outcome, now: u64) {
        let was_said = self.saying.take_if(|id| id == line_id).is_some();
        if was_said {
            self.said_at = Some(now);
        }
        if self.offered.as_ref().is_some_and(|(id, _)| id == line_id) {
            match outcome {
                Outcome::Dropped if !was_said => self.refused(now),
                _ => self.offered = None,
            }
        }
    }

    /// The line that is being said goes on.
    pub fn host_spoke(&mut self, now: u64) {
        self.host_at = Some(now);
        self.interrupted(now);
    }

    pub fn vote_opened(&mut self, now: u64, for_ms: u64) {
        self.vote_until = now.saturating_add(for_ms);
        self.interrupted(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_persona::mouth::{self, Act, Mouth};
    use pulse_wire::persona::{Kind, Mood};

    /// The floor and the real mouth, without a hub between them.
    struct Room {
        floor: Floor<&'static str>,
        mouth: Mouth,
        said: Vec<String>,
    }

    impl Room {
        fn new(lines: &[&'static str]) -> Self {
            let mut floor = Floor::default();
            floor.begin(lines.iter().copied(), 0);
            Self { floor, mouth: Mouth::new("main", &["denied".into()]), said: vec![] }
        }

        fn hear(&mut self, acts: Vec<Act>, now: u64) {
            for act in acts {
                match act {
                    Act::Speak(speak) => {
                        self.floor.speaking(&speak.line_id, now);
                        self.said.push(speak.text);
                    }
                    Act::Done { done, .. } => self.floor.finished(&done.line_id, done.outcome, now),
                }
            }
        }

        fn offer(&mut self, id: &str, kind: Kind, text: &str, now: u64) {
            let line = mouth::Line {
                id: id.into(),
                text: text.into(),
                kind,
                mood: Mood::Neutral,
                source: format!("{kind:?}"),
                asked: false,
                persona: None,
                about: None,
            };
            let acts = self.mouth.offer(line, now);
            self.hear(acts, now);
        }

        fn run(&mut self, from: u64, to: u64) {
            for now in (from..to).step_by(100) {
                let acts = self.mouth.tick(now);
                self.hear(acts, now);
                if let Some((id, line)) = self.floor.next(now) {
                    self.offer(&id, Kind::Huddle, line, now);
                }
            }
        }
    }

    #[test]
    fn it_is_said_in_order_and_then_it_is_over() {
        let mut room = Room::new(&["one", "two", "three", "idea"]);
        room.run(0, 20_000);
        assert_eq!(room.said, ["one", "two", "three", "idea"]);
        assert!(!room.floor.busy());
    }

    #[test]
    fn whoever_else_speaks_goes_first_and_only_the_end_comes_after() {
        let mut room = Room::new(&["one", "two", "three", "idea"]);
        room.run(0, 1_000);
        room.offer("reply-1", Kind::Reply, "Vee, hello.", 1_000);
        room.run(1_000, 60_000);
        assert_eq!(room.said, ["one", "Vee, hello.", "idea"]);

        let mut room = Room::new(&["one", "two", "idea"]);
        room.run(0, 1_000);
        // The host talks for ten seconds.
        for now in (1_000..11_000).step_by(100) {
            room.floor.host_spoke(now);
            room.run(now, now + 100);
        }
        assert_eq!(room.said, ["one"]);
        room.run(11_000, 11_000 + START_MS - 200);
        assert_eq!(room.said, ["one"], "it may be a breath");
        room.run(11_000 + START_MS - 200, 30_000);
        assert_eq!(room.said, ["one", "idea"]);
    }

    #[test]
    fn it_never_starts_over_the_host_or_an_open_vote_and_does_not_wait_forever() {
        let mut room = Room::new(&["one", "idea"]);
        room.floor.host_spoke(0);
        room.run(0, START_MS);
        assert!(room.said.is_empty(), "the host has just spoken");

        let mut room = Room::new(&["one", "two", "idea"]);
        room.run(0, 1_000);
        room.floor.vote_opened(1_000, 60_000);
        room.run(1_000, 61_000);
        assert_eq!(room.said, ["one"], "chat is voting");
        room.run(61_000, 70_000);
        assert_eq!(room.said, ["one", "idea"]);

        let mut room = Room::new(&["one", "idea"]);
        room.floor.host_spoke(HOLD_MS - 1_000);
        room.run(HOLD_MS - 1_000, HOLD_MS + 60_000);
        assert!(room.said.is_empty() && !room.floor.busy(), "it is old by now");
    }

    #[test]
    fn a_line_that_the_mouth_never_takes_does_not_block_the_next_huddle() {
        let mut room = Room::new(&["denied", "denied"]);
        room.run(0, 60_000);
        assert!(room.said.is_empty() && !room.floor.busy());
    }
}

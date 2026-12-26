//! Says a line of the phrasebook when it has been quiet for long enough.

use crate::phrasebook::Phrasebook;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{
    cast::{Cast, Who},
    rest::Rests,
};
use pulse_wire::{
    Signal,
    persona::{self, Done, Offer, Speak},
    world::{self, Ask, By},
};
use serde_json::json;
use std::time::Duration;

#[derive(Debug)]
struct Idle {
    gap_ms: u64,
    /// The end of the last line, or of the last attempt. Unset until the first tick.
    quiet_since: Option<u64>,
}

impl Idle {
    pub fn new(gap_ms: u64) -> Self {
        Self { gap_ms, quiet_since: None }
    }

    /// A line is on screen for `est_ms` from now.
    pub fn speaking(&mut self, now: u64, est_ms: u64) {
        self.quiet_since = Some(now.saturating_add(est_ms));
    }

    /// The line was cut, so the quiet starts now.
    pub fn cut(&mut self, now: u64) {
        self.quiet_since = Some(now);
    }

    /// True once per quiet gap. A dropped offer waits a whole gap before the next.
    pub fn due(&mut self, now: u64) -> bool {
        let since = *self.quiet_since.get_or_insert(now);
        let due = self.gap_ms > 0 && now >= since.saturating_add(self.gap_ms);
        if due {
            self.quiet_since = Some(now);
        }
        due
    }
}

/// Offers a line of the phrasebook when it has been quiet for a while.
pub struct IdleNode {
    idle: Idle,
    book: Phrasebook,
    who: Who,
    rests: Rests,
    said: u64,
    /// The last line that brings an effect, until it is said.
    brings: Option<(String, String)>,
}

impl IdleNode {
    pub fn new(gap_ms: u64, book: Phrasebook) -> Self {
        Self { idle: Idle::new(gap_ms), book, who: Who::default(), rests: Rests::default(), said: 0, brings: None }
    }

    pub fn by(mut self, who: Who) -> Self {
        self.who = who;
        self
    }

    /// Whoever talked is passed over for as long as the owner wants.
    pub fn resting(mut self, cast: &Cast) -> Self {
        self.rests = Rests::new(cast);
        self
    }
}

impl Node for IdleNode {
    const WHO: &str = "idle";
    const MAY: Grant =
        Grant { say: &[persona::OFFER_THOUGHT, world::ASK], hear: &[persona::SPEAK, persona::DONE], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(speak) = sig.read::<Speak>().filter(|_| sig.topic == persona::SPEAK) {
            if let Some((_, effect)) = self.brings.take_if(|(line_id, _)| *line_id == speak.line_id) {
                out.say(world::ASK, json!(Ask { effect, by: By::Persona, size: None }));
            }
            self.rests.spoke(&speak, steady_ms());
            self.idle.speaking(steady_ms(), speak.est_ms);
        } else if sig.read::<Done>().is_some_and(|d| d.why.as_deref() == Some("shush")) {
            self.idle.cut(steady_ms());
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        let rested = |id: Option<&str>| self.rests.over(id, now);
        if self.who.any(rested)
            && self.idle.due(now)
            && let Some((persona, said)) =
                self.who.turn_with(|id| if rested(id) { self.book.quiet(id, now) } else { None })
        {
            self.said += 1;
            let line_id = format!("idle-{}", self.said);
            self.brings = said.effect.map(|effect| (line_id.clone(), effect));
            let offer = Offer { line_id, text: said.text, persona, mood: said.mood, about: None };
            out.say(persona::OFFER_THOUGHT, json!(offer));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_only_after_a_quiet_gap() {
        let mut idle = Idle::new(1_000);
        assert!(!idle.due(0), "not on start-up");
        assert!(idle.due(1_000));
        assert!(!idle.due(1_999));
        idle.speaking(1_999, 500);
        assert!(!idle.due(3_000), "the gap follows the end of the line");
        assert!(idle.due(3_499));
        assert!(!Idle::new(0).due(u64::MAX), "zero turns it off");
    }
}

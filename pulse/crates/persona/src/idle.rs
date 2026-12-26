//! Says a line of the phrasebook when the host or a rule asks for one.

use crate::phrasebook::Phrasebook;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{
    cast::{Cast, Who},
    rest::Rests,
};
use pulse_wire::{
    Signal, host,
    persona::{self, Offer, Speak},
    world::{self, Ask, By},
};
use serde_json::json;

pub struct IdleNode {
    book: Phrasebook,
    who: Who,
    rests: Rests,
    said: u64,
    /// The last line that brings an effect, until it is said.
    brings: Option<(String, String)>,
}

impl IdleNode {
    pub fn new(book: Phrasebook) -> Self {
        Self { book, who: Who::default(), rests: Rests::default(), said: 0, brings: None }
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

    /// Whoever's turn it is says a line. Only the host may wake up somebody who rests.
    fn fill(&mut self, host: bool, now: u64, out: &mut Out) {
        let line =
            self.who.turn_with(|id| if host || self.rests.over(id, now) { self.book.quiet(id, now) } else { None });
        let Some((persona, said)) = line else {
            return tracing::info!("nobody has a line for the quiet: they rest, or said theirs not long ago");
        };
        self.said += 1;
        let line_id = format!("idle-{}", self.said);
        self.brings = said.effect.map(|effect| (line_id.clone(), effect));
        let offer = Offer { line_id, text: said.text, persona, mood: said.mood, about: None };
        out.say(persona::OFFER_THOUGHT, json!(offer));
    }
}

impl Node for IdleNode {
    const WHO: &str = "idle";
    const MAY: Grant =
        Grant { say: &[persona::OFFER_THOUGHT, world::ASK], hear: &[persona::SPEAK, host::DO_IDLE], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(speak) = sig.read::<Speak>().filter(|_| sig.topic == persona::SPEAK) {
            if let Some((_, effect)) = self.brings.take_if(|(line_id, _)| *line_id == speak.line_id) {
                out.say(world::ASK, json!(Ask { effect, by: By::Persona, size: None }));
            }
            self.rests.spoke(&speak, steady_ms());
        } else if sig.topic == host::DO_IDLE {
            self.fill(sig.from == host::GATE, steady_ms(), out);
        }
    }
}

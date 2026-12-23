//! What is in the world, and for how long: the line, the pole and a bird for each message. The page
//! draws them. It is given only that a message happened, never who wrote it or what.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal,
    stage::{self, Area, BirdProps},
    twitch,
};
use serde_json::json;
use std::time::Duration;

/// More would hide the line.
const BIRDS: usize = 12;
const SITS_MS: u64 = 45_000;
/// A burst of chat is a flutter, not a strobe.
const MIN_GAP_MS: u64 = 200;

/// The birds on the line. Each slot is the id of one, with the time at which it leaves.
#[derive(Default)]
struct Flock {
    until: [u64; BIRDS],
    messages: u64,
    last: Option<u64>,
}

impl Flock {
    /// The slot of the bird for a message. It comes to a free one. If there is none, the one that has
    /// sat longest hops and stays, so that no message goes unseen.
    fn message(&mut self, now: u64) -> Option<(usize, BirdProps)> {
        if self.last.is_some_and(|at| now.saturating_sub(at) < MIN_GAP_MS) {
            return None;
        }
        self.last = Some(now);
        self.messages += 1;
        let slot = (0..BIRDS).min_by_key(|slot| self.until[*slot])?;
        self.until[slot] = now + SITS_MS;
        Some((slot, BirdProps { on: "line".into(), message: self.messages }))
    }
}

#[derive(Default)]
pub struct WorldKeeper {
    built: bool,
    flock: Flock,
}

impl Node for WorldKeeper {
    // Not `world`, which is the name of every page.
    const WHO: &str = "world-keeper";
    const MAY: Grant = Grant { say: &[stage::PUT], peek: &[twitch::CHAT], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn on_signal(&mut self, _sig: &Signal, out: &mut Out) {
        if let Some((slot, props)) = self.flock.message(steady_ms()) {
            let id = format!("bird-{slot}");
            out.say(
                stage::PUT,
                json!({"id": id, "kind": "bird", "area": Area::Sky, "props": props, "z": 1, "ttl_ms": SITS_MS}),
            );
        }
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        if !std::mem::replace(&mut self.built, true) {
            out.say(stage::PUT, json!({"id": "line", "kind": "line", "area": Area::Sky}));
            out.say(stage::PUT, json!({"id": "pole", "kind": "pole", "area": Area::Sky}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use std::collections::BTreeSet;

    #[test]
    fn each_message_moves_a_bird_and_there_are_never_too_many() {
        let mut flock = Flock::default();
        let slots: Vec<usize> = (0..40).map(|i| flock.message(i * 1_000).unwrap().0).collect();
        assert_eq!(slots[..BIRDS].iter().collect::<BTreeSet<_>>().len(), BIRDS, "one each while there is room");
        assert_eq!(slots[BIRDS..2 * BIRDS], slots[..BIRDS], "then the one that sat longest");
        let (again, props) = flock.message(40_000).unwrap();
        assert_eq!(props.message, 41, "never the same twice, so the page sees that it hops");
        assert_eq!(again, slots[40 % BIRDS]);
    }

    #[test]
    fn a_burst_is_spaced_out() {
        let mut flock = Flock::default();
        assert!(flock.message(0).is_some());
        assert!(flock.message(MIN_GAP_MS - 1).is_none());
        assert!(flock.message(MIN_GAP_MS).is_some());
    }

    #[test]
    fn the_line_and_the_pole_are_put_once() {
        let (mut keeper, mut out) = (WorldKeeper::default(), Out::new(None));
        keeper.on_tick(0, &mut out);
        keeper.on_tick(1_000, &mut out);
        let ids: Vec<Value> = out.drain().into_iter().map(|(_, body, _)| body["id"].clone()).collect();
        assert_eq!(ids, ["line", "pole"]);
    }
}

//! What is in the world, and for how long: the line, the pole, a bird for each message, a flock for a raid, and the effects
//! that others ask for. The page draws them. It is given only that a message happened, never who
//! wrote it or what. Another node may say that the bird of a message belongs somewhere else.

use pulse_core::effects::Effect;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal,
    stage::{self, Area, BirdProps, EffectProps},
    twitch,
    world::{self, Ask, By, Perch},
};
use serde_json::json;
use std::{collections::HashMap, time::Duration};

/// More would hide the line.
const BIRDS: usize = 12;
/// The birds of a raid, besides those. More would say nothing more.
const FLOCK: u32 = 24;
const SITS_MS: u64 = 45_000;
/// A burst of chat is a flutter, not a strobe.
const MIN_GAP_MS: u64 = 200;

/// The birds on the line. Each slot is the id of one, with the time at which it leaves.
#[derive(Default)]
struct Flock {
    until: [u64; BIRDS],
    /// The `n` of the message that each stands for.
    of: [u64; BIRDS],
    messages: u64,
    last: Option<u64>,
}

impl Flock {
    /// The slot of the bird for a message. It comes to a free one. If there is none, the one that has
    /// sat longest hops and stays, so that no message goes unseen.
    fn message(&mut self, n: u64, now: u64) -> Option<(usize, BirdProps)> {
        if self.last.is_some_and(|at| now.saturating_sub(at) < MIN_GAP_MS) {
            return None;
        }
        self.last = Some(now);
        self.messages += 1;
        let slot = (0..BIRDS).min_by_key(|slot| self.until[*slot])?;
        self.until[slot] = now + SITS_MS;
        self.of[slot] = n;
        Some((slot, BirdProps { on: "line".into(), message: self.messages, turn: None }))
    }

    /// The birds of a raid. Those of the one before, if they are still there, hop for this one.
    fn raid(&mut self, birds: u32) -> impl Iterator<Item = (u32, BirdProps)> {
        self.messages += 1;
        let message = self.messages;
        (0..birds.min(FLOCK)).map(move |i| (i, BirdProps { on: "line".into(), message, turn: Some(i) }))
    }

    /// The bird of this message, if it has one and that is still there.
    fn bird(&self, n: u64, now: u64) -> Option<usize> {
        (0..BIRDS).find(|slot| self.of[*slot] == n && now < self.until[*slot])
    }
}

/// What happens now, and what may happen again.
struct Effects {
    list: Vec<Effect>,
    /// The last long one, when it ends, and who brought it.
    long: Option<(String, u64, By)>,
    /// When each one that was on may come again, by name.
    rested_at: HashMap<String, u64>,
    /// From the end of what one viewer brought until any viewer may bring something again.
    viewers_rest_ms: u64,
    viewers_at: u64,
}

impl Effects {
    /// The effect, if it happens now, and the name of the one that ends for it. If not, it is dropped,
    /// for a reason that quotes nobody: one that came later would seem to have no cause. What chat chose
    /// always happens, because everybody was told so. Anybody else ends what a viewer brought.
    fn ask(&mut self, ask: &Ask, now: u64) -> Result<(&Effect, Option<String>), &'static str> {
        let effect = self.list.iter().find(|effect| effect.name == ask.effect);
        let effect = effect.ok_or("it is not in world/effects.toml, or [world] turns it off")?;
        if !effect.by.contains(&ask.by) {
            return Err("whoever asked may not bring it");
        }
        let chosen = ask.by == By::Vote;
        let viewer = ask.by == By::Viewer;
        if viewer && now < self.viewers_at {
            return Err("a viewer brought one a moment ago");
        }
        let on = self.long.as_ref().filter(|(_, until, _)| effect.is_long() && now < *until);
        if on.is_some_and(|(.., by)| viewer || *by != By::Viewer) && !chosen {
            return Err("another long effect is still on");
        }
        if !chosen && self.rested_at.get(&effect.name).is_some_and(|at| now < *at) {
            return Err("it is on, or was a moment ago");
        }
        let ended = on.map(|(name, ..)| name.clone()).filter(|name| *name != effect.name);
        if let Some(ended) = &ended {
            let rest = self.list.iter().find(|effect| effect.name == *ended).map_or(0, |effect| effect.rest_seconds);
            self.rested_at.insert(ended.clone(), now + rest * 1_000);
        }
        let end = now + effect.seconds * 1_000;
        if effect.is_long() {
            self.long = Some((effect.name.clone(), end, ask.by));
        }
        if viewer {
            self.viewers_at = end + self.viewers_rest_ms;
        }
        self.rested_at.insert(effect.name.clone(), end + effect.rest_seconds * 1_000);
        Ok((effect, ended))
    }
}

pub struct WorldKeeper {
    built: bool,
    flock: Flock,
    effects: Effects,
}

impl WorldKeeper {
    /// `effects` are those that may happen, each with who may bring it.
    pub fn new(effects: Vec<Effect>) -> Self {
        let (long, rested_at) = (None, HashMap::new());
        let effects = Effects { list: effects, long, rested_at, viewers_rest_ms: 0, viewers_at: 0 };
        Self { built: false, flock: Flock::default(), effects }
    }

    /// How long all viewers wait together after the end of what one of them brought.
    pub fn viewers_rest(mut self, seconds: u64) -> Self {
        self.effects.viewers_rest_ms = seconds.saturating_mul(1_000);
        self
    }

    fn bring(&mut self, ask: &Ask, now: u64, out: &mut Out) {
        match self.effects.ask(ask, now) {
            Ok((effect, ended)) => {
                if let Some(ended) = ended {
                    out.say(stage::REMOVE, json!({"id": format!("effect-{ended}")}));
                }
                let props = EffectProps { effect: effect.name.clone() };
                let (id, ttl_ms) = (format!("effect-{}", effect.name), effect.seconds * 1_000);
                // Behind the line.
                out.say(
                    stage::PUT,
                    json!({"id": id, "kind": "effect", "area": Area::Sky, "props": props, "z": -1, "ttl_ms": ttl_ms}),
                );
            }
            // Chat can ask all day, and a refusal is what should happen then.
            Err(why) if ask.by == By::Viewer => tracing::debug!("a viewer's effect does not happen: {why}"),
            Err(why) => tracing::warn!(by = ?ask.by, "an effect does not happen: {why}"),
        }
    }
}

impl Node for WorldKeeper {
    // Not `world`, which is the name of every page.
    const WHO: &str = "world-keeper";
    const MAY: Grant = Grant {
        say: &[stage::PUT, stage::REMOVE],
        hear: &[world::ASK, world::PERCH, world::FLOCK],
        peek: &[twitch::CHAT],
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == world::ASK {
            if let Ok(ask) = serde_json::from_value(sig.body.clone()) {
                self.bring(&ask, steady_ms(), out);
            }
        } else if sig.topic == world::PERCH {
            let bird = sig.re.and_then(|n| self.flock.bird(n, steady_ms()));
            if let (Some(slot), Ok(perch)) = (bird, serde_json::from_value::<Perch>(sig.body.clone())) {
                let id = format!("bird-{slot}");
                out.say(stage::PUT, json!({"id": id, "kind": "bird", "props": {"on": perch.on}}));
            }
        } else if sig.topic == world::FLOCK {
            let birds = serde_json::from_value(sig.body.clone()).map_or(0, |flock: world::Flock| flock.birds);
            for (i, props) in self.flock.raid(birds) {
                let id = format!("raid-{i}");
                out.say(
                    stage::PUT,
                    json!({"id": id, "kind": "bird", "area": Area::Sky, "props": props, "z": 1, "ttl_ms": SITS_MS}),
                );
            }
        } else if let Some((slot, props)) = self.flock.message(sig.n, steady_ms()) {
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
        let slots: Vec<usize> = (0..40).map(|i| flock.message(i, i * 1_000).unwrap().0).collect();
        assert_eq!(slots[..BIRDS].iter().collect::<BTreeSet<_>>().len(), BIRDS, "one each while there is room");
        assert_eq!(slots[BIRDS..2 * BIRDS], slots[..BIRDS], "then the one that sat longest");
        let (again, props) = flock.message(40, 40_000).unwrap();
        assert_eq!(props.message, 41, "never the same twice, so the page sees that it hops");
        assert_eq!(again, slots[40 % BIRDS]);
    }

    #[test]
    fn a_burst_is_spaced_out() {
        let mut flock = Flock::default();
        assert!(flock.message(1, 0).is_some());
        assert!(flock.message(2, MIN_GAP_MS - 1).is_none());
        assert!(flock.message(3, MIN_GAP_MS).is_some());
    }

    #[test]
    fn the_bird_of_a_message_goes_where_that_message_belongs() {
        let mut keeper = WorldKeeper::new(vec![]);
        let mut hear = |topic: &str, n: u64, re: Option<u64>, body: Value| {
            let sig = Signal { n, at: 0, topic: topic.into(), from: "x".into(), re, root: n, depth: 0, body };
            let mut out = Out::new(Some(n));
            keeper.on_signal(&sig, &mut out);
            out.drain().into_iter().map(|(_, body, _)| body).collect::<Vec<_>>()
        };
        let landed = hear(twitch::CHAT, 7, None, Value::Null);
        assert_eq!(landed[0]["props"]["on"], "line");
        let moved = hear(world::PERCH, 8, Some(7), json!({"on": "vote-2"}));
        assert_eq!((&moved[0]["id"], &moved[0]["props"]), (&landed[0]["id"], &json!({"on": "vote-2"})));
        assert!(moved[0].get("ttl_ms").is_none(), "it stays no longer than it would have");
        assert!(hear(world::PERCH, 9, Some(5), json!({"on": "vote-2"})).is_empty(), "that one has no bird");
    }

    #[test]
    fn a_raid_brings_a_bird_for_each_of_them_and_never_too_many() {
        let raid = |keeper: &mut WorldKeeper, birds: u32| {
            let (topic, body) = (world::FLOCK.into(), json!({"birds": birds}));
            let mut out = Out::new(Some(1));
            keeper.on_signal(
                &Signal { n: 1, at: 0, topic, from: "x".into(), re: None, root: 1, depth: 0, body },
                &mut out,
            );
            out.drain().into_iter().map(|(_, body, _)| body).collect::<Vec<_>>()
        };
        let mut keeper = WorldKeeper::new(vec![]);
        let few = raid(&mut keeper, 3);
        assert_eq!(few.iter().map(|bird| bird["id"].clone()).collect::<Vec<_>>(), ["raid-0", "raid-1", "raid-2"]);
        assert_eq!(few[2]["props"], json!({"on": "line", "message": 1, "turn": 2}));
        let many = raid(&mut keeper, 5_000);
        assert_eq!((many.len(), &many[0]["props"]["message"]), (24, &json!(2)));
        assert!(raid(&mut keeper, 0).is_empty());
    }

    /// Two long ones and a short one. Only a vote brings the short one.
    fn effects() -> Effects {
        let words = json!({"called": "x", "say": []});
        let effect = |name: &str, seconds: u64, by: &[&str]| json!({"name": name, "english": words, "spanish": words, "seconds": seconds, "rest_seconds": 10, "by": by});
        let all = ["vote", "host", "viewer"];
        let list = json!([effect("rain", 60, &all), effect("wind", 60, &all), effect("flash", 5, &["vote"])]);
        WorldKeeper::new(serde_json::from_value(list).unwrap()).viewers_rest(120).effects
    }

    fn happens(effects: &mut Effects, effect: &str, by: By, now: u64) -> bool {
        effects.ask(&Ask { effect: effect.into(), by }, now).is_ok()
    }

    #[test]
    fn one_long_effect_at_a_time_and_a_short_one_may_pass_over_it() {
        let mut world = effects();
        assert!(happens(&mut world, "rain", By::Host, 0));
        assert!(!happens(&mut world, "wind", By::Host, 59_999), "it is dropped");
        assert!(happens(&mut world, "flash", By::Vote, 1_000));
        assert!(happens(&mut world, "wind", By::Host, 60_000), "nothing of the one before waits");
    }

    #[test]
    fn an_effect_rests_before_it_comes_again() {
        let mut world = effects();
        assert!(happens(&mut world, "rain", By::Host, 0));
        assert!(!happens(&mut world, "rain", By::Host, 69_999), "60 seconds on, and 10 of rest");
        assert!(happens(&mut world, "rain", By::Host, 70_000));
    }

    #[test]
    fn what_chat_chose_always_happens_and_ends_the_one_that_is_on() {
        let (mut keeper, mut out) = (WorldKeeper { effects: effects(), ..WorldKeeper::new(vec![]) }, Out::new(None));
        let mut ask = |effect: &str, by, now| {
            keeper.bring(&Ask { effect: effect.into(), by }, now, &mut out);
            let said =
                out.drain().into_iter().map(|(topic, body, _)| format!("{topic} {}", body["id"].as_str().unwrap()));
            said.collect::<Vec<_>>()
        };
        assert_eq!(ask("rain", By::Host, 0), ["stage.put effect-rain"]);
        assert_eq!(ask("wind", By::Vote, 1_000), ["stage.remove effect-rain", "stage.put effect-wind"]);
        assert_eq!(ask("wind", By::Vote, 2_000), ["stage.put effect-wind"], "it starts its time again");
        assert!(ask("rain", By::Host, 61_999).is_empty(), "for its whole time");
        assert_eq!(ask("rain", By::Host, 62_000), ["stage.put effect-rain"], "rest counts from when it ended");
    }

    #[test]
    fn viewers_share_one_rest_and_the_host_ends_what_they_brought() {
        let mut world = effects();
        assert!(!happens(&mut world, "flash", By::Viewer, 0), "it is not open to them");
        assert!(happens(&mut world, "rain", By::Viewer, 0), "what was refused does not count");
        assert!(!happens(&mut world, "wind", By::Viewer, 179_999), "60 seconds on, and 120 for all of them");
        assert!(happens(&mut world, "wind", By::Viewer, 180_000));
        assert!(happens(&mut world, "rain", By::Host, 181_000));
        assert!(!happens(&mut world, "wind", By::Viewer, 200_000), "they end nothing of the host");
        let mut world = effects();
        assert!(happens(&mut world, "rain", By::Host, 0));
        assert!(!happens(&mut world, "wind", By::Viewer, 1_000));
        assert!(happens(&mut world, "wind", By::Viewer, 60_000), "the rest is only for what viewers bring");
    }

    #[test]
    fn only_what_is_known_happens_and_only_for_those_who_may() {
        let mut world = effects();
        assert!(!happens(&mut world, "meteor", By::Vote, 0));
        assert!(!happens(&mut world, "flash", By::Host, 0));
        assert!(happens(&mut world, "flash", By::Vote, 0), "what was refused does not count");
    }

    #[test]
    fn an_effect_is_a_prop_that_ends_by_itself() {
        let (mut keeper, mut out) = (WorldKeeper { effects: effects(), ..WorldKeeper::new(vec![]) }, Out::new(None));
        keeper.bring(&Ask { effect: "rain".into(), by: By::Vote }, 0, &mut out);
        let (topic, body, _) = out.drain().remove(0);
        assert_eq!((topic.as_str(), &body["kind"], &body["ttl_ms"]), (stage::PUT, &json!("effect"), &json!(60_000)));
        assert_eq!(body["props"], json!({"effect": "rain"}));
    }

    #[test]
    fn the_line_and_the_pole_are_put_once() {
        let (mut keeper, mut out) = (WorldKeeper::new(vec![]), Out::new(None));
        keeper.on_tick(0, &mut out);
        keeper.on_tick(1_000, &mut out);
        let ids: Vec<Value> = out.drain().into_iter().map(|(_, body, _)| body["id"].clone()).collect();
        assert_eq!(ids, ["line", "pole"]);
    }
}

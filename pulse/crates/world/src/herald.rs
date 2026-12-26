//! Asks for the effects of what happens on Twitch. Which event brings which effect is in
//! `world/effects.toml` and `[effects.<name>]`, and `world-keeper` decides whether it happens.
//! It also puts a raid on the stage, by its size alone.

use pulse_link::{Grant, Node, Out};
use pulse_settings::{effects::Effect, system};
use pulse_wire::{
    Signal,
    stage::{self, RaidProps},
    twitch::{self, Event, Happening},
    world::{self, Ask},
};
use serde_json::json;

/// How long the raiders are new.
fn raid_ms() -> u64 {
    system::get().world.raid_seconds * 1_000
}

pub struct Herald {
    effects: Vec<Effect>,
}

impl Herald {
    /// `effects` are those that may happen, each with who may bring it.
    pub fn new(effects: Vec<Effect>) -> Self {
        Self { effects }
    }
}

impl Node for Herald {
    const WHO: &str = "herald";
    const MAY: Grant = Grant { say: &[world::ASK, stage::PUT], hear: &[twitch::EVENT], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let Some(event) = sig.read::<Event>() else { return };
        if let Happening::Raid { viewers, .. } = event.what {
            // A new id for each raid, because the next one may be as big.
            let (id, props) = (format!("raid-{}", sig.n), RaidProps { viewers });
            out.say(stage::PUT, json!({"id": id, "kind": "raid", "props": props, "ttl_ms": raid_ms()}));
        }
        let (alert, size) = event.what.alert();
        let by = alert.into();
        // `least` does not hold back followers, so a crowd of them has no size there. On screen it is as big as it is.
        let count = if let Happening::Follows { count } = event.what { count } else { size.unwrap_or(1) };
        for effect in self.effects.iter().filter(|effect| effect.by.contains(&by) && effect.is_for(size)) {
            out.say(world::ASK, json!(Ask { effect: effect.name.clone(), by, size: Some(count) }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::{config::Config, effects};
    use pulse_wire::twitch::User;
    use serde_json::Value;

    fn asks(effects: &[Effect], what: Happening) -> Vec<Value> {
        let body = json!(Event { id: "e".into(), room: "r".into(), at: 0, what });
        let sig =
            Signal { n: 1, at: 0, topic: twitch::EVENT.into(), from: "x".into(), re: None, root: 1, depth: 0, body };
        let mut out = Out::new(Some(1));
        Herald::new(effects.to_vec()).on_signal(&sig, &mut out);
        out.drain().into_iter().filter(|(topic, ..)| topic == world::ASK).map(|(_, body, _)| body).collect()
    }

    fn vee() -> User {
        User { user_id: "7".into(), login: "vee".into(), display: "Vee".into() }
    }

    #[test]
    fn everything_that_happens_on_twitch_brings_something_with_its_size_and_no_name() {
        for (what, by, count) in [
            (Happening::Follow { who: vee() }, "follow", 1),
            (Happening::Follows { count: 40 }, "follow", 40),
            (Happening::Sub { who: vee() }, "sub", 1),
            (Happening::Resub { who: vee(), months: 1 }, "sub", 1),
            (Happening::Resub { who: vee(), months: 9 }, "resub", 9),
            (Happening::Gift { from: Some(vee()), to: vee() }, "gift", 1),
            (Happening::GiftBomb { from: None, count: 1 }, "gift", 1),
            (Happening::GiftBomb { from: None, count: 20 }, "gifts", 20),
            (Happening::Raid { from: vee(), viewers: 42 }, "raid", 42),
        ] {
            let said = asks(effects::all(), what.clone());
            assert!(!said.is_empty(), "nothing for {by}");
            for ask in said {
                assert_eq!(ask, json!({"effect": ask["effect"], "by": by, "size": count}));
            }
            let (alert, size) = what.alert();
            assert_eq!(size.is_some(), world::By::from(alert).has_size(), "{by}");
        }
    }

    #[test]
    fn a_raid_is_on_stage_with_its_size_and_nothing_says_whose_it_is() {
        let what = Happening::Raid { from: vee(), viewers: 42 };
        let body = json!(Event { id: "e".into(), room: "r".into(), at: 0, what });
        let sig =
            Signal { n: 1, at: 0, topic: twitch::EVENT.into(), from: "x".into(), re: None, root: 1, depth: 0, body };
        let mut out = Out::new(Some(1));
        Herald::new(vec![]).on_signal(&sig, &mut out);
        let raid = json!({"id": "raid-1", "kind": "raid", "props": {"viewers": 42}, "ttl_ms": raid_ms()});
        assert_eq!(out.drain(), [(stage::PUT.to_string(), raid, Some(1))]);
    }

    #[test]
    fn the_owner_decides_which_event_brings_which_effect() {
        let config = Config::read("[chat]", Some("[effects.rain]\nby = ['raid']\n[effects.fireworks]\nby = ['host']"));
        let raid = Happening::Raid { from: vee(), viewers: 42 };
        assert_eq!(asks(&config.unwrap().effects(), raid), [json!({"effect": "rain", "by": "raid", "size": 42})]);
    }

    #[test]
    fn a_small_event_brings_nothing_if_the_owner_says_so_and_one_without_a_size_always_does() {
        let config = Config::read("[chat]", Some("[effects.fireworks]\nleast = 5\n[effects.lanterns]\nleast = 5"));
        let effects = config.unwrap().effects();
        let brings = |what: Happening| !asks(&effects, what).is_empty();
        for (size, does) in [(1, false), (4, false), (5, true), (300, true)] {
            assert_eq!(brings(Happening::Raid { from: vee(), viewers: size }), does, "a raid of {size}");
            assert_eq!(brings(Happening::Resub { who: vee(), months: size.max(2) }), does, "{size} months");
            assert_eq!(brings(Happening::GiftBomb { from: None, count: size.max(2) }), does, "{size} gifts");
        }
        assert!(brings(Happening::Sub { who: vee() }) && brings(Happening::GiftBomb { from: None, count: 1 }));
    }
}

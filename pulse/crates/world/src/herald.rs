//! Asks for the effects of what happens on Twitch. Which event brings which effect is in
//! `world/effects.toml` and `[world.effects.<name>]`, and `world-keeper` decides whether it happens.

use pulse_core::effects::Effect;
use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal,
    twitch::{self, Event, Happening},
    world::{self, Ask, By},
};
use serde_json::json;

/// What it is as a trigger, without who did it. A first month and a single gift are named as
/// in `[events]`.
fn trigger(what: &Happening) -> By {
    match what {
        Happening::Follow { .. } | Happening::Follows { .. } => By::Follow,
        Happening::Resub { months, .. } if *months > 1 => By::Resub,
        Happening::Sub { .. } | Happening::Resub { .. } => By::Sub,
        Happening::Gift { .. } | Happening::GiftBomb { count: 1, .. } => By::Gift,
        Happening::GiftBomb { .. } => By::Gifts,
        Happening::Raid { .. } => By::Raid,
    }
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
    const MAY: Grant = Grant { say: &[world::ASK], hear: &[twitch::EVENT], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let Ok(event) = serde_json::from_value::<Event>(sig.body.clone()) else { return };
        let by = trigger(&event.what);
        for effect in self.effects.iter().filter(|effect| effect.by.contains(&by)) {
            out.say(world::ASK, json!(Ask { effect: effect.name.clone(), by }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_core::{config::Config, effects};
    use pulse_wire::twitch::User;
    use serde_json::Value;

    fn asks(effects: &[Effect], what: Happening) -> Vec<Value> {
        let body = json!(Event { id: "e".into(), room: "r".into(), at: 0, what });
        let sig =
            Signal { n: 1, at: 0, topic: twitch::EVENT.into(), from: "x".into(), re: None, root: 1, depth: 0, body };
        let mut out = Out::new(Some(1));
        Herald::new(effects.to_vec()).on_signal(&sig, &mut out);
        out.drain().into_iter().map(|(_, body, _)| body).collect()
    }

    fn vee() -> User {
        User { user_id: "7".into(), login: "vee".into(), display: "Vee".into() }
    }

    #[test]
    fn everything_that_happens_on_twitch_brings_something_and_no_name_goes_with_it() {
        for (what, by) in [
            (Happening::Follow { who: vee() }, "follow"),
            (Happening::Follows { count: 40 }, "follow"),
            (Happening::Sub { who: vee() }, "sub"),
            (Happening::Resub { who: vee(), months: 1 }, "sub"),
            (Happening::Resub { who: vee(), months: 9 }, "resub"),
            (Happening::Gift { from: Some(vee()), to: vee() }, "gift"),
            (Happening::GiftBomb { from: None, count: 1 }, "gift"),
            (Happening::GiftBomb { from: None, count: 20 }, "gifts"),
            (Happening::Raid { from: vee(), viewers: 42 }, "raid"),
        ] {
            let said = asks(effects::all(), what);
            assert!(!said.is_empty(), "nothing for {by}");
            for ask in said {
                assert_eq!(ask, json!({"effect": ask["effect"], "by": by}));
            }
        }
    }

    #[test]
    fn the_owner_decides_which_event_brings_which_effect() {
        let config = Config::parse("[world.effects.rain]\nby = ['raid']\n[world.effects.fireworks]\nby = ['host']");
        let raid = Happening::Raid { from: vee(), viewers: 42 };
        assert_eq!(asks(&config.unwrap().effects(), raid), [json!({"effect": "rain", "by": "raid"})]);
    }
}

//! Keeps what is true of the world, and for how long: how lively chat is, and the effects that others ask for. It is given only that a
//! message happened, never who wrote it or what.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{effects::Effect, system};
use pulse_wire::{
    Signal,
    stage::{self, CrowdProps, EffectProps},
    twitch,
    world::{self, Ask, By},
};
use serde_json::json;
use std::{collections::HashMap, time::Duration};

/// A burst of chat is told as a few steps, so that it is no strobe on screen.
const MIN_GAP_MS: u64 = 200;

/// How many messages came, and how many of them the stage knows of.
#[derive(Default)]
struct Messages {
    count: u64,
    told: Option<u64>,
    told_at: u64,
}

impl Messages {
    /// The count, if the stage does not know it yet and the last one is not from a moment ago.
    fn news(&mut self, now: u64) -> Option<CrowdProps> {
        if self.told == Some(self.count) || self.told.is_some() && now.saturating_sub(self.told_at) < MIN_GAP_MS {
            return None;
        }
        (self.told, self.told_at) = (Some(self.count), now);
        Some(CrowdProps { messages: self.count })
    }
}

/// A short effect that is on, and all that brought it.
struct Short {
    since: u64,
    until: u64,
    size: Option<u32>,
    /// Who brought it first.
    by: By,
}

/// An effect that happens now, or goes on.
struct Happens<'a> {
    effect: &'a Effect,
    size: Option<u32>,
    /// From now until its end.
    ms: u64,
    /// The name of the one that ends for it.
    ended: Option<String>,
}

/// What happens now, and what may happen again.
struct Effects {
    list: Vec<Effect>,
    /// The last long one, when it ends, and who brought it.
    long: Option<(String, u64, By)>,
    /// The last of each short one, by name.
    short: HashMap<String, Short>,
    /// How long new causes can keep a short one on, from its beginning. No short one lasts longer by itself.
    most_ms: u64,
    /// When each one that was on may come again, by name.
    rested_at: HashMap<String, u64>,
    /// From the end of what one viewer brought until any viewer may bring something again.
    viewers_rest_ms: u64,
    viewers_at: u64,
}

impl Effects {
    /// The effect, if it happens now. If not, it is dropped, for a reason that quotes nobody: one that came
    /// later would seem to have no cause. A short one that is on takes a new cause in, and only a viewer adds
    /// nothing. What chat chose always happens, because everybody was told so. Anybody else ends the long one
    /// that a viewer brought.
    fn ask(&mut self, ask: &Ask, now: u64) -> Result<Happens<'_>, &'static str> {
        let effect = self.list.iter().find(|effect| effect.name == ask.effect);
        let effect = effect.ok_or("it is not in world/effects.toml, or world.toml turns it off")?;
        if !effect.by.contains(&ask.by) {
            return Err("whoever asked may not bring it");
        }
        let chosen = ask.by == By::Vote;
        let viewer = ask.by == By::Viewer;
        if viewer && now < self.viewers_at {
            return Err("a viewer brought one a moment ago");
        }
        let (time, rest) = (effect.seconds * 1_000, effect.rest_seconds * 1_000);
        if let Some(on) = self.short.get_mut(&effect.name).filter(|on| now < on.until && !viewer) {
            let most = if chosen { u64::MAX } else { on.since + self.most_ms };
            on.until = on.until.max(most.min(now + time));
            on.size = Some(on.size.unwrap_or(1).saturating_add(ask.size.unwrap_or(1)));
            if on.by == By::Viewer {
                self.viewers_at = on.until + self.viewers_rest_ms;
            }
            self.rested_at.insert(effect.name.clone(), on.until + rest);
            return Ok(Happens { effect, size: on.size, ms: on.until - now, ended: None });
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
            let its_rest =
                self.list.iter().find(|effect| effect.name == *ended).map_or(0, |effect| effect.rest_seconds);
            self.rested_at.insert(ended.clone(), now + its_rest * 1_000);
        }
        let end = now + time;
        if effect.is_long() {
            self.long = Some((effect.name.clone(), end, ask.by));
        } else {
            let short = Short { since: now, until: end, size: ask.size, by: ask.by };
            self.short.insert(effect.name.clone(), short);
        }
        if viewer {
            self.viewers_at = end + self.viewers_rest_ms;
        }
        self.rested_at.insert(effect.name.clone(), end + rest);
        Ok(Happens { effect, size: ask.size, ms: time, ended })
    }
}

pub struct WorldKeeper {
    messages: Messages,
    effects: Effects,
}

impl WorldKeeper {
    /// `effects` are those that may happen, each with who may bring it.
    pub fn new(effects: Vec<Effect>) -> Self {
        let effects = Effects {
            list: effects,
            long: None,
            short: HashMap::new(),
            most_ms: system::get().world.effect_most_seconds * 1_000,
            rested_at: HashMap::new(),
            viewers_rest_ms: 0,
            viewers_at: 0,
        };
        Self { messages: Messages::default(), effects }
    }

    /// How long all viewers wait together after the end of what one of them brought.
    pub fn viewers_rest(mut self, seconds: u64) -> Self {
        self.effects.viewers_rest_ms = seconds.saturating_mul(1_000);
        self
    }

    fn bring(&mut self, ask: &Ask, now: u64, out: &mut Out) {
        match self.effects.ask(ask, now) {
            Ok(Happens { effect, size, ms, ended }) => {
                if let Some(ended) = ended {
                    out.say(stage::REMOVE, json!({"id": format!("effect-{ended}")}));
                }
                let props = EffectProps { effect: effect.name.clone(), size };
                let id = format!("effect-{}", effect.name);
                out.say(stage::PUT, json!({"id": id, "kind": "effect", "props": props, "ttl_ms": ms}));
            }
            // Chat can ask all day, and a refusal is what should happen then.
            Err(why) if ask.by == By::Viewer => tracing::debug!("a viewer's effect does not happen: {why}"),
            Err(why) => tracing::warn!(by = ?ask.by, "an effect does not happen: {why}"),
        }
    }

    fn tell(&mut self, now: u64, out: &mut Out) {
        if let Some(props) = self.messages.news(now) {
            out.say(stage::PUT, json!({"id": "crowd", "kind": "crowd", "props": props}));
        }
    }
}

impl Node for WorldKeeper {
    // Not `world`, which is the name of every page.
    const WHO: &str = "world-keeper";
    const MAY: Grant =
        Grant { say: &[stage::PUT, stage::REMOVE], hear: &[world::ASK], peek: &[twitch::CHAT], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == world::ASK {
            if let Some(ask) = sig.read::<Ask>() {
                self.bring(&ask.said_by(&sig.from), steady_ms(), out);
            }
        } else {
            self.messages.count += 1;
            self.tell(steady_ms(), out);
        }
    }

    /// The first time, it says that there is a world at all.
    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.tell(now, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_message_counts_and_a_burst_is_told_in_a_few_steps() {
        let mut keeper = WorldKeeper::new(vec![]);
        let mut said = |came: u64, now: u64| {
            let mut out = Out::new(None);
            keeper.messages.count += came;
            keeper.on_tick(now, &mut out);
            out.drain().into_iter().map(|(_, body, _)| body["props"]["messages"].clone()).collect::<Vec<_>>()
        };
        assert_eq!(said(0, 0), [json!(0)], "a world without a message is one too");
        assert!(said(0, 1_000).is_empty(), "nothing is new");
        assert_eq!(said(1, 1_000), [json!(1)]);
        assert!(said(5, 1_000 + MIN_GAP_MS - 1).is_empty());
        assert_eq!(said(0, 1_000 + MIN_GAP_MS), [json!(6)], "none is lost");
    }

    #[test]
    fn a_message_is_told_when_it_comes_and_nothing_about_it_is() {
        let (mut keeper, mut out) = (WorldKeeper::new(vec![]), Out::new(Some(1)));
        let (topic, body) = (twitch::CHAT.into(), json!({"display": "Vee", "text": "secret"}));
        let sig = Signal { n: 1, at: 0, topic, from: "x".into(), re: None, root: 1, depth: 0, body };
        keeper.on_signal(&sig, &mut out);
        assert_eq!(out.drain()[0].1, json!({"id": "crowd", "kind": "crowd", "props": {"messages": 1}}));
    }

    /// Two long ones and two short ones. Only a vote brings the first of those.
    fn effects() -> Effects {
        let words = json!({"called": "x", "say": []});
        let effect = |name: &str, seconds: u64, by: &[&str]| json!({"name": name, "english": words, "spanish": words, "seconds": seconds, "rest_seconds": 10, "by": by});
        let all = ["vote", "host", "viewer"];
        let list = json!([
            effect("rain", 60, &all),
            effect("wind", 60, &all),
            effect("flash", 5, &["vote"]),
            effect("bang", 20, &["vote", "host", "viewer", "gifts"])
        ]);
        WorldKeeper::new(serde_json::from_value(list).unwrap()).viewers_rest(120).effects
    }

    fn happens(effects: &mut Effects, effect: &str, by: By, now: u64) -> bool {
        effects.ask(&Ask { effect: effect.into(), by, size: None }, now).is_ok()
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
    fn a_program_that_does_not_say_who_it_is_counts_as_one_and_needs_leave() {
        let ask: Ask = serde_json::from_value(json!({"effect": "rain"})).unwrap();
        assert_eq!(ask.by, By::Program);
        let mut world = effects();
        assert!(world.ask(&ask, 0).is_err(), "it is not open to them");
        world.list[0].by.push(By::Program);
        assert!(world.ask(&ask, 0).is_ok());
        assert!(world.ask(&ask, 1_000).is_err(), "it rests as for everybody");
    }

    #[test]
    fn whoever_claims_to_be_somebody_else_counts_as_a_program() {
        let brings = |from: &str, by: &str| {
            let mut keeper = WorldKeeper { effects: effects(), ..WorldKeeper::new(vec![]) };
            let (topic, body, mut out) = (world::ASK.into(), json!({"effect": "rain", "by": by}), Out::new(Some(1)));
            let sig = Signal { n: 1, at: 0, topic, from: from.into(), re: None, root: 1, depth: 0, body };
            keeper.on_signal(&sig, &mut out);
            !out.drain().is_empty()
        };
        assert!(brings("host-gate", "host") && brings("vote", "vote") && brings("viewer-gate", "viewer"));
        for (from, by) in [("lamp", "host"), ("rules", "vote"), ("viewer-gate", "host"), ("lamp", "program")] {
            assert!(!brings(from, by), "{from} as {by}, and it is not open to programs");
        }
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
            keeper.bring(&Ask { effect: effect.into(), by, size: None }, now, &mut out);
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

    /// The size and the time that a short effect has after this cause, or why it is dropped.
    fn adds(effects: &mut Effects, by: By, size: Option<u32>, now: u64) -> Result<(Option<u32>, u64), &'static str> {
        effects.ask(&Ask { effect: "bang".into(), by, size }, now).map(|it| (it.size, it.ms))
    }

    #[test]
    fn a_new_cause_adds_to_a_short_effect_and_its_time_begins_again() {
        let mut world = effects();
        assert_eq!(adds(&mut world, By::Gifts, Some(5), 0), Ok((Some(5), 20_000)));
        assert_eq!(adds(&mut world, By::Gifts, Some(50), 10_000), Ok((Some(55), 20_000)));
        assert_eq!(adds(&mut world, By::Host, None, 12_000), Ok((Some(56), 20_000)), "without a size it counts one");
        assert_eq!(adds(&mut world, By::Gifts, Some(u32::MAX), 13_000), Ok((Some(u32::MAX), 20_000)));
        assert!(adds(&mut world, By::Gifts, Some(5), 33_000).is_err(), "it is over, and rests");
        assert_eq!(adds(&mut world, By::Gifts, Some(5), 43_000), Ok((Some(5), 20_000)), "and begins anew");
        let mut world = effects();
        assert_eq!(adds(&mut world, By::Host, None, 0), Ok((None, 20_000)));
        assert_eq!(adds(&mut world, By::Host, None, 1_000), Ok((Some(2), 20_000)));
    }

    #[test]
    fn a_train_of_causes_ends_and_then_the_effect_rests() {
        let mut world = effects();
        let ends: Vec<_> = (0..7).map(|i| (i, adds(&mut world, By::Gifts, Some(1), i * 9_000))).collect();
        assert!(ends[..5].iter().all(|(_, is)| is.unwrap().1 == 20_000), "{ends:?}");
        assert_eq!(ends[5].1, Ok((Some(6), 15_000)), "60 seconds in all");
        assert_eq!(ends[6].1, Ok((Some(7), 6_000)));
        assert!(adds(&mut world, By::Gifts, Some(1), 69_999).is_err());
        assert!(adds(&mut world, By::Gifts, Some(1), 70_000).is_ok());
    }

    #[test]
    fn what_chat_chose_has_its_whole_time_and_what_comes_after_takes_nothing_away() {
        let mut world = effects();
        assert!(adds(&mut world, By::Gifts, Some(5), 0).is_ok());
        for at in [15_000, 30_000, 45_000] {
            assert!(adds(&mut world, By::Gifts, Some(5), at).is_ok());
        }
        assert_eq!(adds(&mut world, By::Vote, None, 59_000), Ok((Some(21), 20_000)));
        assert_eq!(adds(&mut world, By::Gifts, Some(5), 60_000), Ok((Some(26), 19_000)));
    }

    #[test]
    fn a_viewer_adds_nothing_and_what_others_add_to_theirs_counts_for_their_rest() {
        let mut world = effects();
        assert!(adds(&mut world, By::Host, None, 0).is_ok());
        assert_eq!(adds(&mut world, By::Viewer, Some(9), 1_000), Err("it is on, or was a moment ago"));
        assert!(adds(&mut world, By::Viewer, None, 30_000).is_ok());
        assert_eq!(adds(&mut world, By::Viewer, None, 31_000), Err("a viewer brought one a moment ago"));
        assert_eq!(adds(&mut world, By::Gifts, Some(5), 40_000), Ok((Some(6), 20_000)));
        assert!(!happens(&mut world, "rain", By::Viewer, 179_999), "120 seconds from when it ends");
        assert!(happens(&mut world, "rain", By::Viewer, 180_000));
    }

    #[test]
    fn a_long_effect_does_not_grow() {
        let mut world = effects();
        let mut ask = |by, now| world.ask(&Ask { effect: "rain".into(), by, size: Some(9) }, now).map(|it| it.size);
        assert_eq!(ask(By::Host, 0), Ok(Some(9)));
        assert_eq!(ask(By::Host, 1_000), Err("another long effect is still on"));
        assert_eq!(ask(By::Vote, 2_000), Ok(Some(9)), "it starts anew");
    }

    #[test]
    fn an_effect_is_a_prop_that_ends_by_itself() {
        let (mut keeper, mut out) = (WorldKeeper { effects: effects(), ..WorldKeeper::new(vec![]) }, Out::new(None));
        keeper.bring(&Ask { effect: "rain".into(), by: By::Vote, size: None }, 0, &mut out);
        let (topic, body, _) = out.drain().remove(0);
        assert_eq!((topic.as_str(), &body["kind"], &body["ttl_ms"]), (stage::PUT, &json!("effect"), &json!(60_000)));
        assert_eq!(body["props"], json!({"effect": "rain", "size": null}), "what one before had is taken away");
    }
}

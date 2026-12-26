//! Counts what stays of an evening: subs and gifts, followers, raids, finished jobs and decided votes. It names nobody, writes
//! no file, and the counts end with the hub.

use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal, job,
    stage::{self, EveningProps},
    twitch::{self, Event, Happening},
    vote,
};
use serde_json::json;
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The stage hears of it at most so often, however much happens.
const TICK: Duration = Duration::from_secs(2);
/// Bots can bring any number. From here on a count stands still.
const MOST: u32 = 9_999;

/// Outlives the node, so that a new one goes on from here. Clones share it.
#[derive(Debug, Clone, Default)]
pub struct Counts(Arc<Mutex<EveningProps>>);

impl Counts {
    fn now(&self) -> EveningProps {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn add(&self, more: u32, to: fn(&mut EveningProps) -> &mut u32) {
        let mut counts = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let count = to(&mut counts);
        *count = count.saturating_add(more).min(MOST);
    }
}

pub struct EveningNode {
    counts: Counts,
    told: Option<EveningProps>,
}

impl EveningNode {
    pub fn new(counts: Counts) -> Self {
        Self { counts, told: None }
    }
}

impl Node for EveningNode {
    const WHO: &str = "evening";
    const MAY: Grant = Grant {
        say: &[stage::PUT],
        hear: &[twitch::EVENT],
        peek: &[job::SESSION_DONE, job::TASK_DONE, vote::RESULT],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(TICK)
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        match sig.topic.as_str() {
            job::SESSION_DONE | job::TASK_DONE => self.counts.add(1, |all| &mut all.jobs),
            vote::RESULT => self.counts.add(1, |all| &mut all.votes),
            _ => match sig.read::<Event>().map(|event| event.what) {
                Some(Happening::Sub { .. } | Happening::Resub { .. } | Happening::Gift { .. }) => {
                    self.counts.add(1, |all| &mut all.subs);
                }
                // Its gifts do not come one by one as well.
                Some(Happening::GiftBomb { count, .. }) => self.counts.add(count, |all| &mut all.subs),
                Some(Happening::Follow { .. }) => self.counts.add(1, |all| &mut all.follows),
                Some(Happening::Follows { count }) => self.counts.add(count, |all| &mut all.follows),
                Some(Happening::Raid { .. }) => self.counts.add(1, |all| &mut all.raids),
                None => {}
            },
        }
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        let now = self.counts.now();
        if self.told.as_ref() != Some(&now) {
            out.say(stage::PUT, json!({"id": "evening", "kind": "evening", "props": now}));
            self.told = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_wire::twitch::User;
    use serde_json::Value;

    fn hears(node: &mut EveningNode, topic: &str, body: Value) {
        let (topic, from) = (topic.into(), "x".into());
        node.on_signal(&Signal { n: 1, at: 0, topic, from, re: None, root: 1, depth: 0, body }, &mut Out::new(None));
    }

    fn happens(node: &mut EveningNode, what: Happening) {
        hears(node, twitch::EVENT, json!(Event { id: "e".into(), room: "r".into(), at: 0, what }));
    }

    /// What the stage is told now, as subs, follows, raids, jobs and votes.
    fn told(node: &mut EveningNode) -> Option<[u64; 5]> {
        let mut out = Out::new(None);
        node.on_tick(0, &mut out);
        let said = out.drain();
        assert!(said.len() < 2 && said.iter().all(|(topic, ..)| topic == stage::PUT));
        let props = &said.first()?.1["props"];
        assert_eq!(props.as_object().unwrap().len(), 5, "counts and nothing else: {props}");
        Some(["subs", "follows", "raids", "jobs", "votes"].map(|name| props[name].as_u64().unwrap()))
    }

    fn vee() -> User {
        User { user_id: "7".into(), login: "vee".into(), display: "Vee".into() }
    }

    #[test]
    fn it_counts_what_happens_and_a_gift_bomb_by_its_size() {
        let mut node = EveningNode::new(Counts::default());
        assert_eq!(told(&mut node), Some([0; 5]), "an evening begins with nothing");
        assert_eq!(told(&mut node), None, "nothing is new");
        for what in [
            Happening::Sub { who: vee() },
            Happening::Resub { who: vee(), months: 30 },
            Happening::Gift { from: Some(vee()), to: vee() },
            Happening::GiftBomb { from: None, count: 20 },
            Happening::Follow { who: vee() },
            Happening::Follows { count: 40 },
            Happening::Raid { from: vee(), viewers: 900 },
        ] {
            happens(&mut node, what);
        }
        // Whoever only peeks gets no body.
        for topic in [job::SESSION_DONE, job::TASK_DONE, vote::RESULT] {
            hears(&mut node, topic, Value::Null);
        }
        assert_eq!(told(&mut node), Some([23, 41, 1, 2, 1]), "all at once");
        assert_eq!(told(&mut node), None);
    }

    #[test]
    fn a_new_node_goes_on_where_the_last_one_broke() {
        let counts = Counts::default();
        let mut first = EveningNode::new(counts.clone());
        happens(&mut first, Happening::Raid { from: vee(), viewers: 3 });
        drop(first);
        let mut next = EveningNode::new(counts);
        assert_eq!(told(&mut next), Some([0, 0, 1, 0, 0]), "also if nothing has happened since");
        happens(&mut next, Happening::Raid { from: vee(), viewers: 3 });
        assert_eq!(told(&mut next), Some([0, 0, 2, 0, 0]));
    }

    #[test]
    fn a_flood_of_bots_ends_at_a_most() {
        let mut node = EveningNode::new(Counts::default());
        for _ in 0..3 {
            happens(&mut node, Happening::Follows { count: u32::MAX });
        }
        assert_eq!(told(&mut node), Some([0, u64::from(MOST), 0, 0, 0]));
        happens(&mut node, Happening::Follow { who: vee() });
        assert_eq!(told(&mut node), None, "and then nothing is drawn again");
    }
}

//! Tells who says something on the hub, and how much, for a picture of the hub itself. It is given only that something was said, never what.

use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal,
    signal::HUB,
    stage::{self, FlowNode as Speaker, FlowProps},
};
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

const TICK: Duration = Duration::from_secs(2);
/// It counts what was said in so many of the last ticks.
const TICKS: usize = 5;
/// More would not be readable.
const MOST: usize = 24;

#[derive(Default)]
pub struct FlowNode {
    /// What each one said in the last ticks, newest last.
    said: BTreeMap<String, VecDeque<u32>>,
    told: Option<FlowProps>,
}

impl FlowNode {
    /// What is new since the last tick, if anything is.
    fn news(&mut self) -> Option<FlowProps> {
        let nodes = self.said.iter().take(MOST);
        let nodes = nodes.map(|(who, said)| Speaker { who: who.clone(), count: said.iter().sum() }).collect();
        let props = FlowProps { nodes };
        for said in self.said.values_mut() {
            said.push_back(0);
            while said.len() > TICKS {
                said.pop_front();
            }
        }
        (self.told.as_ref() != Some(&props)).then(|| self.told.insert(props).clone())
    }
}

impl Node for FlowNode {
    const WHO: &str = "flow";
    const MAY: Grant = Grant { say: &[stage::PUT], peek: &["**"], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(TICK)
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        // The hub is the middle of the picture.
        if [Self::WHO, HUB].contains(&sig.from.as_str()) {
            return;
        }
        let said = self.said.entry(sig.from.clone()).or_insert_with(|| [0].into());
        if let Some(now) = said.back_mut() {
            *now += 1;
        }
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        if let Some(props) = self.news() {
            out.say(stage::PUT, json!({"id": "flow", "kind": "flow", "props": props}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hears(node: &mut FlowNode, from: &str) {
        let (topic, body) = ("a.b".into(), json!(null));
        let sig = Signal { n: 1, at: 0, topic, from: from.into(), re: None, root: 1, depth: 0, body };
        node.on_signal(&sig, &mut Out::new(None));
    }

    fn told(props: Option<FlowProps>) -> Option<Vec<(String, u32)>> {
        props.map(|props| props.nodes.into_iter().map(|node| (node.who, node.count)).collect())
    }

    #[test]
    fn it_counts_who_said_something_lately_and_keeps_who_is_silent_now() {
        let mut node = FlowNode::default();
        ["lamp", "door", "lamp", "flow", "hub"].iter().for_each(|who| hears(&mut node, who));
        assert_eq!(told(node.news()), Some(vec![("door".into(), 1), ("lamp".into(), 2)]), "and not itself");
        for _ in 1..TICKS {
            assert_eq!(told(node.news()), None, "nothing is new");
        }
        assert_eq!(told(node.news()), Some(vec![("door".into(), 0), ("lamp".into(), 0)]));
        assert_eq!(told(node.news()), None);
    }
}

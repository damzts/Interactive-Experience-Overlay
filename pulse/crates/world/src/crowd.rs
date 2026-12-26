//! Counts who is writing in chat, so that a rule can wait until enough are there. It knows them by `user_id` only, and tells how many.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::system;
use pulse_wire::{
    Signal,
    stage::{self, ChatProps},
    twitch,
};
use serde_json::json;
use std::{collections::HashMap, time::Duration};

/// When each viewer last wrote.
#[derive(Default)]
pub struct Crowd(HashMap<String, u64>);

impl Crowd {
    pub fn hear(&mut self, user_id: &str, now: u64) {
        if !user_id.is_empty() {
            self.0.insert(user_id.into(), now);
        }
    }

    /// How many different people are there at `at`. For a time still to come, it is those who will be
    /// there if nobody else writes until then. The others are forgotten, so `at` must never go back.
    pub fn there(&mut self, at: u64) -> usize {
        let active_ms = system::get().chat.active_minutes * 60_000;
        self.0.retain(|_, wrote| at.saturating_sub(*wrote) < active_ms);
        self.0.len()
    }
}

#[derive(Default)]
pub struct CrowdNode {
    crowd: Crowd,
    /// As it is on stage.
    viewers: Option<u32>,
}

impl Node for CrowdNode {
    const WHO: &str = "crowd";
    const MAY: Grant = Grant { say: &[stage::PUT], hear: &[twitch::CHAT], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        self.crowd.hear(sig.body["user_id"].as_str().unwrap_or(""), steady_ms());
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        let viewers = self.crowd.there(now) as u32;
        if self.viewers.replace(viewers) != Some(viewers) {
            out.say(stage::PUT, json!({"id": "chat", "kind": "chat", "props": ChatProps { viewers }}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    #[test]
    fn it_tells_how_many_are_there_and_nothing_else() {
        let mut node = CrowdNode::default();
        let mut told = |users: &[&str], at: u64| -> Vec<Value> {
            users.iter().for_each(|user| node.crowd.hear(user, at));
            let mut out = Out::new(None);
            node.on_tick(at, &mut out);
            out.drain().into_iter().map(|(_, body, _)| body["props"].clone()).collect()
        };
        assert_eq!(told(&[], 0), [json!({"viewers": 0})]);
        assert_eq!(told(&["1", "2", "1", ""], 1), [json!({"viewers": 2})]);
        assert!(told(&["2"], 2).is_empty(), "nothing is new");
        assert_eq!(told(&[], system::get().chat.active_minutes * 60_000 + 1), [json!({"viewers": 1})], "one left");
    }
}

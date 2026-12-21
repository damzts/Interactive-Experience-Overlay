//! The ordered log of signals and the stage projected from it.

use crate::{
    causal::{CausalBudget, MAX_DEPTH, MAX_FAN_OUT},
    clock::Now,
    refusal::Refusal,
    stage::{By, Stage},
};
use pulse_wire::{Code, Signal, stage, topic};
use serde_json::Value;
use std::collections::VecDeque;

const LOG_CAP: usize = 4096;
/// The hub's own name, on the signals it publishes itself.
pub const HUB: &str = "hub";

#[derive(Default)]
pub struct Log {
    n: u64,
    entries: VecDeque<Signal>,
    stage: Stage,
    causal: CausalBudget,
}

impl Log {
    pub fn n(&self) -> u64 {
        self.n
    }

    /// `n` of the oldest signal still held, or the next `n` when the log is empty.
    pub fn oldest(&self) -> u64 {
        self.entries.front().map_or(self.n + 1, |s| s.n)
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// Publishes `stage.remove` for every prop whose time is up.
    pub fn expire(&mut self, now: Now) -> Vec<Signal> {
        let due = self.stage.expire(now);
        due.into_iter()
            .map(|id| {
                self.n += 1;
                let body = serde_json::json!(stage::Remove { id });
                self.record(Signal {
                    n: self.n,
                    at: now.unix_ms,
                    topic: stage::REMOVE.into(),
                    from: HUB.into(),
                    re: None,
                    root: self.n,
                    depth: 0,
                    body,
                })
            })
            .collect()
    }

    fn record(&mut self, sig: Signal) -> Signal {
        if self.entries.len() == LOG_CAP {
            self.entries.pop_front();
        }
        self.entries.push_back(sig.clone());
        sig
    }

    pub fn since(&self, n: u64) -> impl Iterator<Item = &Signal> {
        self.entries.iter().filter(move |s| s.n > n)
    }

    /// The only write path: validate, order, project onto the stage.
    pub fn push(&mut self, by: By, topic: &str, body: Value, re: Option<u64>, now: Now) -> Result<Signal, Refusal> {
        if !topic::valid(topic) {
            return Err(Refusal::new(Code::BadTopic, format!("invalid topic {topic:?}")));
        }
        let cause = match re {
            None => None,
            Some(r) => Some(
                r.checked_sub(self.oldest())
                    .and_then(|i| self.entries.get(usize::try_from(i).ok()?))
                    .ok_or_else(|| Refusal::new(Code::BadRef, format!("re {r} is not in the log")))?,
            ),
        };
        let (root, depth) = cause.map_or((self.n + 1, 0), |c| (c.root, c.depth + 1));
        if depth > MAX_DEPTH {
            return Err(Refusal::new(Code::Loop, format!("re chain longer than {MAX_DEPTH}")));
        }
        if depth > 0 && !self.causal.has_room(root, now.mono_ms) {
            return Err(Refusal::new(Code::Loop, format!("signal {root} already has {MAX_FAN_OUT} descendants")));
        }
        let from = by.who.to_string();
        let body = self.stage.apply(topic, body, by, now, self.n + 1)?;
        if depth > 0 {
            self.causal.spend(root, now.mono_ms);
        }
        self.n += 1;
        let (at, topic) = (now.unix_ms, topic.into());
        Ok(self.record(Signal { n: self.n, at, topic, from, re, root, depth, body }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hop_limit_stops_loops() {
        let mut log = Log::default();
        let now = Now::at(0);
        let mut last = log.push(By { who: "a", admin: false }, "x.y", json!({}), None, now).unwrap().n;
        for _ in 0..MAX_DEPTH {
            last = log.push(By { who: "a", admin: false }, "x.y", json!({}), Some(last), now).unwrap().n;
        }
        assert_eq!(
            log.push(By { who: "a", admin: false }, "x.y", json!({}), Some(last), now).unwrap_err().code,
            Code::Loop
        );
    }
}

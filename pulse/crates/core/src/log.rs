//! The ordered log of signals and the stage projected from it.

use crate::{
    causal::{CausalBudget, MAX_DEPTH, MAX_FAN_OUT},
    clock::Now,
    refusal::Refusal,
    stage::Stage,
};
use pulse_wire::{Code, Signal, topic};
use serde_json::Value;
use std::collections::VecDeque;

const LOG_CAP: usize = 4096;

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

    pub fn since(&self, n: u64) -> impl Iterator<Item = &Signal> {
        self.entries.iter().filter(move |s| s.n > n)
    }

    /// The only write path: validate, order, project onto the stage.
    pub fn push(&mut self, from: &str, topic: &str, body: Value, re: Option<u64>, now: Now) -> Result<Signal, Refusal> {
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
        self.stage.apply(topic, &body)?;
        if depth > 0 {
            self.causal.spend(root, now.mono_ms);
        }
        self.n += 1;
        let (at, topic, from) = (now.unix_ms, topic.into(), from.into());
        let sig = Signal { n: self.n, at, topic, from, re, root, depth, body };
        if self.entries.len() == LOG_CAP {
            self.entries.pop_front();
        }
        self.entries.push_back(sig.clone());
        Ok(sig)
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
        let mut last = log.push("a", "x.y", json!({}), None, now).unwrap().n;
        for _ in 0..MAX_DEPTH {
            last = log.push("a", "x.y", json!({}), Some(last), now).unwrap().n;
        }
        assert_eq!(log.push("a", "x.y", json!({}), Some(last), now).unwrap_err().code, Code::Loop);
    }
}

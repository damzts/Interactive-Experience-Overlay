//! The ordered log of signals and the stage projected from it.

use crate::{refusal::Refusal, stage::Stage};
use pulse_wire::{Code, Signal, topic};
use serde_json::Value;
use std::collections::VecDeque;

const LOG_CAP: usize = 4096;
/// Longest `re` chain allowed before the hub calls it a loop.
pub const MAX_HOPS: u8 = 8;

#[derive(Default)]
pub struct Log {
    n: u64,
    entries: VecDeque<Signal>,
    stage: Stage,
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
    pub fn push(&mut self, from: &str, topic: &str, body: Value, re: Option<u64>, at: u64) -> Result<Signal, Refusal> {
        if !topic::valid(topic) {
            return Err(Refusal::new(Code::BadTopic, format!("invalid topic {topic:?}")));
        }
        let parent = re.and_then(|r| r.checked_sub(self.oldest())).and_then(|i| self.entries.get(i as usize));
        let hops = parent.map_or(0, |p| p.hops + 1);
        if hops > MAX_HOPS {
            return Err(Refusal::new(Code::Loop, format!("re chain longer than {MAX_HOPS}")));
        }
        self.stage.apply(topic, &body)?;
        self.n += 1;
        let sig = Signal { n: self.n, at, topic: topic.into(), from: from.into(), re, hops, body };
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
        let mut last = log.push("a", "x.y", json!({}), None, 0).unwrap().n;
        for _ in 0..MAX_HOPS {
            last = log.push("a", "x.y", json!({}), Some(last), 0).unwrap().n;
        }
        assert_eq!(log.push("a", "x.y", json!({}), Some(last), 0).unwrap_err().code, Code::Loop);
    }
}

use crate::{pass::Passes, stage::Stage};
use pulse_wire::{Code, Signal, topic};
use serde_json::Value;
use std::{
    collections::VecDeque,
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;

const LOG_CAP: usize = 4096;
/// Longest `re` chain allowed before the hub calls it a loop.
pub const MAX_HOPS: u8 = 8;

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

#[derive(Debug)]
pub struct Refusal {
    pub code: Code,
    pub why: String,
}

impl Refusal {
    pub fn new(code: Code, why: impl Into<String>) -> Self {
        Self { code, why: why.into() }
    }
}

struct Inner {
    n: u64,
    log: VecDeque<Signal>,
    stage: Stage,
}

pub struct Hub {
    inner: Mutex<Inner>,
    tx: broadcast::Sender<Signal>,
    pub passes: Passes,
}

/// What a joining node needs, captured atomically with its live feed.
pub struct Attach {
    pub n: u64,
    pub stage: Option<Value>,
    pub replay: Vec<Signal>,
    pub live: broadcast::Receiver<Signal>,
}

impl Hub {
    pub fn new(passes: Passes) -> Self {
        let (tx, _) = broadcast::channel(1024);
        Self { inner: Mutex::new(Inner { n: 0, log: VecDeque::new(), stage: Stage::default() }), tx, passes }
    }

    /// The only write path: validate, order, project onto the stage, fan out.
    pub fn say(&self, from: &str, topic: &str, body: Value, re: Option<u64>) -> Result<Signal, Refusal> {
        if !topic::valid(topic) {
            return Err(Refusal::new(Code::BadTopic, format!("invalid topic {topic:?}")));
        }
        let mut g = self.inner.lock().unwrap();
        let hops =
            match re.and_then(|r| g.log.front().and_then(|f| r.checked_sub(f.n))).and_then(|i| g.log.get(i as usize)) {
                Some(parent) => parent.hops + 1,
                None => 0,
            };
        if hops > MAX_HOPS {
            return Err(Refusal::new(Code::Loop, format!("re chain longer than {MAX_HOPS}")));
        }
        g.stage.apply(topic, &body)?;
        g.n += 1;
        let sig = Signal { n: g.n, at: now_ms(), topic: topic.into(), from: from.into(), re, hops, body };
        if g.log.len() == LOG_CAP {
            g.log.pop_front();
        }
        g.log.push_back(sig.clone());
        let _ = self.tx.send(sig.clone()); // no listeners is fine
        Ok(sig)
    }

    /// `resume` replays the tail if the log still holds it; otherwise the node
    /// gets the stage regardless of what it asked for.
    pub fn attach(&self, resume: Option<u64>, want_stage: bool, hear: &[String]) -> Attach {
        let g = self.inner.lock().unwrap();
        let live = self.tx.subscribe();
        let oldest = g.log.front().map_or(g.n + 1, |s| s.n);
        let replayable = resume.is_some_and(|r| r + 1 >= oldest);
        let stage = (want_stage || (resume.is_some() && !replayable)).then(|| g.stage.snapshot());
        // A stage snapshot is already current; replaying old signals over it would undo removals.
        let replay = match resume {
            Some(r) if replayable && stage.is_none() => {
                g.log.iter().filter(|s| s.n > r && topic::matches_any(hear, &s.topic)).cloned().collect()
            }
            _ => vec![],
        };
        Attach { n: g.n, stage, replay, live }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn hop_limit_stops_loops() {
        let hub = Hub::new(Passes::open());
        let mut re = None;
        let mut last = Ok(hub.say("a", "x.y", json!({}), None).unwrap());
        for _ in 0..=MAX_HOPS + 1 {
            let n = last.as_ref().map(|s: &Signal| s.n).unwrap();
            re = Some(n);
            last = hub.say("a", "x.y", json!({}), re);
            if last.is_err() {
                break;
            }
        }
        assert_eq!(last.unwrap_err().code, Code::Loop);
        assert!(re.is_some());
    }
}

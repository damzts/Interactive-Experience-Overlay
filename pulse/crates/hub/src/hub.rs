use pulse_core::{Log, Passes, Refusal};
use pulse_wire::{Signal, topic};
use serde_json::Value;
use std::{
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::sync::broadcast;

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub struct Hub {
    log: Mutex<Log>,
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
        Self { log: Mutex::new(Log::default()), tx, passes }
    }

    /// Order a signal and fan it out.
    pub fn say(&self, from: &str, topic: &str, body: Value, re: Option<u64>) -> Result<Signal, Refusal> {
        let mut log = self.log.lock().unwrap();
        let sig = log.push(from, topic, body, re, now_ms())?;
        let _ = self.tx.send(sig.clone()); // no listeners is fine
        Ok(sig)
    }

    /// `resume` replays the tail if the log still holds it; otherwise the node
    /// gets the stage regardless of what it asked for.
    pub fn attach(&self, resume: Option<u64>, want_stage: bool, hear: &[String]) -> Attach {
        let log = self.log.lock().unwrap();
        let live = self.tx.subscribe();
        let replayable = resume.is_some_and(|r| r + 1 >= log.oldest());
        let stage = (want_stage || (resume.is_some() && !replayable)).then(|| log.stage().snapshot());
        // A stage snapshot is already current; replaying old signals over it would undo removals.
        let replay = match resume {
            Some(r) if replayable && stage.is_none() => {
                log.since(r).filter(|s| topic::matches_any(hear, &s.topic)).cloned().collect()
            }
            _ => vec![],
        };
        Attach { n: log.n(), stage, replay, live }
    }
}

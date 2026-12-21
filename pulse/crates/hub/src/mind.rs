//! Minds are the hub's in-process deciders: small state machines that hear
//! signals and say new ones. They use the same `Hub::say` path and the same
//! pattern rules as remote nodes; the only difference is no socket.

use crate::hub::{Hub, now_ms};
use pulse_wire::{Signal, topic};
use serde_json::Value;
use std::{sync::Arc, time::Duration};
use tokio::sync::broadcast::error::RecvError;

pub trait Mind: Send + 'static {
    fn who(&self) -> &'static str;
    /// Patterns this mind listens to.
    fn hears(&self) -> &'static [&'static str];
    /// Patterns this mind may publish. Anything else is dropped and logged.
    fn says(&self) -> &'static [&'static str];
    fn tick_every(&self) -> Option<Duration> {
        None
    }
    fn on_signal(&mut self, _sig: &Signal, _out: &mut Out) {}
    fn on_tick(&mut self, _now: u64, _out: &mut Out) {}
}

/// Outbox handed to a mind. Replies made during `on_signal` automatically
/// answer the signal being handled (`re`), which keeps loops traceable.
pub struct Out {
    re: Option<u64>,
    said: Vec<(String, Value, Option<u64>)>,
}

impl Out {
    fn new(re: Option<u64>) -> Self {
        Self { re, said: vec![] }
    }

    pub fn say(&mut self, topic: &str, body: Value) {
        self.said.push((topic.into(), body, self.re));
    }
}

/// Runs a mind on its own task until the hub is dropped.
pub fn host<M: Mind>(hub: Arc<Hub>, mut mind: M) -> tokio::task::JoinHandle<()> {
    let hear: Vec<String> = mind.hears().iter().map(|s| s.to_string()).collect();
    let mut live = hub.attach(None, false, &hear).live;
    tokio::spawn(async move {
        let mut tick = mind.tick_every().map(tokio::time::interval);
        loop {
            let mut out;
            tokio::select! {
                sig = live.recv() => match sig {
                    Ok(sig) if topic::matches_any(&hear, &sig.topic) => {
                        out = Out::new(Some(sig.n));
                        mind.on_signal(&sig, &mut out);
                    }
                    Ok(_) => continue,
                    Err(RecvError::Lagged(k)) => {
                        tracing::warn!(who = mind.who(), missed = k, "mind lagged");
                        continue;
                    }
                    Err(RecvError::Closed) => return,
                },
                _ = async { tick.as_mut().unwrap().tick().await }, if tick.is_some() => {
                    out = Out::new(None);
                    mind.on_tick(now_ms(), &mut out);
                }
            }
            for (topic, body, re) in out.said {
                if !topic::matches_any(mind.says(), &topic) {
                    tracing::error!(who = mind.who(), %topic, "mind said outside its pass");
                    continue;
                }
                if let Err(r) = hub.say(mind.who(), &topic, body, re) {
                    tracing::warn!(who = mind.who(), %topic, code = ?r.code, why = %r.why, "mind refused");
                }
            }
        }
    })
}

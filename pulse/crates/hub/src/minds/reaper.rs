//! Removes props whose `ttl_ms` has elapsed. Keeps its own deadline book, so
//! the stage stays a plain projection with no clock in it.

use crate::mind::{Mind, Out};
use pulse_wire::{Signal, stage};
use serde_json::json;
use std::{collections::HashMap, time::Duration};

pub struct Reaper {
    every: Duration,
    deadlines: HashMap<String, u64>,
}

impl Reaper {
    pub fn new(every: Duration) -> Self {
        Self { every, deadlines: HashMap::new() }
    }
}

impl Mind for Reaper {
    fn who(&self) -> &'static str {
        "reaper"
    }
    fn hears(&self) -> &'static [&'static str] {
        &["stage.put", "stage.remove", "stage.clear"]
    }
    fn says(&self) -> &'static [&'static str] {
        &["stage.remove"]
    }
    fn tick_every(&self) -> Option<Duration> {
        Some(self.every)
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        match sig.topic.as_str() {
            stage::PUT => {
                let Ok(put) = serde_json::from_value::<stage::Put>(sig.body.clone()) else { return };
                match put.ttl_ms {
                    Some(ttl) => self.deadlines.insert(put.id, sig.at + ttl),
                    None => self.deadlines.remove(&put.id),
                };
            }
            stage::REMOVE => {
                if let Ok(r) = serde_json::from_value::<stage::Remove>(sig.body.clone()) {
                    self.deadlines.remove(&r.id);
                }
            }
            _ => self.deadlines.clear(),
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.deadlines.retain(|id, due| {
            let keep = *due > now;
            if !keep {
                out.say(stage::REMOVE, json!({ "id": id }));
            }
            keep
        });
    }
}

//! The async shell around the bus: one lock and the clock.

use parking_lot::Mutex;
use pulse_core::{Bus, Limits, Passes, Refusal};
use pulse_wire::Signal;
use serde_json::Value;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

pub struct Hub {
    bus: Mutex<Bus>,
}

impl Hub {
    pub fn new(passes: Passes) -> Self {
        Self { bus: Mutex::new(Bus::new(passes, Limits::default())) }
    }

    pub fn bus(&self) -> parking_lot::MutexGuard<'_, Bus> {
        self.bus.lock()
    }

    /// Say something as the hub's owner, without a session.
    pub fn say(&self, from: &str, topic: &str, body: Value, re: Option<u64>) -> Result<Signal, Refusal> {
        self.bus().publish(from, topic, body, re, now_ms())
    }
}

//! The async shell around the bus: one lock and the clock.

use parking_lot::Mutex;
use pulse_core::{Bus, Limits, Now, Passes, Refusal};
use pulse_wire::Signal;
use serde_json::Value;
use std::{
    sync::LazyLock,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

/// Reads both clocks.
pub fn now() -> Now {
    static BOOT: LazyLock<Instant> = LazyLock::new(Instant::now);
    let unix = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    Now { unix_ms: unix, mono_ms: BOOT.elapsed().as_millis() as u64 }
}

/// 128 random bits, for boot ids and short-lived keys.
pub fn random_hex() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("the operating system has randomness");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub struct Hub {
    bus: Mutex<Bus>,
}

impl Hub {
    pub fn new(passes: Passes) -> Self {
        Self { bus: Mutex::new(Bus::new(passes, Limits::default(), random_hex())) }
    }

    pub fn bus(&self) -> parking_lot::MutexGuard<'_, Bus> {
        self.bus.lock()
    }

    /// Say something as the hub's owner, without a session.
    pub fn say(&self, from: &str, topic: &str, body: Value, re: Option<u64>) -> Result<Signal, Refusal> {
        self.bus().publish(from, topic, body, re, now())
    }
}

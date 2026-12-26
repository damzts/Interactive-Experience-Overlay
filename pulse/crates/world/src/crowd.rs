//! Who is writing, by `user_id` only. It is how a node knows whether chat is active.

use pulse_settings::system;
use std::collections::HashMap;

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

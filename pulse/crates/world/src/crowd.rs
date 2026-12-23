//! Who is writing, by `user_id` only. It is how a node knows whether chat is active.

use std::collections::HashMap;

/// Somebody who wrote within this is there.
const ACTIVE_MS: u64 = 5 * 60_000;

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
        self.0.retain(|_, wrote| at.saturating_sub(*wrote) < ACTIVE_MS);
        self.0.len()
    }
}

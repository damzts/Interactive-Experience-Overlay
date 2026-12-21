//! Bounds how far and how wide one cause can spread.

use std::collections::{HashMap, VecDeque};

/// Longest `re` chain allowed before the hub calls it a loop.
pub const MAX_DEPTH: u8 = 8;
/// Most descendants one first cause may have within [`WINDOW_MS`].
pub const MAX_FAN_OUT: usize = 64;
const WINDOW_MS: u64 = 10_000;

#[derive(Default)]
pub struct CausalBudget {
    by_root: HashMap<u64, VecDeque<u64>>,
}

impl CausalBudget {
    /// Counts one more descendant of `root`, unless it has had its share.
    pub fn spend(&mut self, root: u64, now: u64) -> bool {
        let spent = self.by_root.entry(root).or_default();
        while spent.front().is_some_and(|t| now.saturating_sub(*t) >= WINDOW_MS) {
            spent.pop_front();
        }
        let room = spent.len() < MAX_FAN_OUT;
        if room {
            spent.push_back(now);
        }
        if self.by_root.len() > 1024 {
            self.by_root.retain(|_, s| s.back().is_some_and(|t| now.saturating_sub(*t) < WINDOW_MS));
        }
        room
    }
}

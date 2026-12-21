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
    /// Whether `root` may have one more descendant.
    pub fn has_room(&self, root: u64, now: u64) -> bool {
        let recent = |t: &&u64| now.saturating_sub(**t) < WINDOW_MS;
        self.by_root.get(&root).is_none_or(|s| s.iter().filter(recent).count() < MAX_FAN_OUT)
    }

    /// Counts one more descendant of `root`.
    pub fn spend(&mut self, root: u64, now: u64) {
        let spent = self.by_root.entry(root).or_default();
        while spent.front().is_some_and(|t| now.saturating_sub(*t) >= WINDOW_MS) {
            spent.pop_front();
        }
        spent.push_back(now);
        if self.by_root.len() > 1024 {
            self.by_root.retain(|_, s| s.back().is_some_and(|t| now.saturating_sub(*t) < WINDOW_MS));
        }
    }
}

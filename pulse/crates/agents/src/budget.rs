//! A spend cap that is checked before the money is spent. Amounts are billionths of a
//! dollar, so a price per million tokens in dollars is a whole number per token.

use pulse_core::config::Model;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering::Relaxed},
};

#[derive(Debug, Clone, Copy)]
pub struct Price {
    pub input: u64,
    pub output: u64,
}

/// What a fallback may cost: the dearest model that can serve a declined request.
const FALLBACK: Price = Price { input: 5_000, output: 25_000 };

pub fn price(model: Model) -> Price {
    match model {
        Model::Opus => Price { input: 4_000, output: 20_000 },
        Model::Sonnet => Price { input: 2_000, output: 10_000 },
        Model::Haiku => Price { input: 100, output: 500 },
    }
}

/// The price of a reply, given whether the asked-for model wrote it.
pub fn cost(model: Model, served: bool, input: u64, output: u64) -> u64 {
    let at = if served { price(model) } else { FALLBACK };
    input * at.input + output * at.output
}

/// The most a request could cost. A token is never shorter than a byte.
pub fn worst_case(model: Model, prompt_bytes: u64, max_tokens: u64) -> u64 {
    cost(model, model == Model::Haiku, prompt_bytes + 1_000, max_tokens)
}

/// Spending since the hub started. Clones share one count, so a node that is started again
/// goes on from what the one before it spent.
#[derive(Debug, Clone)]
pub struct Budget {
    cap: u64,
    spent: Arc<AtomicU64>,
}

impl Budget {
    pub fn new(max_usd: f64) -> Self {
        Self { cap: (max_usd.max(0.0) * 1e9) as u64, spent: Arc::default() }
    }

    /// Sets the worst case of a call aside, if it fits under the cap. It stays spent until
    /// [`Self::settle`], so a call that nobody hears back from counts in full.
    #[must_use]
    pub fn reserve(&self, worst: u64) -> bool {
        let fits = |spent: u64| spent.checked_add(worst).filter(|sum| *sum <= self.cap);
        self.spent.try_update(Relaxed, Relaxed, fits).is_ok()
    }

    /// Replaces the `worst` that was set aside with what the call cost.
    pub fn settle(&self, worst: u64, cost: u64) {
        let _ = self.spent.try_update(Relaxed, Relaxed, |s| Some(s.saturating_sub(worst).saturating_add(cost)));
    }

    pub fn spent_usd(&self) -> f64 {
        self.spent.load(Relaxed) as f64 / 1e9
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_started_that_could_pass_the_cap() {
        let budget = Budget::new(0.5);
        let worst = worst_case(Model::Opus, 5_000, 4_000);
        assert_eq!(worst, 6_000 * 5_000 + 4_000 * 25_000);
        let mut calls = 0;
        // Each time by a new node, as after a crash.
        while budget.clone().reserve(worst) {
            calls += 1;
        }
        assert!(calls > 0 && budget.spent_usd() <= 0.5, "{calls} calls, {}", budget.spent_usd());
        budget.settle(worst, 0);
        assert!(budget.reserve(worst), "a call that cost less makes room");
        assert!(!Budget::new(0.0).reserve(1));
    }
}

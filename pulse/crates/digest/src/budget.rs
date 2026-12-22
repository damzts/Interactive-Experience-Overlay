//! A spend cap that is checked before the money is spent. Amounts are billionths of a
//! dollar, so a price per million tokens in dollars is a whole number per token.

use pulse_core::config::Model;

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

/// Spending since the hub started.
#[derive(Debug)]
pub struct Budget {
    cap: u64,
    spent: u64,
}

impl Budget {
    pub fn new(max_usd: f64) -> Self {
        Self { cap: (max_usd.max(0.0) * 1e9) as u64, spent: 0 }
    }

    pub fn affords(&self, worst: u64) -> bool {
        self.spent.saturating_add(worst) <= self.cap
    }

    pub fn charge(&mut self, amount: u64) {
        self.spent = self.spent.saturating_add(amount);
    }

    pub fn spent_usd(&self) -> f64 {
        self.spent as f64 / 1e9
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_started_that_could_pass_the_cap() {
        let mut budget = Budget::new(0.5);
        let worst = worst_case(Model::Opus, 5_000, 4_000);
        assert_eq!(worst, 6_000 * 5_000 + 4_000 * 25_000);
        let mut calls = 0;
        while budget.affords(worst) {
            budget.charge(worst);
            calls += 1;
        }
        assert!(calls > 0 && budget.spent_usd() <= 0.5, "{calls} calls, {}", budget.spent_usd());
        assert!(!Budget::new(0.0).affords(1));
    }
}

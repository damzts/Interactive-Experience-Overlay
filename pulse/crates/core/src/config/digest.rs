use super::{Config, Model, Table};
use crate::cast::Who;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Digest {
    /// Who says the recaps, and who puts chat's questions to the host.
    pub who: Who,
    pub model: Model,
    /// A recap this often when chat has moved. Zero is only on `!digest`.
    pub every_minutes: u64,
    /// The least new messages worth a recap on the timer.
    pub min_messages: usize,
    /// Whether she puts chat's open questions to the host.
    pub ask: bool,
    /// The least time between two of those questions.
    pub ask_every_minutes: u64,
    /// Whether she remembers earlier streams, in `cache/memory`.
    pub remember: bool,
    /// Who tidies up a day of the memory. Nobody waits for it, and what it drops is gone.
    pub tidy_model: Model,
    /// The most to spend in any 24 hours.
    pub max_usd: f64,
}

impl Default for Digest {
    fn default() -> Self {
        Self {
            who: Who::default(),
            // Somebody waits for it, or it is simple.
            model: Model::Haiku,
            every_minutes: 10,
            min_messages: 8,
            ask: true,
            ask_every_minutes: 4,
            remember: true,
            tidy_model: Model::Sonnet,
            max_usd: 0.5,
        }
    }
}

impl Table for Digest {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }

    fn check(&self, _config: &Config) -> Result<(), String> {
        if self.ask_every_minutes < 1 {
            return Err("[digest] `ask_every_minutes` must be at least 1. For no questions, use `ask = false`".into());
        }
        Ok(())
    }
}

use super::{Config, Model, Table};
use crate::cast::Who;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Digest {
    /// Who says the recaps.
    pub who: Who,
    pub model: Model,
    /// Whether she remembers earlier streams, in `cache/memory`.
    pub remember: bool,
    /// The hour, 0 to 23, at which a day of the memory ends.
    pub day_ends: u32,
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
            remember: true,
            // A stream may go on after midnight, and at this hour hardly anybody streams.
            day_ends: 5,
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
        if self.day_ends > 23 {
            return Err("[digest] `day_ends` must be 0 to 23, the hour at which a day ends. Midnight is 0".into());
        }
        Ok(())
    }
}

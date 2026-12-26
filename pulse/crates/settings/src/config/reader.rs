use super::{Config, Table};
use crate::cast::Who;
use serde::Deserialize;

/// She reads chat aloud when she is free.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reader {
    pub who: Who,
    /// Reads once this many fit messages arrived. Zero is only on `!read`.
    pub every: u64,
    /// The least time between two messages read unasked.
    pub gap_seconds: u64,
    /// The same viewer is not read unasked again within this.
    pub viewer_gap_seconds: u64,
}

impl Default for Reader {
    fn default() -> Self {
        Self { who: Who::default(), every: 1, gap_seconds: 10, viewer_gap_seconds: 20 }
    }
}

impl Reader {
    /// The mouth takes one read this often, so a line offered sooner would be lost.
    const LEAST_GAP: u64 = 10;
}

impl Table for Reader {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }

    fn check(&self, _config: &Config) -> Result<(), String> {
        if self.gap_seconds < Self::LEAST_GAP {
            return Err(format!("[reader] `gap_seconds` must be at least {}", Self::LEAST_GAP));
        }
        Ok(())
    }
}

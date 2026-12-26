use super::Table;
use crate::cast::Who;
use serde::Deserialize;

/// She reads chat aloud.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reader {
    pub who: Who,
    /// The same viewer is not read unasked again within this.
    pub viewer_gap_seconds: u64,
}

impl Default for Reader {
    fn default() -> Self {
        Self { who: Who::default(), viewer_gap_seconds: 20 }
    }
}

impl Table for Reader {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }
}

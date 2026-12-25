use super::Table;
use crate::cast::Who;
use serde::Deserialize;

/// She says a host-written line when it has been quiet.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Idle {
    pub who: Who,
    /// The lines, relative to this file.
    pub phrasebook: String,
    pub seconds: u64,
}

impl Default for Idle {
    fn default() -> Self {
        Self { who: Who::default(), phrasebook: "phrasebook.toml".into(), seconds: 90 }
    }
}

impl Table for Idle {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }
}

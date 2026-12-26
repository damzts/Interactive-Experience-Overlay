use super::Table;
use crate::cast::Who;
use serde::Deserialize;

/// She says a line that the host wrote.
#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Idle {
    pub who: Who,
    /// The lines, relative to this file.
    pub phrasebook: String,
}

impl Default for Idle {
    fn default() -> Self {
        Self { who: Who::default(), phrasebook: "phrasebook.toml".into() }
    }
}

impl Table for Idle {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }
}

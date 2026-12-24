use super::{Model, Table};
use serde::Deserialize;

/// The personas put their heads together about what has happened.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Huddle {
    pub model: Model,
    /// The least time between two. The host may ask for one sooner.
    pub gap_minutes: u64,
    pub max_usd: f64,
}

impl Default for Huddle {
    fn default() -> Self {
        // Nobody waits for it.
        Self { model: Model::Sonnet, gap_minutes: 15, max_usd: 0.5 }
    }
}

impl Table for Huddle {}

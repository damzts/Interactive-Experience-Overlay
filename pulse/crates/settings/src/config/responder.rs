use super::{Model, Table};
use serde::Deserialize;

/// Answering viewers who speak to the persona.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Responder {
    pub model: Model,
    /// The least time between two calls.
    pub gap_seconds: u64,
    pub viewer_gap_seconds: u64,
    pub max_usd: f64,
}

impl Default for Responder {
    fn default() -> Self {
        Self { model: Model::Haiku, gap_seconds: 30, viewer_gap_seconds: 120, max_usd: 0.5 }
    }
}

impl Table for Responder {}

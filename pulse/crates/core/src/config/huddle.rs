use super::{Config, Model};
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

impl Huddle {
    pub(super) fn check(&self, config: &Config) -> Result<(), String> {
        if config.persona.len() < 2 {
            return Err("[huddle] needs two personas or more: add another table [persona.<id>]".into());
        }
        if !config.digest.as_ref().is_some_and(|digest| digest.remember) {
            return Err("[huddle] needs [digest] with `remember`, because it builds on what they remember".into());
        }
        Ok(())
    }
}

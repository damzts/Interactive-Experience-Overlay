use super::{Config, Table};
use crate::viewers;
use serde::Deserialize;

/// Viewers are told what they can do.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hints {
    /// The next one this long after the last, if chat is active.
    pub every_minutes: u64,
}

impl Default for Hints {
    fn default() -> Self {
        Self { every_minutes: 10 }
    }
}

impl Table for Hints {
    fn check(&self, config: &Config) -> Result<(), String> {
        if self.every_minutes < 1 {
            return Err("[hints] `every_minutes` must be at least 1. For no hints, delete the table".into());
        }
        let votes = config.vote.as_ref().is_some_and(|vote| vote.every_minutes > 0);
        if !votes && viewers::can(config).is_empty() {
            return Err("[hints] has nothing to tell viewers: turn on [responder], [reader] with a voice, \
                        [digest] or [vote], or [components.wires] or [components.panel] in world.toml"
                .into());
        }
        Ok(())
    }
}

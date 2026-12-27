use super::{Config, Table};
use crate::viewers;
use pulse_wire::host::Command;
use serde::Deserialize;

/// Viewers are told what they can do.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hints {}

impl Table for Hints {
    fn check(&self, config: &Config) -> Result<(), String> {
        let votes = config.vote.is_some() && config.asks_for(&Command::Vote);
        if !votes && viewers::can(config).is_empty() {
            return Err(
                "[hints] has nothing to tell viewers: turn on [responder], or [reader] with a voice or [vote], \
                        with a [[when]] that asks for it, or a component such as `wires` or `panel` in a view of world.toml"
                    .into(),
            );
        }
        Ok(())
    }
}

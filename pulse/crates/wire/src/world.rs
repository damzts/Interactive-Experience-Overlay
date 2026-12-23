//! Bodies of `world.*` signals: what somebody wants to happen in the world.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Said by whoever triggers an effect. Only `world-keeper` decides whether it happens.
pub const ASK: &str = "world.ask";

/// What can trigger an effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Vote,
    Host,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Ask {
    /// Its name in `world/effects.toml`.
    pub effect: String,
    pub by: By,
}

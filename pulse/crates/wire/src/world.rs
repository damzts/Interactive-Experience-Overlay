//! Bodies of `world.*` signals: what somebody wants to happen in the world.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Said by whoever triggers an effect. Only `world-keeper` decides whether it happens.
pub const ASK: &str = "world.ask";

/// What can trigger an effect. The last six are what happens on Twitch, named as in `[events]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Vote,
    Host,
    Follow,
    Sub,
    Resub,
    Gift,
    /// Several gifts at once.
    Gifts,
    Raid,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Ask {
    /// Its name in `world/effects.toml`.
    pub effect: String,
    pub by: By,
}

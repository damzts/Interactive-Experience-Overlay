//! Bodies of `world.*` signals: what somebody wants to happen in the world.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Said by whoever triggers an effect. Only `world-keeper` decides whether it happens.
pub const ASK: &str = "world.ask";

/// Said when a message of chat belongs somewhere, so that its bird goes there. It answers that message.
pub const PERCH: &str = "world.perch";

/// Said when many people come at once, so that as many birds do.
pub const FLOCK: &str = "world.flock";

/// What can trigger an effect. `Follow` and those after it are what happens on Twitch, named as in
/// `[events]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum By {
    Vote,
    Host,
    /// One viewer, who types `!effect` and its name. Nothing is open to them until the owner says so.
    Viewer,
    /// Somebody on stream, with a line that the owner wrote.
    Persona,
    Follow,
    Sub,
    Resub,
    Gift,
    Gifts,
    Raid,
}

impl By {
    /// Whether it can be big or small: months, subs or viewers.
    pub fn has_size(self) -> bool {
        matches!(self, Self::Resub | Self::Gifts | Self::Raid)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Ask {
    /// Its name in `world/effects.toml`.
    pub effect: String,
    pub by: By,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Perch {
    /// The place, by name.
    pub on: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Flock {
    /// How many come. `world-keeper` lets no more in than there is room for.
    pub birds: u32,
}

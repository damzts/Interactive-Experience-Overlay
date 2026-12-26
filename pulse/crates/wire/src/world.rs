//! Bodies of `world.*` signals: what somebody wants to happen in the world.

use crate::twitch::Alert;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Said by whoever triggers an effect. Only `world-keeper` decides whether it happens.
pub const ASK: &str = "world.ask";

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
    /// A program or a rule of the owner. Nothing is open to them until the owner says so.
    Program,
    Follow,
    Sub,
    Resub,
    Gift,
    Gifts,
    Raid,
}

impl By {
    fn program() -> Self {
        Self::Program
    }

    /// The one node whose word counts for this. A program may take its name only while it is off. Anybody may ask as a program.
    pub fn node(self) -> Option<&'static str> {
        Some(match self {
            Self::Vote => "vote",
            Self::Host => "host-gate",
            Self::Viewer => "viewer-gate",
            Self::Persona => "idle",
            Self::Program => return None,
            Self::Follow | Self::Sub | Self::Resub | Self::Gift | Self::Gifts | Self::Raid => "herald",
        })
    }

    /// Whether it can be big or small: months, subs or viewers.
    pub fn has_size(self) -> bool {
        matches!(self, Self::Resub | Self::Gifts | Self::Raid)
    }
}

impl Ask {
    /// What it says of itself, if that is for `who` to say.
    pub fn said_by(mut self, who: &str) -> Self {
        if self.by.node() != Some(who) {
            self.by = By::Program;
        }
        self
    }
}

impl From<Alert> for By {
    fn from(alert: Alert) -> Self {
        match alert {
            Alert::Follow => Self::Follow,
            Alert::Sub => Self::Sub,
            Alert::Resub => Self::Resub,
            Alert::Gift => Self::Gift,
            Alert::Gifts => Self::Gifts,
            Alert::Raid => Self::Raid,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Ask {
    /// Its name in `world/effects.toml`.
    pub effect: String,
    /// Without it, or if it is not for the sender to say, a program asks.
    #[serde(default = "By::program")]
    pub by: By,
    /// How many people, gifts or months are behind it. Without it the effect is as big as it always is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<u32>,
}

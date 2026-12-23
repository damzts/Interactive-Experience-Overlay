//! Bodies of `vote.*` signals: what chat decided together.

use crate::stage::Theme;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Said only when somebody won. A vote with too few voters changes nothing.
pub const RESULT: &str = "vote.result";
/// Said when a vote opens.
pub const OPEN: &str = "vote.open";
/// Said a little before a vote opens by itself, and only if it will open.
pub const SOON: &str = "vote.soon";

/// What chat can be asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Weather,
    Theme,
}

/// One answer, with the question it belongs to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "about", content = "pick", rename_all = "snake_case")]
pub enum Choice {
    /// The name of an effect.
    Weather(String),
    Theme(Theme),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Outcome {
    #[serde(flatten)]
    pub won: Choice,
    /// How many chose it, and how many voted at all.
    pub votes: u32,
    pub voters: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Open {
    pub about: Subject,
    /// How long it is open. Nothing is said at its end if nobody won.
    pub for_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Soon {
    pub about: Subject,
    pub in_ms: u64,
}

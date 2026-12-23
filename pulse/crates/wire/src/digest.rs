//! Bodies of `digest.*` signals: what chat has been talking about.

use crate::twitch::Origin;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const READY: &str = "digest.ready";
pub const UNAVAILABLE: &str = "digest.unavailable";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Question {
    pub text: String,
    /// The display name of who asked, if that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer: Option<String>,
    /// The message that asked it, if that is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<Origin>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Ready {
    pub summary: String,
    /// Questions chat asked that nobody has answered.
    pub questions: Vec<Question>,
    /// How many messages went into it.
    pub covers: u32,
    /// It left a note of what several people in chat want or share.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub noted: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Unavailable {
    pub why: String,
}

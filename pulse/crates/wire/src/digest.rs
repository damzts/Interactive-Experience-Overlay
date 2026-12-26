//! Bodies of `digest.*` signals: what chat has been talking about.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const READY: &str = "digest.ready";
pub const UNAVAILABLE: &str = "digest.unavailable";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Ready {
    pub summary: String,
    /// How many messages went into it.
    pub covers: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Unavailable {
    pub why: String,
    /// The next one would most likely fail too: no key, no money left for today, or no answer from Claude.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lasts: bool,
}

//! Bodies of `digest.*` signals: what chat has been talking about.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const READY: &str = "digest.ready";
pub const UNAVAILABLE: &str = "digest.unavailable";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Ready {
    pub summary: String,
    /// Questions chat asked that nobody has answered.
    pub questions: Vec<String>,
    /// How many messages went into it.
    pub covers: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Unavailable {
    pub why: String,
}

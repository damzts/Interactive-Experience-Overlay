//! Body of `part.status`: whether the part that says it does its work.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const STATUS: &str = "part.status";

/// Said when it changes. The hub keeps the latest of each part.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Status {
    /// What is wrong, for the host. Nothing when it works. It never quotes what anybody said.
    pub down: Option<String>,
}

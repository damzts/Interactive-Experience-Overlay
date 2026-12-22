//! Bodies of `host.*` signals: what the one trusted person asked for.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const CMD: &str = "host.cmd";
/// What the host's mic picked up. Only the host gate acts on it.
pub const HEARD: &str = "host.heard";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Heard {
    pub text: String,
}

/// `!say hello there` is `cmd: "say"`, `args: "hello there"`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Cmd {
    /// Lowercase, without the `!`.
    pub cmd: String,
    /// The rest of the line, trimmed. Empty if there was none.
    #[serde(default)]
    pub args: String,
}

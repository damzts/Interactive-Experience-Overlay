//! Bodies of `host.*` signals: what the one trusted person asked for.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const CMD: &str = "host.cmd";

/// `!say hello there` is `cmd: "say"`, `args: "hello there"`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Cmd {
    /// Lowercase, without the `!`.
    pub cmd: String,
    /// The rest of the line, trimmed. Empty if there was none.
    #[serde(default)]
    pub args: String,
}

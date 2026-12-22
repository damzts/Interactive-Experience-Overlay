//! Bodies of `host.*` signals: what the one trusted person asked for.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const CMD: &str = "host.cmd";
/// What the host's mic picked up. Only the host gate acts on it.
pub const HEARD: &str = "host.heard";

/// What the host has said so far, while still speaking. It may change, so it is only shown.
pub const HEARING: &str = "host.hearing";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Hearing {
    pub text: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Heard {
    /// Empty if nothing followed `before`.
    pub text: String,
    /// Said while holding the key to talk to her, so it needs no name.
    #[serde(default)]
    pub held: bool,
    /// The sentence goes on in the next one, so this is only shown.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub more: bool,
    /// How the sentence began, if it was cut. Each of these was already heard with `more`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before: Vec<String>,
}

/// What the host says is on now, fit to repeat.
pub const NOW: &str = "host.now";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Now {
    /// Empty when nothing is.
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
    /// The persona the host called by name, unless it is the lead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

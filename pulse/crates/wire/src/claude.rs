//! Bodies of `claude.*` signals: that a model is at work, on what, and what it used. They
//! carry no prompt, no answer and no viewer's name.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const START: &str = "claude.start";
pub const THINKING: &str = "claude.thinking";
pub const DONE: &str = "claude.done";

/// What a call is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Work {
    /// An answer to a viewer.
    Reply,
    /// An answer to the host, which can be made beside a viewer's.
    Answer,
    Digest,
    Banter,
    Session,
}

/// A call began whose thinking can be followed. One `claude.done` ends it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Start {
    pub work: Work,
}

/// What the model is working on now, in a few words of its own, already fit for viewers.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Thinking {
    pub work: Work,
    pub title: String,
}

/// A call or a session ended, well or not, and this is what it used.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Done {
    pub work: Work,
    /// The model that answered. Empty if none did, or if it is not known.
    pub model: String,
    pub input_tokens: u64,
    /// Thinking included.
    pub output_tokens: u64,
    /// Zero where the API does not say.
    pub thinking_tokens: u64,
    /// As the spend caps count it, so a call that was lost counts at its worst case.
    pub usd: f64,
}

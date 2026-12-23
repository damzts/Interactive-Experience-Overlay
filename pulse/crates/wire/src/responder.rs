//! Bodies of `responder.*` signals.

pub use crate::digest::Unavailable;
use crate::twitch::Origin;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const ASKED: &str = "responder.asked";
pub const THINKING: &str = "responder.thinking";
pub const UNAVAILABLE: &str = "responder.unavailable";

/// Somebody works on an answer, to the host or to a viewer. The line with that `line_id` ends it, or a
/// `responder.unavailable` with the same cause.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Thinking {
    pub line_id: String,
    /// The id of whoever will say it.
    pub persona: String,
}

/// A viewer's question that she is making an answer to, already fit to show. The line with that
/// `line_id` answers it, or a `responder.unavailable` with the same cause says that nothing will.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Asked {
    pub line_id: String,
    /// The viewer's display name.
    pub viewer: String,
    pub text: String,
    /// The message. If that is removed, the question must go too.
    pub about: Origin,
}

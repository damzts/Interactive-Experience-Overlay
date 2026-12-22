//! Bodies of `twitch.*` signals.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const CHAT: &str = "twitch.chat";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Chat {
    /// Twitch message id.
    pub id: String,
    /// Channel login the message was sent in.
    pub room: String,
    /// Sender login (lowercase). Can be renamed: never identify someone by it alone.
    pub login: String,
    /// Sender's permanent Twitch id.
    pub user_id: String,
    /// Sender display name.
    pub display: String,
    pub text: String,
    /// When Twitch received it, in unix millis. 0 if unknown.
    #[serde(default)]
    pub at: u64,
    /// `#rrggbb`, if the sender picked one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Badge names such as `moderator`, `subscriber`, `broadcaster`.
    #[serde(default)]
    pub badges: Vec<String>,
    /// `/me` message.
    #[serde(default)]
    pub action: bool,
}

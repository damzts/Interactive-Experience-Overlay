//! Bodies of `twitch.*` signals.

use serde::{Deserialize, Serialize};

pub const CHAT: &str = "twitch.chat";

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Chat {
    /// Twitch message id.
    pub id: String,
    /// Channel login the message was sent in.
    pub room: String,
    /// Sender login (lowercase).
    pub user: String,
    /// Sender display name.
    pub name: String,
    pub text: String,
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

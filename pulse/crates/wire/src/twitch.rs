//! Bodies of `twitch.*` signals.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const CHAT: &str = "twitch.chat";
pub const EVENT: &str = "twitch.event";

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

/// Something Twitch announced in the channel.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Event {
    /// Twitch message id.
    pub id: String,
    /// Channel login it happened in.
    pub room: String,
    /// When Twitch announced it, in unix millis. 0 if unknown.
    #[serde(default)]
    pub at: u64,
    #[serde(flatten)]
    pub what: Happening,
}

/// The name of the event is in `kind`, next to its own fields.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Happening {
    Sub {
        who: User,
    },
    Resub {
        who: User,
        /// All the months they have subscribed, not only the ones in a row.
        months: u32,
    },
    /// One sub for one viewer. The gifts of a `gift_bomb` are not told one by one.
    Gift {
        /// Absent when the giver chose to be anonymous.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<User>,
        to: User,
    },
    /// Subs for viewers that Twitch picks.
    GiftBomb {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<User>,
        count: u32,
    },
    Raid {
        from: User,
        viewers: u32,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct User {
    /// Permanent Twitch id.
    pub user_id: String,
    /// Lowercase, and can be renamed.
    pub login: String,
    pub display: String,
}

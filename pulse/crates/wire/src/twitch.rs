//! Bodies of `twitch.*` signals.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const CHAT: &str = "twitch.chat";
/// Chat of an account that the owner ignores, to be shown and nothing else.
pub const IGNORED: &str = "twitch.ignored";
pub const EVENT: &str = "twitch.event";
pub const REMOVED: &str = "twitch.removed";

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
    pub display: String,
    pub text: String,
    /// The Twitch emotes in `text`, in order: the first character of each and the one after it,
    /// counted in characters. Emotes from 7TV or BTTV are not among them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub emotes: Vec<(usize, usize)>,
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

impl Chat {
    pub fn origin(&self) -> Origin {
        Origin { id: self.id.clone(), user_id: self.user_id.clone() }
    }

    /// Whether it is for Pulse or for a bot, like `!vote`, `!1` and `!so @name`. "!!!" is not.
    pub fn is_command(&self) -> bool {
        self.text.strip_prefix('!').is_some_and(|rest| rest.starts_with(char::is_alphanumeric))
    }

    /// The text without its emotes, for whoever says it or reads it.
    pub fn words(&self) -> String {
        let shown = |at| !self.emotes.iter().any(|&(start, end)| (start..end).contains(&at));
        let text: String = self.text.chars().enumerate().filter(|&(at, _)| shown(at)).map(|(_, c)| c).collect();
        text.trim().into()
    }
}

/// The message that something was made from, so that it can go when the message does.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Origin {
    /// Twitch message id.
    pub id: String,
    /// The sender's permanent Twitch id.
    pub user_id: String,
}

/// Chat that a moderator took away. Whoever still holds it must forget it.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Removed {
    /// One message.
    Message { id: String },
    /// All that one viewer wrote so far, after a timeout or a ban.
    Viewer { user_id: String },
    /// The whole chat.
    All,
}

impl Removed {
    pub fn covers(&self, origin: &Origin) -> bool {
        match self {
            Self::Message { id } => *id == origin.id,
            Self::Viewer { user_id } => *user_id == origin.user_id,
            Self::All => true,
        }
    }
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
    Follow {
        who: User,
    },
    /// More followers at once than anybody could greet by name, as follow bots bring. They are
    /// not told one by one.
    Follows {
        count: u32,
    },
}

impl Happening {
    /// Who did it. Nothing for an anonymous giver, and for a crowd.
    pub fn by(&self) -> Option<&User> {
        match self {
            Self::Sub { who } | Self::Resub { who, .. } | Self::Follow { who } => Some(who),
            Self::Gift { from, .. } | Self::GiftBomb { from, .. } => from.as_ref(),
            Self::Raid { from, .. } => Some(from),
            Self::Follows { .. } => None,
        }
    }

    /// Which kind of news it is, and its size if that kind has one: months, subs or viewers. Whoever reacts to events
    /// asks here, so that all of them mean the same. A first month is a sub, and a bomb of one is a gift.
    pub fn alert(&self) -> (Alert, Option<u32>) {
        match self {
            Self::Follow { .. } | Self::Follows { .. } => (Alert::Follow, None),
            Self::Resub { months, .. } if *months > 1 => (Alert::Resub, Some(*months)),
            Self::Sub { .. } | Self::Resub { .. } => (Alert::Sub, None),
            Self::Gift { .. } | Self::GiftBomb { count: 1, .. } => (Alert::Gift, None),
            Self::GiftBomb { count, .. } => (Alert::Gifts, Some(*count)),
            Self::Raid { viewers, .. } => (Alert::Raid, Some(*viewers)),
        }
    }
}

/// What the owner can set up by itself in `[events]`, the smallest news first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Alert {
    /// One new follower, or a crowd.
    Follow,
    Sub,
    Resub,
    Gift,
    Gifts,
    Raid,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct User {
    /// Permanent Twitch id.
    pub user_id: String,
    /// Lowercase, and can be renamed.
    pub login: String,
    pub display: String,
}

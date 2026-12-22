//! Bodies of `persona.*` signals. Sources offer lines, the mouth alone commits to them.

use crate::twitch::Origin;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const OFFER_ATTENTION: &str = "persona.offer.attention";
pub const OFFER_DIGEST: &str = "persona.offer.digest";
pub const OFFER_REPLY: &str = "persona.offer.reply";
pub const OFFER_READ: &str = "persona.offer.read";
pub const OFFER_THOUGHT: &str = "persona.offer.thought";
pub const OFFER_BANTER: &str = "persona.offer.banter";
pub const SPEAK: &str = "persona.speak";
pub const DONE: &str = "persona.done";

/// The persona under `[persona]`. The others go by the name of their table under `[cast]`.
pub const LEAD: &str = "main";

/// How urgent a line is, lowest first. The topic of an offer carries it, so a pass can
/// reserve a kind for one node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The personas among themselves. Plays only in silence.
    Banter,
    /// Filler. Plays only in silence.
    Thought,
    Read,
    Reply,
    /// The recap of chat. Rare, so it goes ahead of single replies.
    Digest,
    Attention,
}

impl Kind {
    pub fn from_offer_topic(topic: &str) -> Option<Self> {
        match topic {
            OFFER_ATTENTION => Some(Self::Attention),
            OFFER_REPLY => Some(Self::Reply),
            OFFER_DIGEST => Some(Self::Digest),
            OFFER_READ => Some(Self::Read),
            OFFER_THOUGHT => Some(Self::Thought),
            OFFER_BANTER => Some(Self::Banter),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Mood {
    #[default]
    Neutral,
    Happy,
    Sad,
    Excited,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Offer {
    pub line_id: String,
    pub text: String,
    /// Who says it. Nobody named means the lead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<String>,
    #[serde(default)]
    pub mood: Mood,
    /// The chat message it repeats or answers. If that is removed, a line that waits is dropped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<Origin>,
}

/// The commit: this line is being said now.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Speak {
    pub persona: String,
    pub line_id: String,
    pub text: String,
    pub kind: Kind,
    pub mood: Mood,
    /// How long the line stays up.
    pub est_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Spoken,
    Dropped,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Done {
    pub persona: String,
    pub line_id: String,
    pub outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

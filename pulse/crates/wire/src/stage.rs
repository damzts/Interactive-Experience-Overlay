//! The stage is what viewers see: a set of props keyed by id. These are the
//! bodies of the reserved `stage.*` topics, the only topics the hub interprets.
//! A prop says which area it belongs to, and the page decides where that area is.

use crate::persona::{Kind, Mood};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

pub const PUT: &str = "stage.put";
pub const REMOVE: &str = "stage.remove";
pub const CLEAR: &str = "stage.clear";

/// The parts of the picture, back to front.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    /// The whole stage, behind everything that is being read. The only area where a prop
    /// chooses its own place.
    #[default]
    Sky,
    /// Lines in a column, the newest last.
    Chat,
    Persona,
    Caption,
    /// News that stays up for a while, such as a session and its result.
    Board,
    /// The window she has open.
    Desk,
}

/// Where a prop sits and how big it is, in percent of the `sky` area.
#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct Place {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub h: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct TextProps {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The chat message it shows, so that a window about it can point there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
    #[serde(flatten)]
    pub place: Place,
}

/// What the persona is saying.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct CaptionProps {
    pub text: String,
    /// The kind of line, so a page can style a thought apart from a reply.
    pub tone: Kind,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, JsonSchema)]
pub struct ImageProps {
    /// A path under `/media/` or `/cue/` on the hub.
    pub src: String,
    #[serde(flatten)]
    pub place: Place,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AvatarProps {
    pub mood: Mood,
    pub talking: bool,
    /// Works on an answer, and only looks in from the edge.
    #[serde(default)]
    pub thinking: bool,
    /// A picture under `/media/`. Without one the page draws its own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub src: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CardTone {
    #[default]
    Working,
    /// Somebody is needed: the host, or chat in a vote.
    Asks,
    Done,
    Failed,
}

/// A piece of news: who, what, and where it stands.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CardProps {
    pub title: String,
    pub text: String,
    pub note: String,
    pub tone: CardTone,
    /// For a text too long to show at once: how long it takes to scroll by.
    #[serde(default)]
    pub scroll_seconds: Option<u64>,
}

/// A job that is away, as a tag on the place that it left by. Where that place is not, it is the card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TagProps {
    /// The place, by name.
    pub on: String,
    /// How much of its limit is used, from 0 to 1, if that is known.
    #[serde(default)]
    pub used: Option<f64>,
    #[serde(flatten)]
    pub card: CardProps,
}

/// What was used so far, as a dial at the place `on`. Where that place is not, it is the card.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MeterProps {
    /// The place, by name.
    pub on: String,
    pub usd: f64,
    /// The same in a few letters, or nothing if it cost nothing.
    pub cost: String,
    pub tokens: String,
    #[serde(flatten)]
    pub card: CardProps,
}

/// The light at the place `on`. It is lit for as long as it is there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LampProps {
    pub on: String,
}

/// One of the signs of a question to chat: the question itself, or one of its answers. An answer is also a
/// place, with the id of its prop as its name.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SignProps {
    /// The place it hangs from, by name.
    pub on: String,
    /// What to type for an answer.
    pub title: String,
    pub text: String,
    pub note: String,
    pub tone: CardTone,
    /// Which answer it is, from 1. 0 is the question.
    pub at: usize,
    /// How many answers there are.
    pub of: usize,
    /// How many chose it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count: Option<u32>,
}

/// Something she has open, for as long as she works on it. It holds text and nothing else.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WindowProps {
    pub title: String,
    pub text: String,
    /// What she is doing with it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The chat message it is about. If a line with it is on screen, her cursor picks that first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

/// A message of chat, or somebody of a raid, as a bird. It says nothing of who that is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BirdProps {
    /// The place it sits on, by name.
    pub on: String,
    /// Which message it stands for, counted from the start. With another one it hops.
    pub message: u64,
    /// Its turn in a flock, from 0, because they land one after the other.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<u32>,
}

/// Something that happens in the world. The hub takes it away when it is over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EffectProps {
    /// Its name in `world/effects.toml`, by which the page finds its file.
    pub effect: String,
}

/// How the whole overlay looks: a stylesheet in `world/themes/`, or `plain` for none. A closed
/// list, because the name becomes part of an address.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    Plain,
    SignalGhost,
    AmberTerminal,
    FrutigerAero,
}

impl Theme {
    pub const ALL: [Self; 4] = [Self::Plain, Self::SignalGhost, Self::AmberTerminal, Self::FrutigerAero];

    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::SignalGhost => "signal-ghost",
            Self::AmberTerminal => "amber-terminal",
            Self::FrutigerAero => "frutiger-aero",
        }
    }

    /// The theme called that, typed or spoken: `Amber terminal.` is `amber-terminal`.
    pub fn named(text: &str) -> Option<Self> {
        let words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
        let name = words.collect::<Vec<_>>().join("-").to_lowercase();
        Self::ALL.into_iter().find(|theme| theme.name() == name)
    }
}

/// The look of every page, whichever area it shows.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ThemeProps {
    pub name: Theme,
}

/// Create or update a prop. Props merge: send only what changed, and `null` unsets a key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Put {
    pub id: String,
    pub kind: String,
    /// Unset keeps what the prop had, and is `sky` for a new one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area: Option<Area>,
    #[serde(default)]
    pub props: Map<String, Value>,
    /// Higher draws on top within its area, or later in a column. Unset keeps what the prop had.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<i32>,
    /// The hub removes the prop after this many millis. Unset keeps the current
    /// deadline, `null` clears it.
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub ttl_ms: Option<Option<u64>>,
}

/// Tells an explicit `null` apart from a missing key.
fn present<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Option<u64>>, D::Error> {
    Option::<u64>::deserialize(d).map(Some)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Remove {
    pub id: String,
}

/// As published by the hub: exactly which props went.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Clear {
    #[serde(default)]
    pub ids: Vec<String>,
}

/// One prop in a snapshot. A snapshot lists them bottom to top.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Prop {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub area: Area,
    pub props: Map<String, Value>,
    pub z: i32,
    pub owner: String,
    /// Unix millis, so a page can animate the exit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}

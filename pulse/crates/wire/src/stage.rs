//! The stage is what viewers see: a set of props keyed by id. These are the
//! bodies of the reserved `stage.*` topics, the only topics the hub interprets.
//! The kind of a prop is a fact, and says what is true now. How that looks, and where, is up to the page.

use crate::{
    claude::Work,
    persona::{Kind, Mood},
};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

pub const PUT: &str = "stage.put";
pub const REMOVE: &str = "stage.remove";
pub const CLEAR: &str = "stage.clear";

/// A message of chat.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct MessageProps {
    pub name: String,
    pub text: String,
    /// Of the name on Twitch. Without one it is up to the theme.
    pub color: Option<String>,
    /// Its id, so that a question can point to it.
    pub about: String,
}

/// That chat is alive. It never says who wrote or what.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CrowdProps {
    /// How many came so far.
    pub messages: u64,
}

/// Who is in chat. It names nobody.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChatProps {
    /// How many wrote in the last minutes.
    pub viewers: u32,
}

/// Whether anybody on stream talks.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VoiceProps {
    /// Nothing is being said, and nothing waits to be.
    pub quiet: bool,
}

/// What could be read aloud. It says neither who wrote nor what.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ReaderProps {
    /// New messages that are fit to say. It is 0 while the newest may not be read, because its viewer or the personas rest.
    pub waiting: u32,
}

/// The hub itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlowProps {
    /// Who said something since the hub started, by name.
    pub nodes: Vec<FlowNode>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FlowNode {
    pub who: String,
    /// What it said in the last seconds. It may be nothing.
    pub count: u32,
}

/// What stays of an evening, as counts. They only go up, and name nobody.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EveningProps {
    /// New subs, months that were renewed, and each gift.
    pub subs: u32,
    pub follows: u32,
    pub raids: u32,
    /// Sessions and tasks that were done.
    pub jobs: u32,
    /// Those that somebody won.
    pub votes: u32,
}

/// People who came together from another channel.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RaidProps {
    pub viewers: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VoteState {
    #[default]
    Open,
    /// One answer won.
    Done,
    /// Too few voted.
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Answer {
    /// What to type for it.
    pub call: String,
    pub text: String,
    pub count: u32,
    pub won: bool,
}

/// A question to chat, and then its result.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct VoteProps {
    pub question: String,
    /// How to answer, and then what came out.
    pub text: String,
    /// The time left, in words.
    pub note: String,
    pub seconds_left: u64,
    pub state: VoteState,
    pub answers: Vec<Answer>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    /// Nobody works on it yet.
    #[default]
    Starting,
    Working,
    Done,
    Failed,
}

/// A session or a task.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct JobProps {
    pub who: String,
    /// What was asked, and then what came of it.
    pub what: String,
    /// The step it is on.
    pub note: String,
    pub state: JobState,
    /// How much of its limit is used, from 0 to 1, if that is known.
    pub used: Option<f64>,
    /// How long it takes to read `what`, if that is too long to show at once.
    pub read_seconds: Option<u64>,
}

/// Claude works on something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkProps {
    pub work: Work,
    /// These three are empty when viewers learn only that it works.
    pub title: String,
    /// What it thinks about.
    pub text: String,
    pub note: String,
}

/// What was used since the hub started.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UsageProps {
    pub usd: f64,
    /// The same in a few letters, or nothing if it cost nothing.
    pub cost: String,
    pub tokens: String,
    pub title: String,
    /// How many calls there were.
    #[serde(default)]
    pub count: u64,
    /// The same in words, and their tokens.
    #[serde(default)]
    pub calls: String,
    /// What the last one cost, or nothing if that is not more than nothing or is all of it.
    #[serde(default)]
    pub last: String,
    /// All of it in one sentence.
    pub text: String,
}

/// The viewer's question that is being answered.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct QuestionProps {
    pub title: String,
    pub text: String,
    /// What is being thought about it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// The `about` of its message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<String>,
}

/// A persona, among all that there are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Who {
    pub id: String,
    /// What viewers call it.
    pub name: String,
    /// The ids of all personas, always in the same order.
    #[serde(default)]
    pub cast: Vec<String>,
}

/// All personas, whether they do something or not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CastProps {
    /// Always in the same order, the main one first.
    pub personas: Vec<Member>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Member {
    pub id: String,
    /// What viewers call it.
    pub name: String,
    /// A picture under `/media/`, for the time in which it does nothing.
    pub src: Option<String>,
}

/// A persona who talks, or works on an answer.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct SpeakerProps {
    pub mood: Mood,
    pub talking: bool,
    /// A picture under `/media/`. Without one only the words are shown. `null` takes away that of the line before.
    #[serde(default)]
    pub src: Option<String>,
    #[serde(default)]
    pub who: Option<Who>,
}

/// What somebody says.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "by", rename_all = "snake_case")]
pub enum CaptionProps {
    Persona {
        text: String,
        /// The kind of line, so that a thought can look apart from a reply.
        tone: Kind,
        /// Whose line it is. `null` takes away that of the line before, because all lines share one prop.
        #[serde(default)]
        who: Option<Who>,
    },
    Host {
        text: String,
        /// The host says something newer.
        past: bool,
    },
}

/// A hint for viewers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NoticeProps {
    pub title: String,
    pub text: String,
    /// It is about something that will not wait.
    pub soon: bool,
}

/// What is on, as the host says it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NowProps {
    pub text: String,
    /// When the host said it, in milliseconds of 1970.
    pub since: u64,
}

/// Something that happens in the world. The hub takes it away when it is over.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EffectProps {
    /// Its name in `world/effects.toml`, by which the page finds its file.
    pub effect: String,
    /// How many people, gifts or months are behind it so far, if that is known. It may grow while the effect is on.
    pub size: Option<u32>,
}

/// The name of how the whole overlay looks: a stylesheet in `themes/`, or `plain` for none. It has only small letters and
/// single `-`, because it becomes part of an address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "String", into = "String")]
#[schemars(with = "String")]
pub struct Theme(String);

impl Theme {
    pub fn name(&self) -> &str {
        &self.0
    }
}

impl Default for Theme {
    fn default() -> Self {
        Self("plain".into())
    }
}

impl TryFrom<String> for Theme {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        let is_word = |word: &str| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase());
        if name.split('-').all(is_word) { Ok(Self(name)) } else { Err("a theme has a name of small letters and `-`") }
    }
}

impl From<Theme> for String {
    fn from(theme: Theme) -> Self {
        theme.0
    }
}

/// The look of every page, whichever part it shows.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct ThemeProps {
    pub name: Theme,
}

/// Create or update a prop. Props merge: send only what changed, and `null` unsets a key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Put {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub props: Map<String, Value>,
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

/// One prop in a snapshot. A snapshot lists them in the order in which they came.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Prop {
    pub id: String,
    pub kind: String,
    pub props: Map<String, Value>,
    pub owner: String,
    /// Unix millis, so a page can animate the exit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}

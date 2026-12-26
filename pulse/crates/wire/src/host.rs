//! Bodies of `host.*` signals: what the one trusted person asked for.

use crate::Signal;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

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

/// What can be asked of a feature. Names of effects, themes and agents are in `args`, so none of them is here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Command {
    Say,
    Shush,
    Clear,
    Read,
    Idle,
    Hint,
    Theme,
    Vote,
    Effect,
    Digest,
    Forget,
    Remember,
    Tidy,
    Talk,
    Now,
    Session,
    Task,
    Round,
    Cancel,
    /// Any other word. A program or a rule of the owner may hear it.
    #[serde(untagged)]
    Other(String),
}

impl Command {
    /// The word that is typed after the `!`.
    pub fn word(&self) -> String {
        serde_json::to_value(self).ok().and_then(|word| Some(word.as_str()?.into())).unwrap_or_default()
    }

    /// The command with this word, which is in small letters.
    pub fn named(word: &str) -> Self {
        serde_json::from_value(word.into()).unwrap_or_else(|_| Self::Other(word.into()))
    }
}

/// The node that passes on what the host types and says.
pub const GATE: &str = "host-gate";

// A feature can do what it hears here. `do.effect` is missing, because `world.ask` is that.
pub const DO_SAY: &str = "do.say";
pub const DO_SHUSH: &str = "do.shush";
pub const DO_CLEAR: &str = "do.clear";
pub const DO_READ: &str = "do.read";
pub const DO_IDLE: &str = "do.idle";
pub const DO_HINT: &str = "do.hint";
pub const DO_THEME: &str = "do.theme";
pub const DO_VOTE: &str = "do.vote";
pub const DO_DIGEST: &str = "do.digest";
pub const DO_FORGET: &str = "do.forget";
pub const DO_REMEMBER: &str = "do.remember";
pub const DO_TIDY: &str = "do.tidy";
pub const DO_TALK: &str = "do.talk";
pub const DO_NOW: &str = "do.now";
pub const DO_SESSION: &str = "do.session";
pub const DO_TASK: &str = "do.task";
pub const DO_ROUND: &str = "do.round";
pub const DO_CANCEL: &str = "do.cancel";

/// `!say hello there` is `args: "hello there"` on `do.say`.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Order {
    /// The rest of the line, trimmed. Empty if there was none.
    #[serde(default)]
    pub args: String,
    /// The id of the persona that the host called by name. Only `talk` has it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// A command and what goes with it.
#[derive(Debug, Clone, PartialEq)]
pub struct Cmd {
    pub cmd: Command,
    pub args: String,
    pub to: Option<String>,
}

impl Cmd {
    /// A command as it is typed: `!say hello there`.
    pub fn typed(line: &str) -> Option<Self> {
        let line = line.strip_prefix('!')?;
        let (name, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        named.then(|| Self { cmd: Command::named(&name.to_ascii_lowercase()), args: args.trim().into(), to: None })
    }

    /// The command in a `do.*` signal. Without a body nothing goes with it.
    pub fn of(sig: &Signal) -> Option<Self> {
        let cmd = Command::named(sig.topic.strip_prefix("do.")?);
        let Order { args, to } = if sig.body.is_null() { Order::default() } else { sig.read()? };
        Some(Self { cmd, args, to })
    }

    pub fn topic(&self) -> String {
        format!("do.{}", self.cmd.word())
    }

    pub fn order(self) -> Order {
        Order { args: self.args, to: self.to }
    }
}

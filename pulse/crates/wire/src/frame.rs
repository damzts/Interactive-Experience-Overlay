use crate::signal::Signal;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Node → hub.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Up {
    /// Must be the first frame.
    Join {
        v: u8,
        who: String,
        #[serde(default)]
        key: Option<String>,
        /// Topic patterns to hear (`*` = one segment, trailing `**` = the rest).
        #[serde(default)]
        hear: Vec<String>,
        /// Replay everything after this point first.
        #[serde(default)]
        resume: Option<Resume>,
        /// Send the current stage before going live.
        #[serde(default)]
        stage: bool,
    },
    Say {
        topic: String,
        #[serde(default)]
        body: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        re: Option<u64>,
        /// Echoed back in `ack`/`nope` so a node can match replies to sends.
        #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
        tag: Option<String>,
    },
}

/// Where a node stopped listening. `n` only means something within one hub boot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resume {
    pub epoch: String,
    pub n: u64,
}

/// Hub → node.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Down {
    Ready {
        who: String,
        n: u64,
        /// Random per hub boot. Send it back to resume.
        epoch: String,
        /// Oldest `n` that can still be replayed.
        oldest: u64,
        /// Subscriptions in effect.
        hear: Vec<String>,
        /// Subscriptions asked for that the pass does not allow.
        denied: Vec<String>,
    },
    /// Drop what you believe about the stage; a snapshot follows.
    Reset {
        n: u64,
    },
    /// All props currently on stage, as of `n`.
    Stage {
        n: u64,
        props: Value,
    },
    Signal(Signal),
    Ack {
        #[serde(rename = "ref")]
        tag: String,
        n: u64,
    },
    Nope {
        #[serde(default, rename = "ref", skip_serializing_if = "Option::is_none")]
        tag: Option<String>,
        code: Code,
        why: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    /// Bad frame, or first frame was not `join`.
    Protocol,
    /// Unsupported `v`.
    Version,
    /// Unknown who or wrong key, or topic outside the pass.
    Denied,
    BadTopic,
    BadBody,
    /// `re` chain too long, or one cause with too many descendants.
    Loop,
    /// `re` names a signal the hub does not hold.
    BadRef,
    /// Publishing faster than the pass allows.
    Throttled,
    /// Node fell behind; rejoin with `resume`.
    Lagged,
}

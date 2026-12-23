use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

/// One message. The hub stamps `n`, `at`, `from`, `root` and `depth`; senders only
/// choose `topic`, `body` and optionally `re`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Signal {
    /// Position in the hub's total order. Gap-free, starts at 1.
    pub n: u64,
    /// Unix millis.
    pub at: u64,
    /// `<origin>.<noun>[.<verb>]`, e.g. `twitch.chat`, `stage.put`, `viewer.click`.
    pub topic: String,
    /// Who said it. Taken from the verified join, never from the sender's frame.
    pub from: String,
    /// The signal this one answers (`n` of another signal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub re: Option<u64>,
    /// `n` of the first cause of this chain; its own `n` when it has no cause.
    #[serde(default)]
    pub root: u64,
    /// Length of the `re` chain behind this signal. The hub refuses runaway loops.
    #[serde(default)]
    pub depth: u8,
    #[serde(default)]
    pub body: Value,
}

impl Signal {
    /// The body as a `T`, or nothing if it is none. A program with a pass may send anything.
    pub fn read<T: DeserializeOwned>(&self) -> Option<T> {
        T::deserialize(&self.body).ok()
    }
}

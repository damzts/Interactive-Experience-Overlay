//! The stage is what viewers see: a set of props keyed by id. These are the
//! bodies of the reserved `stage.*` topics, the only topics the hub interprets.
//! `x`, `y`, `w`, `h` in props are percent of the stage.

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

pub const PUT: &str = "stage.put";
pub const REMOVE: &str = "stage.remove";
pub const CLEAR: &str = "stage.clear";

/// Prop kinds a face knows how to draw. Others are stored and shown by nobody.
pub const KINDS: [&str; 4] = ["text", "caption", "image", "avatar"];

/// Create or update a prop. Props merge: send only what changed, and `null` unsets a key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Put {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub props: Map<String, Value>,
    /// Higher draws on top. Unset keeps what the prop had.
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
    pub props: Map<String, Value>,
    pub z: i32,
    pub owner: String,
    /// Unix millis, so a face can animate the exit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
}

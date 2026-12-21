//! The stage is what viewers see: a set of props keyed by id. These are the
//! bodies of the reserved `stage.*` topics, the only topics the hub interprets.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub const PUT: &str = "stage.put";
pub const REMOVE: &str = "stage.remove";
pub const CLEAR: &str = "stage.clear";

/// Create or update a prop. Props merge: send only what changed.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Put {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub props: Map<String, Value>,
    /// Ask the reaper to remove it after this many millis. The stage itself ignores it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl_ms: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Remove {
    pub id: String,
}

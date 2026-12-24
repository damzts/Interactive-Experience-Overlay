//! Bodies of `cue.*` signals: things to play now. They are live only, never replayed.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const AUDIO: &str = "cue.audio";
pub const STOP: &str = "cue.stop";

/// The sound of a line, ready to play.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Audio {
    pub line_id: String,
    /// A path under `/cue/` on the hub.
    pub url: String,
    /// Read from the file itself, so whoever paces on it is exact.
    pub duration_ms: u64,
    /// From 0 to 1, where 1 is as loud as the clip is.
    pub volume: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Stop {
    pub line_id: String,
}

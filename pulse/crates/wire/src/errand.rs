//! Bodies of `errand.*` signals. They carry only an id: what was asked, and what the agent
//! said, stay on the host's own screen.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const START: &str = "errand.start";
pub const NEED: &str = "errand.need";
pub const DONE: &str = "errand.done";
pub const FAILED: &str = "errand.failed";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Errand {
    pub id: String,
}

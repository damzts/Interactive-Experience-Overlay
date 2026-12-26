//! Bodies of `session.*` and `task.*` signals. They carry only an id: what was asked, and what
//! came of it, stay on the host's own screen.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const SESSION_START: &str = "session.start";
pub const SESSION_DONE: &str = "session.done";
pub const SESSION_FAILED: &str = "session.failed";
/// The pull request of a session was merged. That can be long after its end.
pub const SESSION_MERGED: &str = "session.merged";
pub const TASK_START: &str = "task.start";
pub const TASK_DONE: &str = "task.done";
pub const TASK_FAILED: &str = "task.failed";
/// As [`SESSION_MERGED`], of a task.
pub const TASK_MERGED: &str = "task.merged";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, JsonSchema)]
pub struct Job {
    pub id: String,
}

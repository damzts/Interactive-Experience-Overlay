//! Fires the routine that the owner made once on claude.ai, which does a task on their Claude
//! subscription.

use crate::{
    github::{Pull, http},
    job::Unstarted,
};
use pulse_settings::jobs::TaskTable;
use serde::Deserialize;
use serde_json::json;

const API: &str = "https://api.anthropic.com";
/// Starts the line, in what Claude opens, by which it is found. `task-routine.md` asks for it.
const MARK: &str = "Task id:";

#[derive(Clone)]
pub struct Routine {
    http: reqwest::Client,
    api: String,
    id: String,
    token: String,
    base: String,
    instructions: String,
}

#[derive(Deserialize)]
struct Fired {
    claude_code_session_id: String,
}

impl Routine {
    /// `base` is the branch that tasks start from.
    pub fn of(table: &TaskTable, base: &str) -> Result<Self, String> {
        Ok(Self {
            http: http()?,
            api: API.into(),
            id: table.routine.clone(),
            token: table.routine_token.reveal().unwrap_or_default().into(),
            base: base.into(),
            instructions: table.instructions.trim().into(),
        })
    }

    /// Sends everything to `url` instead, for tests.
    pub fn at(self, url: &str) -> Self {
        Self { api: url.into(), ..self }
    }

    /// Starts the task, or another round on `pull`, and returns the id of its page on claude.ai. It is
    /// asked for once, because each request starts one.
    pub async fn fire(&self, id: &str, goal: &str, pull: Option<&Pull>) -> Result<String, Unstarted> {
        let no = |why: String, may_run| Unstarted { why: format!("firing the routine failed: {why}"), may_run };
        let request = self
            .http
            .post(format!("{}/v1/claude_code/routines/{}/fire", self.api, self.id))
            .bearer_auth(&self.token)
            .header("anthropic-version", "2023-06-01")
            .header("anthropic-beta", "experimental-cc-routine-2026-04-01")
            .header("content-type", "application/json")
            .body(json!({"text": self.brief(id, goal, pull)}).to_string());
        let answer = request.send().await.map_err(|e| no(e.to_string(), !e.is_connect()))?;
        let status = answer.status();
        if !status.is_success() {
            let why: String = answer.text().await.unwrap_or_default().chars().take(300).collect();
            return Err(no(format!("{status} {why}"), !status.is_client_error()));
        }
        let body = answer.bytes().await.map_err(|e| no(e.to_string(), true))?;
        let fired: Fired = serde_json::from_slice(&body).map_err(|e| no(e.to_string(), true))?;
        Ok(fired.claude_code_session_id)
    }

    /// What the routine's saved prompt does not know.
    fn brief(&self, id: &str, goal: &str, pull: Option<&Pull>) -> String {
        let how = match self.instructions.as_str() {
            "" => String::new(),
            how => format!("How to work: {how}\n"),
        };
        let pull = pull.map_or_else(String::new, |pull| {
            format!("Continue the pull request: {}, on the branch {}\n", pull.number, pull.branch())
        });
        format!("{MARK} {id}\nStart from the branch: {}\n{pull}{how}The owner asks: {goal}", self.base)
    }
}

/// Where the owner sees a task.
pub fn page(session: &str) -> String {
    format!("https://claude.ai/code/{session}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_prompt_reads_the_task_and_asks_for_the_mark() {
        let prompt = include_str!("../../../task-routine.md");
        assert!(prompt.contains("routine-fire-payload") && prompt.contains(&format!("`{MARK} ")));
    }
}

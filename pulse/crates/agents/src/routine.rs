//! Errands on the owner's Claude subscription. A routine that the owner made once on claude.ai is
//! fired for each. Nothing tells a program how such a session goes, so the errand is over when a
//! pull request or issue with its id shows up on GitHub.

use crate::cloud::{PREBUILT, Progress, Step, Task, Unstarted};
use pulse_core::config::{Errand, Opens};
use pulse_link::unix_ms;
use regex::Regex;
use serde::Deserialize;
use serde_json::json;
use std::time::Duration;

const ANTHROPIC: &str = "https://api.anthropic.com";
const GITHUB: &str = "https://api.github.com";
/// Starts the line, in what the agent opens, by which it is found. `errand-routine.md` asks for it.
const MARK: &str = "Errand id:";
/// Nothing says that a session failed, so after this long it counts as failed.
const GIVE_UP_MS: u64 = 2 * 60 * 60_000;

#[derive(Clone)]
pub struct Routine {
    http: reqwest::Client,
    anthropic: String,
    github: String,
    id: String,
    token: String,
    github_token: String,
    /// `owner/name`
    repo: String,
}

#[derive(Deserialize)]
struct Fired {
    claude_code_session_id: String,
}

/// A pull request or an issue. GitHub lists both as issues.
#[derive(Deserialize)]
struct Opened {
    number: u64,
    title: String,
    body: Option<String>,
    pull_request: Option<serde::de::IgnoredAny>,
}

impl Routine {
    /// `None` if the config names no routine.
    pub fn of(config: &Errand) -> Result<Option<Self>, String> {
        let id = config.routine.as_ref().filter(|id| !id.is_empty());
        let (Some(id), Some(token)) = (id, config.routine_token.reveal()) else { return Ok(None) };
        let repo = config.on_github().ok_or("[errand] `repo` is not on github.com")?;
        // It follows no redirect, so that a token goes only where it belongs.
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(60))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent("pulse")
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Some(Self {
            http,
            anthropic: ANTHROPIC.into(),
            github: GITHUB.into(),
            id: id.clone(),
            token: token.into(),
            github_token: config.github_token.reveal().unwrap_or_default().into(),
            repo: repo.into(),
        }))
    }

    /// Sends everything to `url` instead, for tests.
    pub fn at(mut self, url: &str) -> Self {
        (self.anthropic, self.github) = (url.into(), url.into());
        self
    }

    /// Starts a session and returns its id. It is asked for once, because each request starts one.
    pub async fn fire(&self, config: &Errand, task: &Task) -> Result<String, Unstarted> {
        let no = |why: String, may_run| Unstarted { why: format!("firing the routine failed: {why}"), may_run };
        let request = self
            .http
            .post(format!("{}/v1/claude_code/routines/{}/fire", self.anthropic, self.id))
            .bearer_auth(&self.token)
            .header("anthropic-version", "2023-06-01")
            .header("anthropic-beta", "experimental-cc-routine-2026-04-01")
            .header("content-type", "application/json")
            .body(json!({"text": brief(config, task)}).to_string());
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

    pub async fn progress(&self, errand: &str, began: u64) -> Result<Progress, String> {
        let late = unix_ms().saturating_sub(began) > GIVE_UP_MS;
        // A look that failed does not say that nothing is there.
        Ok(match self.opened(errand).await? {
            Some(done) => done,
            None if late => Progress::Failed("it opened nothing in two hours. Look at its page".into()),
            None => Progress::Working(Step::Other),
        })
    }

    /// What the errand opened. Nobody else knows its id before that, so the oldest one is its own.
    async fn opened(&self, errand: &str) -> Result<Option<Progress>, String> {
        let fail = |e: reqwest::Error| format!("looking on GitHub failed: {e}");
        let list = "state=all&sort=created&direction=desc&per_page=50";
        let request = self
            .http
            .get(format!("{}/repos/{}/issues?{list}", self.github, self.repo))
            .bearer_auth(&self.github_token)
            .header("accept", "application/vnd.github+json");
        let answer = request.send().await.and_then(|a| a.error_for_status()).map_err(fail)?;
        // A redirect is no error to `error_for_status`.
        if !answer.status().is_success() {
            return Err(format!("looking on GitHub failed: {}. Was the repository renamed?", answer.status()));
        }
        let body = answer.bytes().await.map_err(fail)?;
        let all: Vec<Opened> = serde_json::from_slice(&body).map_err(|e| format!("GitHub's answer is odd: {e}"))?;
        let own = all.into_iter().rfind(|o| o.body.as_ref().is_some_and(|b| b.contains(errand)));
        Ok(own.map(|own| {
            let path = if own.pull_request.is_some() { "pull" } else { "issues" };
            // The link goes first, because the text may name others.
            let link = format!("https://github.com/{}/{path}/{}", self.repo, own.number);
            let text = unmarked(&own.body.unwrap_or_default(), errand);
            let report = format!("{link}\n{}", text.trim());
            Progress::Finished { report, on_stream: own.title }
        }))
    }
}

/// The text without the errand's id, which agents like to write in bold or as code.
fn unmarked(text: &str, errand: &str) -> String {
    let mark = format!(r"(?i)[*_`]*errand id[*_`: ]*{}[*_`]*", regex::escape(errand));
    Regex::new(&mark).map_or_else(|_| text.into(), |mark| mark.replace_all(text, "").into())
}

/// What the routine's saved prompt does not know: who does this errand, how, and what it is.
fn brief(config: &Errand, task: &Task) -> String {
    let mut brief = format!("{MARK} {}\nStart from the branch: {}\n", task.id, config.base);
    if let Some(agent) = config.agents.get(&task.agent) {
        let opens: Vec<&str> = agent
            .opens
            .iter()
            .map(|opens| match opens {
                Opens::PullRequest => "a pull request",
                Opens::Issue => "an issue",
            })
            .collect();
        brief += &format!("You may open: {}\n", opens.join(" or "));
        let (does, how) = (agent.description.trim(), agent.instructions.trim());
        brief += &format!("Your role: you are the {}. {does} {how}\n", task.agent);
        let skills: Vec<&str> =
            agent.skills.iter().map(String::as_str).filter(|skill| !PREBUILT.contains(skill)).collect();
        if !skills.is_empty() {
            brief += &format!("Skill folders to read first, if the repository has them: {}\n", skills.join(", "));
        }
    }
    brief + &format!("The owner asks: {}", task.goal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saved_prompt_reads_the_errand_and_asks_for_the_mark() {
        let prompt = include_str!("../../../errand-routine.md");
        assert!(prompt.contains("routine-fire-payload") && prompt.contains(&format!("`{MARK} ")));
    }
}

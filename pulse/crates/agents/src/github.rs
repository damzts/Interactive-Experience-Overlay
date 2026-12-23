//! Looking on GitHub for what a job opened there.

use crate::job::Finished;
use pulse_core::jobs::GitHub;
use regex::Regex;
use serde::Deserialize;
use std::time::Duration;

const API: &str = "https://api.github.com";

#[derive(Clone)]
pub struct Repo {
    http: reqwest::Client,
    api: String,
    token: String,
    /// `owner/name`
    name: String,
}

/// A pull request or an issue. GitHub lists both as issues.
#[derive(Deserialize)]
struct Opened {
    number: u64,
    title: String,
    body: Option<String>,
    pull_request: Option<serde::de::IgnoredAny>,
}

/// It follows no redirect, so that a token goes only where it belongs.
pub fn http() -> Result<reqwest::Client, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent("pulse");
    client.build().map_err(|e| e.to_string())
}

impl Repo {
    pub fn of(github: &GitHub) -> Result<Self, String> {
        let name = github.name().ok_or("[github] `repo` is not on github.com")?.into();
        let token = github.github_token.reveal().unwrap_or_default().into();
        Ok(Self { http: http()?, api: API.into(), token, name })
    }

    /// Asks `url` instead, for tests.
    pub fn at(self, url: &str) -> Self {
        Self { api: url.into(), ..self }
    }

    /// What was opened with this id in its text. Nobody else knows the id before that, so the
    /// oldest one is the job's own.
    pub async fn opened(&self, id: &str) -> Result<Option<Finished>, String> {
        let fail = |e: reqwest::Error| format!("looking on GitHub failed: {e}");
        let list = "state=all&sort=created&direction=desc&per_page=50";
        let request = self
            .http
            .get(format!("{}/repos/{}/issues?{list}", self.api, self.name))
            .bearer_auth(&self.token)
            .header("accept", "application/vnd.github+json");
        let answer = request.send().await.and_then(|a| a.error_for_status()).map_err(fail)?;
        // A redirect is no error to `error_for_status`.
        if !answer.status().is_success() {
            return Err(format!("looking on GitHub failed: {}. Was the repository renamed?", answer.status()));
        }
        let body = answer.bytes().await.map_err(fail)?;
        let all: Vec<Opened> = serde_json::from_slice(&body).map_err(|e| format!("GitHub's answer is odd: {e}"))?;
        let own = all.into_iter().rfind(|o| o.body.as_ref().is_some_and(|b| b.contains(id)));
        Ok(own.map(|own| {
            let path = if own.pull_request.is_some() { "pull" } else { "issues" };
            // The link goes first, because the text may name others.
            let link = format!("https://github.com/{}/{path}/{}", self.name, own.number);
            let text = unmarked(&own.body.unwrap_or_default(), id);
            Finished { report: format!("{link}\n{}", text.trim()), on_stream: own.title }
        }))
    }
}

/// The text without the line that holds the id, like "Task id: 1-2345", which agents like to write
/// in bold or as code.
fn unmarked(text: &str, id: &str) -> String {
    let mark = format!(r"(?i)[*_`]*\w+ id[*_`: ]*{}[*_`]*", regex::escape(id));
    Regex::new(&mark).map_or_else(|_| text.into(), |mark| mark.replace_all(text, "").into())
}

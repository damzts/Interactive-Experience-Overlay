//! Looking on GitHub for what a job opened there.

use crate::job::Finished;
use pulse_core::jobs::GitHub;
use regex::Regex;
use reqwest::{RequestBuilder, StatusCode};
use serde::{
    Deserialize,
    de::{DeserializeOwned, IgnoredAny},
};
use std::time::Duration;

const API: &str = "https://api.github.com";
/// Somebody waits for these answers.
const LOOK: Duration = Duration::from_secs(10);

/// What GitHub lacks for a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missing {
    Token,
    Repo,
    Base,
    Protection,
}

impl Missing {
    /// Whether a job would only fail. Without protection it works, and nothing but its instructions
    /// keeps it off the branch.
    pub fn stops(self) -> bool {
        self != Self::Protection
    }

    /// What the owner has to do.
    pub fn advice(self) -> &'static str {
        match self {
            Self::Token => {
                "GitHub does not accept `github_token` under [github]. It may have expired. docs/github.md says how to make one"
            }
            Self::Repo => {
                "GitHub shows this token no repository at `repo` under [github]. Correct `repo`, or give the token access to it"
            }
            Self::Base => {
                "the repository has no branch like `base` under [github]. Correct `base`, or push that branch"
            }
            Self::Protection => {
                "GitHub does not protect the branch in `base` under [github], so a session or a task could push to it. \
                 docs/github.md says how to protect it"
            }
        }
    }
}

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
    pull_request: Option<IgnoredAny>,
}

/// The newest first.
const LIST: &str = "issues?state=all&sort=created&direction=desc&per_page=50";

enum Look<T> {
    There(T),
    Nothing,
    /// The token is not accepted.
    Refused,
}

#[derive(Deserialize)]
struct Branch {
    protected: bool,
}

#[derive(Deserialize)]
struct Rule {
    #[serde(rename = "type")]
    kind: String,
}

/// A branch may be called "feature/x", which is one part of a path.
fn encoded(part: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~".contains(&b);
    part.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// What is missing on GitHub, for `pulse --check`. `url` is asked instead of GitHub, for tests.
pub async fn check_github(github: &GitHub, url: Option<&str>) -> Result<(), String> {
    let repo = Repo::of(github)?;
    let repo = url.map_or(repo.clone(), |url| repo.at(url));
    match repo.missing(&github.base).await? {
        None => Ok(()),
        Some(missing) => Err(missing.advice().into()),
    }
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

    /// Of the repository, which is meant itself without a path.
    fn get(&self, path: &str) -> RequestBuilder {
        let slash = if path.is_empty() { "" } else { "/" };
        let url = format!("{}/repos/{}{slash}{path}", self.api, self.name);
        self.http.get(url).bearer_auth(&self.token).header("accept", "application/vnd.github+json")
    }

    /// The answer, or nothing if there is no such thing for this token.
    async fn look<T: DeserializeOwned>(&self, path: &str) -> Result<Look<T>, String> {
        let fail = |e: reqwest::Error| format!("looking on GitHub failed: {e}");
        let answer = self.get(path).timeout(LOOK).send().await.map_err(fail)?;
        match answer.status() {
            StatusCode::UNAUTHORIZED => Ok(Look::Refused),
            // It answers with a redirect when the repository was renamed.
            status if status == StatusCode::NOT_FOUND || status.is_redirection() => Ok(Look::Nothing),
            status if status.is_success() => {
                let body = answer.bytes().await.map_err(fail)?;
                serde_json::from_slice(&body).map(Look::There).map_err(|e| format!("GitHub's answer is odd: {e}"))
            }
            status => Err(format!("looking on GitHub failed: {status}")),
        }
    }

    /// The first thing that is missing for a job that starts from the branch `base`. An error says
    /// that nobody knows.
    pub async fn missing(&self, base: &str) -> Result<Option<Missing>, String> {
        let base = encoded(base);
        match self.look::<IgnoredAny>("").await? {
            Look::Refused => return Ok(Some(Missing::Token)),
            Look::Nothing => return Ok(Some(Missing::Repo)),
            Look::There(_) => {}
        }
        match self.look::<Branch>(&format!("branches/{base}")).await? {
            Look::There(Branch { protected: true }) => return Ok(None),
            Look::There(_) => {}
            Look::Refused | Look::Nothing => return Ok(Some(Missing::Base)),
        }
        // Rulesets are the newer kind of protection. These two keep a push off the branch.
        let rules = self.look::<Vec<Rule>>(&format!("rules/branches/{base}")).await?;
        let keeps = |rule: &Rule| ["pull_request", "update"].contains(&rule.kind.as_str());
        match rules {
            Look::There(rules) if rules.iter().any(keeps) => Ok(None),
            _ => Ok(Some(Missing::Protection)),
        }
    }

    /// What was opened with this id in its text. Nobody else knows the id before that, so the
    /// oldest one is the job's own.
    pub async fn opened(&self, id: &str) -> Result<Option<Finished>, String> {
        let fail = |e: reqwest::Error| format!("looking on GitHub failed: {e}");
        let request = self.get(LIST);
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

//! Looking on GitHub for what a job opened there, and for the one issue that a job is about.

use crate::{
    issue::{ISSUE_CHARS, Issue, Unfit},
    job::Finished,
    record::Stands,
};
use pulse_settings::jobs::GitHub;
use regex::Regex;
use reqwest::{RequestBuilder, StatusCode};
use serde::{
    Deserialize,
    de::{DeserializeOwned, IgnoredAny},
};
use serde_json::json;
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
                "GitHub does not accept `github_token` under [github]. It may have expired. docs/claude/jobs.md says how to make one"
            }
            Self::Repo => {
                "GitHub shows this token no repository at `repo` under [github]. Correct `repo`, or give the token access to it"
            }
            Self::Base => {
                "the repository has no branch like `base` under [github]. Correct `base`, or push that branch"
            }
            Self::Protection => {
                "GitHub does not protect the branch in `base` under [github], so a session or a task could push to it. \
                 docs/claude/jobs.md says how to protect it"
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

/// The pull requests and issues that something happened to last, for any number of tasks.
pub(crate) struct Newest {
    /// `owner/name`
    repo: String,
    all: Vec<Opened>,
}

/// A pull request that a task may go on with.
#[derive(Deserialize)]
pub(crate) struct Pull {
    pub number: u64,
    state: String,
    pub merged: bool,
    head: Head,
}

#[derive(Deserialize)]
struct Head {
    #[serde(rename = "ref")]
    branch: String,
}

impl Pull {
    pub fn is_open(&self) -> bool {
        self.state == "open"
    }

    pub fn branch(&self) -> &str {
        &self.head.branch
    }
}

/// Also an older pull request is among them after a round, which writes its id there.
const LIST: &str = "issues?state=all&sort=updated&direction=desc&per_page=100";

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

/// Everything that decides whose words are in an issue. Only this API tells who edited one. A comment
/// is never asked for.
const ISSUE: &str = "query($owner: String!, $name: String!, $number: Int!) {
  repository(owner: $owner, name: $name, followRenames: false) {
    owner { id }
    issueOrPullRequest(number: $number) {
      __typename
      ... on Issue {
        title body lastEditedAt
        author { ...who }
        userContentEdits(first: 100) { pageInfo { hasNextPage } nodes { by: editor { ...who } } }
        timelineItems(first: 100, itemTypes: [RENAMED_TITLE_EVENT, TRANSFERRED_EVENT, CONVERTED_FROM_DRAFT_EVENT]) {
          pageInfo { hasNextPage }
          nodes {
            ... on RenamedTitleEvent { by: actor { ...who } }
            ... on TransferredEvent { by: actor { ...who } }
            ... on ConvertedFromDraftEvent { by: actor { ...who } }
          }
        }
      }
    }
  }
}
fragment who on Actor { ... on User { id } }";

#[derive(Deserialize)]
struct Answer {
    data: Option<Data>,
    #[serde(default)]
    errors: Vec<Fault>,
}

#[derive(Deserialize)]
struct Fault {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    path: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
struct Data {
    repository: Option<Repository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    owner: Account,
    issue_or_pull_request: Option<Item>,
}

/// The id is missing if it is an app, a bot or an account that is gone.
#[derive(Deserialize)]
struct Account {
    id: Option<String>,
}

#[derive(Deserialize)]
#[serde(tag = "__typename")]
enum Item {
    Issue(Written),
    PullRequest {},
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Written {
    title: String,
    body: String,
    last_edited_at: Option<String>,
    author: Option<Account>,
    user_content_edits: Option<Changes>,
    timeline_items: Changes,
}

/// Changes to the text, or to the title and the place.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Changes {
    page_info: PageInfo,
    nodes: Vec<Option<Change>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PageInfo {
    has_next_page: bool,
}

#[derive(Deserialize)]
struct Change {
    by: Option<Account>,
}

impl Written {
    /// Whether every word of it is of the account with this id. What GitHub does not tell counts as no.
    fn is_all_of(&self, owner: &str) -> bool {
        let by = |who: &Option<Account>| who.as_ref().and_then(|who| who.id.as_deref()) == Some(owner);
        let only = |changes: &Changes| {
            !changes.page_info.has_next_page
                && changes.nodes.iter().all(|change| change.as_ref().is_some_and(|change| by(&change.by)))
        };
        let edits = match &self.user_content_edits {
            Some(edits) => only(edits) && (self.last_edited_at.is_none() || !edits.nodes.is_empty()),
            None => self.last_edited_at.is_none(),
        };
        by(&self.author) && edits && only(&self.timeline_items)
    }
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

/// What GitHub answers to somebody who waits for it.
async fn answered<T: DeserializeOwned>(request: RequestBuilder) -> Result<Look<T>, String> {
    let fail = |e: reqwest::Error| format!("looking on GitHub failed: {e}");
    let answer = request.timeout(LOOK).send().await.map_err(fail)?;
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
        answered(self.get(path)).await
    }

    /// The issue with this number, if the owner of the repository wrote it and nobody else changed it.
    pub async fn issue(&self, number: u32) -> Result<Result<Issue, Unfit>, String> {
        let (owner, name) = self.name.split_once('/').unwrap_or_default();
        let ask = json!({"query": ISSUE, "variables": {"owner": owner, "name": name, "number": number}});
        let request = self.http.post(format!("{}/graphql", self.api)).bearer_auth(&self.token);
        let request = request.header("content-type", "application/json").body(ask.to_string());
        let answer: Answer = match answered(request).await? {
            Look::There(answer) => answer,
            Look::Refused => return Err(Missing::Token.advice().into()),
            Look::Nothing => return Err("GitHub has no answer about issues".into()),
        };
        // That there is no such issue comes as an error too. Any other one may hide who edited it.
        let absent = |e: &Fault| e.kind == "NOT_FOUND" && e.path.last().is_some_and(|at| at == "issueOrPullRequest");
        if let Some(e) = answer.errors.iter().find(|e| !absent(e)) {
            return Err(format!("GitHub said: {} {}", e.kind, e.message));
        }
        let repository = answer.data.and_then(|data| data.repository).ok_or(Missing::Repo.advice())?;
        let written = match repository.issue_or_pull_request {
            None => return Ok(Err(Unfit::Nothing(number))),
            Some(Item::PullRequest {}) => return Ok(Err(Unfit::PullRequest(number))),
            Some(Item::Issue(written)) => written,
        };
        Ok(match repository.owner.id {
            Some(owner) if written.is_all_of(&owner) => {
                let Written { title, body: text, .. } = written;
                match title.chars().count() + text.chars().count() <= ISSUE_CHARS {
                    true => Ok(Issue { number, title, text }),
                    false => Err(Unfit::TooLong(number)),
                }
            }
            _ => Err(Unfit::NotOwners(number)),
        })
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

    /// What tasks may have opened or gone on with.
    pub async fn newest(&self) -> Result<Newest, String> {
        let fail = |e: reqwest::Error| format!("looking on GitHub failed: {e}");
        let request = self.get(LIST);
        let answer = request.send().await.and_then(|a| a.error_for_status()).map_err(fail)?;
        // A redirect is no error to `error_for_status`.
        if !answer.status().is_success() {
            return Err(format!("looking on GitHub failed: {}. Was the repository renamed?", answer.status()));
        }
        let body = answer.bytes().await.map_err(fail)?;
        let all = serde_json::from_slice(&body).map_err(|e| format!("GitHub's answer is odd: {e}"))?;
        Ok(Newest { repo: self.name.clone(), all })
    }

    /// How these pull requests and issues stand. What could not be read is left out.
    pub async fn stands(&self, numbers: impl Iterator<Item = u64>) -> Vec<(u64, Stands)> {
        #[derive(Deserialize)]
        struct One {
            state: String,
            pull_request: Option<Pulled>,
        }
        #[derive(Deserialize)]
        struct Pulled {
            merged_at: Option<String>,
        }
        let mut all = vec![];
        for number in numbers {
            let stands = match self.look::<One>(&format!("issues/{number}")).await {
                Ok(Look::There(One { state, .. })) if state == "open" => Stands::Open,
                Ok(Look::There(One { pull_request: Some(Pulled { merged_at: Some(_) }), .. })) => Stands::Merged,
                Ok(Look::There(_)) => Stands::Closed,
                Ok(Look::Nothing | Look::Refused) => continue,
                Err(why) => {
                    tracing::warn!(%why, "nobody knows how number {number} stands on GitHub now");
                    break;
                }
            };
            all.push((number, stands));
        }
        all
    }

    /// The open pull request from this branch of the repository itself.
    pub async fn opened_from(&self, branch: &str) -> Result<Option<Finished>, String> {
        let owner = self.name.split_once('/').unwrap_or_default().0;
        let path = format!("pulls?state=open&per_page=1&head={}", encoded(&format!("{owner}:{branch}")));
        match self.look::<Vec<Opened>>(&path).await? {
            Look::There(all) => Ok(all.into_iter().next().map(|one| Finished {
                report: format!(
                    "https://github.com/{}/pull/{}\n{}",
                    self.name,
                    one.number,
                    one.body.unwrap_or_default()
                ),
                on_stream: one.title,
                pull: Some(one.number),
            })),
            Look::Refused => Err(Missing::Token.advice().into()),
            Look::Nothing => Err(Missing::Repo.advice().into()),
        }
    }

    pub async fn pull(&self, number: u64) -> Result<Pull, String> {
        match self.look(&format!("pulls/{number}")).await? {
            Look::There(pull) => Ok(pull),
            Look::Refused => Err(Missing::Token.advice().into()),
            Look::Nothing => Err(format!("GitHub shows this token no pull request {number}")),
        }
    }
}

impl Newest {
    /// What came of the task with this id, which may have gone on with the pull request `pull`. Nobody else knows the id
    /// before it is there, so of several the oldest is the task's own. It opens something new only if it could not go on.
    pub fn came(&self, id: &str, pull: Option<u64>) -> Option<Finished> {
        let with_id = || self.all.iter().filter(|one| one.body.as_ref().is_some_and(|body| body.contains(id)));
        let own = with_id().find(|one| Some(one.number) == pull).or_else(|| with_id().min_by_key(|one| one.number))?;
        let is_pull = own.pull_request.is_some();
        let path = if is_pull { "pull" } else { "issues" };
        // The link goes first, because the text may name others.
        let link = format!("https://github.com/{}/{path}/{}", self.repo, own.number);
        let text = unmarked(own.body.as_deref().unwrap_or_default(), id);
        Some(Finished {
            report: format!("{link}\n{}", text.trim()),
            on_stream: own.title.clone(),
            pull: is_pull.then_some(own.number),
        })
    }
}

/// The text without the line that holds the id, like "Task id: 1-2345", which agents like to write
/// in bold or as code.
fn unmarked(text: &str, id: &str) -> String {
    let mark = format!(r"(?i)[*_`]*\w+ id[*_`: ]*{}[*_`]*", regex::escape(id));
    Regex::new(&mark).map_or_else(|_| text.into(), |mark| mark.replace_all(text, "").into())
}

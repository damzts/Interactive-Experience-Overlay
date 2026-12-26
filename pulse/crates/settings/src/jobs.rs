//! `[session]`, `[task]` and `[github]`: work that the host hands to Claude, on one repository. A
//! session runs on the API key and a task on the Claude subscription. `[agents]` and `[context]` are for both.

use crate::{
    cast::Who,
    config::{Config, Model, Table},
};
use pulse_core::secret::Secret;
use serde::Deserialize;

/// The repository that sessions and tasks work on.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GitHub {
    /// A fine-grained token for that repository only.
    #[serde(default)]
    pub github_token: Secret,
    /// `https://github.com/owner/name`
    pub repo: String,
    /// The branch that work starts from, and that pull requests go into.
    pub base: String,
}

impl GitHub {
    /// `owner/name`, if the repository is on github.com.
    pub fn name(&self) -> Option<&str> {
        let path = self.repo.strip_prefix("https://github.com/")?.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let (owner, name) = path.split_once('/')?;
        let fits = |part: &str| {
            !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || ['-', '_', '.'].contains(&c))
        };
        (fits(owner) && fits(name)).then_some(path)
    }
}

/// Jobs for the host's own agents, on the API key.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionTable {
    /// Who tells the host and viewers about one, from its start to its result.
    #[serde(default)]
    pub who: Who,
    /// Used by every agent that does not set its own.
    #[serde(default)]
    pub model: Model,
    #[serde(default)]
    pub effort: Option<Effort>,
    /// How many may be under way at once.
    #[serde(default = "default_at_once")]
    pub at_once: usize,
    /// The most one session may spend.
    #[serde(default = "default_usd")]
    pub max_usd: f64,
    /// The most all sessions may spend in any 24 hours.
    #[serde(default = "default_day_usd")]
    pub max_usd_per_day: f64,
    /// Whether viewers see and hear the goal and the result.
    #[serde(default = "yes")]
    pub on_stream: bool,
    /// Whether viewers see the agent's whole report, and the personas know it. Secrets are left
    /// out. Nothing without `on_stream`.
    #[serde(default = "yes")]
    pub full_report: bool,
    /// The least time the result stays on screen. A long report stays until it has been read.
    #[serde(default = "default_show_seconds")]
    pub show_seconds: u64,
}
fn default_at_once() -> usize {
    2
}
fn default_usd() -> f64 {
    5.0
}
fn default_day_usd() -> f64 {
    10.0
}
fn default_show_seconds() -> u64 {
    60
}
fn yes() -> bool {
    true
}

/// Whom a session or a task can be given to, by the name the host types.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Agent {
    /// What it is for. A session that names nobody goes to the one whose description fits.
    pub description: String,
    #[serde(default)]
    pub instructions: String,
    /// Folders with a `SKILL.md`, or Anthropic's own `pdf`, `docx`, `xlsx` and `pptx`.
    #[serde(default)]
    pub skills: Vec<String>,
    /// Names under `[context]` that go with each of its jobs.
    #[serde(default)]
    pub context: Vec<String>,
    /// What it may open on GitHub.
    #[serde(default = "opens_both")]
    pub opens: Vec<Opens>,
    /// These three only for a session. Nothing here can set them for a task.
    pub model: Option<Model>,
    pub effort: Option<Effort>,
    pub max_usd: Option<f64>,
}
fn opens_both() -> Vec<Opens> {
    vec![Opens::PullRequest, Opens::Issue]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Opens {
    PullRequest,
    Issue,
}

/// How hard a model works. More costs more.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

/// Longer names do not fit in what is said about them.
const NAME: usize = 20;
/// More cards than these, and one of a task, have no room in the picture.
const AT_ONCE: usize = 4;

impl Table for SessionTable {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if config.agents.is_empty() {
            return Err("[session] needs an agent: add [agents.coder] with a `description`".into());
        }
        if !money(self.max_usd) || !money(self.max_usd_per_day) {
            return Err("[session] `max_usd` and `max_usd_per_day` must be at least 0.01".into());
        }
        if !(1..=AT_ONCE).contains(&self.at_once) {
            return Err(format!("[session] `at_once` must be from 1 to {AT_ONCE}"));
        }
        Ok(())
    }
}

fn money(usd: f64) -> bool {
    usd.is_finite() && usd >= 0.01
}

/// `[agents]` and `[context]`, which turn nothing on by themselves.
pub(crate) fn check_agents(config: &Config) -> Result<(), String> {
    for (name, agent) in &config.agents {
        let at = format!("[agents.{name}]");
        if name.is_empty() || name.len() > NAME || !name.chars().all(|c| c.is_ascii_lowercase()) {
            return Err(format!("{at}: the name must be one word in small letters"));
        }
        if agent.description.trim().is_empty() {
            return Err(format!("{at} needs a `description`, which decides the sessions it gets"));
        }
        if agent.opens.is_empty() {
            return Err(format!("{at} `opens` needs \"pull_request\" or \"issue\""));
        }
        if agent.max_usd.is_some_and(|usd| !money(usd)) {
            return Err(format!("{at} `max_usd` must be at least 0.01"));
        }
        if let Some(name) = agent.context.iter().find(|name| !config.context.contains_key(*name)) {
            return Err(format!("{at} `context` names {name:?}, which is not under [context]"));
        }
    }
    let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    match config.context.keys().find(|name| name.is_empty() || name.len() > NAME || !name.chars().all(fits)) {
        Some(name) => Err(format!("[context] {name:?} must be small letters, digits and `-`, {NAME} at most")),
        None => Ok(()),
    }
}

/// Work for a routine on claude.ai, on the owner's Claude subscription.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskTable {
    /// The id of the routine, `trig_...`.
    #[serde(default)]
    pub routine: String,
    /// Fires that routine and nothing else.
    #[serde(default)]
    pub routine_token: Secret,
    /// Goes with every task, after what the routine's own prompt says.
    #[serde(default)]
    pub instructions: String,
    /// Who tells the host and viewers about one, from its start to its result.
    #[serde(default)]
    pub who: Who,
    /// Whether viewers see and hear the goal and the result.
    #[serde(default = "yes")]
    pub on_stream: bool,
    /// Whether viewers see the text of what was opened, and the personas know it. Secrets are left
    /// out. Nothing without `on_stream`.
    #[serde(default = "yes")]
    pub full_report: bool,
    /// The least time the result stays on screen. A long report stays until it has been read.
    #[serde(default = "default_show_seconds")]
    pub show_seconds: u64,
}

impl Table for TaskTable {
    fn job(&self) -> Option<&Who> {
        Some(&self.who)
    }

    fn check(&self, config: &Config) -> Result<(), String> {
        if self.routine.is_empty() || self.routine_token.reveal().is_none() {
            return Err(
                "[task] needs `routine` and `routine_token`. docs/features/jobs.md says how to make them".into()
            );
        }
        if !self.routine.strip_prefix("trig_").is_some_and(|id| id.chars().all(|c| c.is_ascii_alphanumeric())) {
            return Err("[task] `routine` must be only the id in the routine's address, like \"trig_01AB\"".into());
        }
        if config.github.as_ref().is_none_or(|github| github.name().is_none()) {
            return Err("[task] needs a `repo` under [github] like \"https://github.com/you/your_repo\"".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENE: &str = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n";
    const KEY: &str = "[claude]\napi_key = 'FAKE-KEY'\n";
    const GITHUB: &str = "[github]\nrepo = 'https://github.com/o/r.git'\nbase = 'b'\ngithub_token = 'FAKE-GH'\n";
    const SESSION: &str = "[session]\n[agents.coder]\ndescription = 'x'\n";
    const TASK: &str = "[task]\nroutine = 'trig_1'\nroutine_token = 'FAKE-T'\n";

    #[test]
    fn a_session_and_a_task_can_be_on_alone_or_both() {
        for (text, on) in [
            (format!("{ENE}{KEY}{GITHUB}{SESSION}"), (true, false)),
            (format!("{ENE}{GITHUB}{TASK}"), (false, true)),
            (format!("{ENE}{KEY}{GITHUB}{SESSION}{TASK}"), (true, true)),
        ] {
            let config = Config::parse(&text).unwrap();
            assert_eq!((config.session.is_some(), config.task.is_some()), on, "{text}");
            assert_eq!(config.github.as_ref().unwrap().name(), Some("o/r"));
            assert!(!format!("{config:?}").contains("FAKE"));
        }
    }

    #[test]
    fn what_is_missing_is_named() {
        let github = "[github]\nrepo = 'r'\nbase = 'b'\n";
        for (text, says) in [
            (format!("{ENE}{GITHUB}{SESSION}"), "[session] needs `api_key`"),
            (format!("{ENE}{KEY}{SESSION}"), "[session] needs a table [github]"),
            (format!("{ENE}{TASK}"), "[task] needs a table [github]"),
            (format!("{KEY}{GITHUB}{SESSION}"), "[session] needs a persona"),
            (format!("{GITHUB}{TASK}"), "[task] needs a persona"),
            (GITHUB.into(), "nothing is turned on"),
            (format!("{ENE}{KEY}{GITHUB}[session]"), "needs an agent"),
            (format!("{ENE}{KEY}{GITHUB}[session]\nmax_usd = 0.0\n[agents.a]\ndescription = 'x'"), "at least 0.01"),
            ("[chat]\n[agents.Coder-2]\ndescription = 'x'".into(), "one word in small letters"),
            ("[chat]\n[agents.coder]\ndescription = ''".into(), "needs a `description`"),
            ("[chat]\n[agents.coder]\ndescription = 'x'\nopens = ['merge']".into(), "expected `pull_request`"),
            ("[chat]\n[agents.coder]\ndescription = 'x'\ncontext = ['style']".into(), "which is not under [context]"),
            ("[chat]\n[context]\n\"My Style\" = 'x.md'".into(), "must be small letters"),
            (format!("{ENE}{GITHUB}[task]\nroutine = 'trig_1'"), "needs `routine` and `routine_token`"),
            (format!("{ENE}{GITHUB}[task]\nroutine_token = 'FAKE-T'"), "needs `routine` and `routine_token`"),
            (
                format!("{ENE}{GITHUB}[task]\nroutine = 'https://x/trig_1'\nroutine_token = 'FAKE-T'"),
                "must be only the id",
            ),
            (format!("{ENE}{github}{TASK}"), "needs a `repo` under [github]"),
        ] {
            let why = Config::parse(&text).unwrap_err();
            assert!(why.contains(says) && !why.contains("FAKE"), "{text:?}: {why}");
        }
    }
}

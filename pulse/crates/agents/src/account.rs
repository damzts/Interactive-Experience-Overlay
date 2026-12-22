//! Whose account an errand runs on: the API key's, or the owner's Claude subscription without one.
//! Only this file knows that the two are followed in different ways.

use crate::{
    cloud::{self, Made, Progress, Task, Unstarted, Usage},
    routine::Routine,
};
use anthropic::Client;
use pulse_core::config::Errand;
use std::{collections::HashSet, path::Path};

#[derive(Clone)]
pub enum Account {
    Key(Client),
    Subscription(Routine),
}

impl Account {
    /// A key comes first. `None` if there is neither, and then nothing is ever sent.
    pub fn of(client: Option<Client>, config: &Errand) -> Result<Option<Self>, String> {
        match client {
            Some(client) => Ok(Some(Self::Key(client))),
            None => Ok(Routine::of(config)?.map(Self::Subscription)),
        }
    }

    pub fn is_subscription(&self) -> bool {
        matches!(self, Self::Subscription(_))
    }

    /// Where the owner sees the session.
    pub fn link(&self, session: &str) -> String {
        match self {
            Self::Key(_) => format!("https://platform.claude.com/workspaces/default/agents/sessions/{session}"),
            Self::Subscription(_) => format!("https://claude.ai/code/{session}"),
        }
    }

    /// Starts a session on the errand and returns its id.
    pub async fn begin(&self, config: &Errand, home: &Path, made: &mut Made, task: &Task) -> Result<String, Unstarted> {
        match self {
            Self::Key(client) => cloud::begin(client, config, home, made, task).await,
            Self::Subscription(routine) => routine.fire(config, task).await,
        }
    }

    /// Where the errand `id` stands. `began` is when it was confirmed, in unix milliseconds.
    pub async fn progress(
        &self,
        id: &str,
        session: &str,
        began: u64,
        answered: &HashSet<String>,
    ) -> Result<Progress, String> {
        match self {
            Self::Key(client) => cloud::progress(client, session, answered).await,
            Self::Subscription(routine) => routine.progress(id, began).await,
        }
    }

    /// What the session has used so far, or `None` if nobody can tell.
    pub async fn spent(&self, session: &str) -> Option<Usage> {
        match self {
            Self::Key(client) => cloud::spent(client, session).await,
            Self::Subscription(_) => None,
        }
    }

    pub async fn answer(&self, session: &str, calls: &[String], text: &str) -> Result<(), String> {
        match self {
            Self::Key(client) => cloud::answer(client, session, calls, text).await,
            Self::Subscription(_) => Err("a session on a subscription is answered on its own page".into()),
        }
    }

    pub async fn stop(&self, session: &str) -> Result<(), String> {
        match self {
            Self::Key(client) => cloud::stop(client, session).await,
            Self::Subscription(_) => Err("a session on a subscription is stopped on its own page".into()),
        }
    }
}

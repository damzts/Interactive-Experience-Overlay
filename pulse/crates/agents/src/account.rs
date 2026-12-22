//! Who an errand runs on: the API key, or the owner's Claude subscription. There may be both.
//! Only this file knows that the two are followed in different ways.

use crate::{
    cloud::{self, Made, Progress, Task, Unstarted, Usage},
    routine::Routine,
};
use anthropic::Client;
use pulse_core::config::{Errand, RunsOn};
use std::{collections::HashSet, path::Path};

/// What the owner has set up. With neither, nothing is ever sent.
pub struct Accounts {
    pub key: Option<Client>,
    pub routine: Option<Routine>,
}

impl Accounts {
    pub fn get(&self, on: RunsOn) -> Option<Account> {
        match on {
            RunsOn::Key => self.key.clone().map(Account::Key),
            RunsOn::Subscription => self.routine.clone().map(Account::Subscription),
        }
    }
}

#[derive(Clone)]
pub enum Account {
    Key(Client),
    Subscription(Routine),
}

impl Account {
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

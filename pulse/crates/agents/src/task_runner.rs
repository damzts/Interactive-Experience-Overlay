//! Hands a job to a routine on claude.ai, which runs on the owner's Claude subscription: a task. It
//! starts once the host repeats a code that is printed only in this program's log. Nothing tells a
//! program how a task goes, so it is over when a pull request or issue with its id is on GitHub.
//! One task at a time.

use crate::{
    budget::{load, save},
    github::Repo,
    issue::Goal,
    job::{
        Call, Came, Cleared, Codes, End, Finished, Given, Looked, News, POLL_MS, Subject, TASK as KIND, Unstarted,
        Waiting, code,
    },
    job_words::{Line, Note},
    known::{Cost, Known, Told},
    routine::{self, Routine},
};
use pulse_core::{
    Secret,
    cast::Cast,
    jobs::{GitHub, TaskTable},
};
use pulse_link::{Grant, Node, Out, PRIVATE, steady_ms, unix_ms};
use pulse_wire::{
    Signal,
    host::{self, Cmd},
    persona::{self, Mood},
    stage,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

/// Under the folder of `pulse.toml`.
pub(crate) const KEPT: &str = "cache/task.json";
/// Nothing says that a task failed, so after this long it counts as failed.
const GIVE_UP_MS: u64 = 2 * 60 * 60_000;

/// A job that was started.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Running {
    id: String,
    /// Its id on claude.ai. `None` until it is there.
    session: Option<String>,
    goal: String,
    /// When it was started, in unix milliseconds.
    began: u64,
    /// The command that cancelled it.
    #[serde(skip)]
    stopping: Option<u64>,
}

impl Running {
    fn subject(&self) -> Subject {
        Subject { id: self.id.clone(), agent: None, goal: self.goal.clone() }
    }

    /// What the personas know of it when it is at `state`.
    fn told(&self, state: &str) -> Told {
        Told { state: state.into(), cost: Cost::Plan, began: self.began, ..Told::default() }
    }
}

enum State {
    Free,
    /// GitHub is looked at, before the first task and for an issue.
    Looking {
        goal: Goal,
        re: u64,
    },
    Confirming(Waiting<Goal>),
    Busy(Box<Running>),
}

/// What is kept between runs of the hub.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    job: Option<Running>,
}

enum Reply {
    Looked(Looked),
    Started(Result<String, Unstarted>),
    /// What it opened, if anything.
    Seen(Result<Option<Finished>, String>),
}

pub struct TaskRunner {
    confirm: bool,
    token: Secret,
    routine: Routine,
    repo: Repo,
    file: PathBuf,
    news: News,
    codes: Codes,
    new_code: fn() -> String,
    state: State,
    call: Call<Reply>,
    next_poll: u64,
}

impl TaskRunner {
    /// `home` is the folder of `pulse.toml`, where state is kept.
    pub fn new(table: &TaskTable, github: &GitHub, cast: &Cast, home: &Path) -> Result<Self, String> {
        let file = home.join(KEPT);
        let kept = load::<Kept>(&file).map(Option::unwrap_or_default).unwrap_or_else(|_| {
            tracing::warn!("{} is damaged, so a task that was under way is not followed", file.display());
            Kept::default()
        });
        let state = match kept.job {
            Some(job) if job.session.is_none() => {
                tracing::warn!("task {} was cut off while starting: look for it on claude.ai/code", job.id);
                State::Free
            }
            Some(job) => {
                tracing::info!(task = %job.id, "following a task from before the restart");
                State::Busy(Box::new(job))
            }
            None => State::Free,
        };
        let mut node = Self {
            confirm: table.confirm,
            token: github.github_token.clone(),
            routine: Routine::of(table, &github.base)?,
            repo: Repo::of(github)?,
            file,
            news: News::new(KIND, table.into(), github, &[&table.routine_token], cast),
            codes: Codes::default(),
            new_code: code,
            state,
            call: Call::none(),
            next_poll: 0,
        };
        node.resume();
        Ok(node)
    }

    /// Replaces the source of confirmation codes, so a test can know them.
    pub fn coded(mut self, new_code: fn() -> String) -> Self {
        self.new_code = new_code;
        self
    }

    /// Asks `url` instead of claude.ai and GitHub, so a test can answer.
    pub fn served_by(mut self, url: &str) -> Self {
        (self.routine, self.repo) = (self.routine.at(url), self.repo.at(url));
        self.news.at(url);
        self
    }

    /// Leaves out the look at GitHub before the first task, for tests.
    pub fn trusting_github(mut self) -> Self {
        self.news.trusting();
        self
    }

    /// Shares the codes with the other nodes that wait for one.
    pub fn sharing(mut self, codes: Codes) -> Self {
        self.codes = codes;
        self
    }

    /// Shares what a task does with every persona, one from before a restart too.
    pub fn knowing(mut self, known: Known) -> Self {
        self.news.share(known);
        self.resume();
        self
    }

    fn resume(&mut self) {
        if let State::Busy(job) = &self.state {
            self.news.told_by(None);
            self.news.resumes(&job.subject(), job.told("working"));
        }
    }

    /// False if the task could not be written down.
    fn keep(&self) -> bool {
        let job = match &self.state {
            State::Busy(job) => Some(Running::clone(job)),
            _ => None,
        };
        let written = save(&self.file, &Kept { job });
        if let Err(e) = &written {
            tracing::warn!(%e, "the task will be forgotten if the hub restarts");
        }
        written.is_ok()
    }

    fn command(&mut self, cmd: &Cmd, re: u64, now: u64, out: &mut Out) {
        match cmd.cmd.as_str() {
            "task" => {
                // One that is under way stays with whoever told of it so far.
                if !matches!(self.state, State::Busy(_)) {
                    self.news.told_by(cmd.to.clone());
                }
                self.ask(cmd.args.trim(), re, now, out);
            }
            "confirm" => self.confirm(&cmd.args, re, now, out),
            "cancel" if KIND.is_meant(&cmd.args) => self.cancel(re, out),
            // One that is under way ends later, and viewers hear of it then.
            "forget" if !matches!(self.state, State::Busy(_)) => self.news.told_to_forget(&cmd.args),
            _ => {}
        }
    }

    fn ask(&mut self, goal: &str, re: u64, now: u64, out: &mut Out) {
        let busy = matches!(self.state, State::Busy(_));
        if self.news.refuses(goal, &self.token, busy, re, out) {
            return;
        }
        if goal.is_empty() {
            return self.news.say(&Line::SayWhat, Mood::Neutral, Some(re), out);
        }
        let goal = self.news.goal(goal);
        if let Some(look) = self.news.look(&goal) {
            self.state = State::Looking { goal, re };
            return self.call.spawn(Some(re), async move { Reply::Looked(look.await) });
        }
        self.prepare(goal, re, now, out);
    }

    fn prepare(&mut self, goal: Goal, re: u64, now: u64, out: &mut Out) {
        let code = self.codes.draw(KIND, self.new_code);
        let next = self.news.next_step(&goal, self.confirm, &code);
        tracing::info!(target: PRIVATE, "task asked: {:?}, on your Claude subscription. {next}", goal.words());
        let line = Line::Ready { agent: None, goal: self.news.repeated(&goal) };
        match Waiting::new(goal, code, now).without_code(self.confirm) {
            Ok(cleared) => self.start(cleared, re, out),
            Err(waiting) => {
                self.state = State::Confirming(waiting);
                self.news.say(&line, Mood::Neutral, Some(re), out);
            }
        }
    }

    fn confirm(&mut self, said: &str, re: u64, now: u64, out: &mut Out) {
        let State::Confirming(waiting) = &mut self.state else { return };
        let given = waiting.given(said, KIND, &self.codes, now);
        self.news.unconfirmed(&given, re, out);
        match given {
            Given::Right(cleared) => self.start(cleared, re, out),
            Given::Dropped => self.state = State::Free,
            Given::Wrong | Given::NotOurs => {}
        }
    }

    fn start(&mut self, cleared: Cleared<Goal>, re: u64, out: &mut Out) {
        // The code makes its id one that nobody can guess.
        let (goal, code) = cleared.take();
        let began = unix_ms();
        let id = format!("{}-{code}", began / 1_000);
        let job = Running { id: id.clone(), goal: goal.words().into(), began, ..Running::default() };
        self.state = State::Busy(Box::new(job.clone()));
        if !self.keep() {
            self.state = State::Free;
            return self.news.cannot_start(re, out);
        }
        self.news.working(&job.subject(), Note::Starting, job.told("starting"), out);
        let routine = self.routine.clone();
        self.call.spawn(Some(re), async move { Reply::Started(routine.fire(&id, &goal.brief()).await) });
    }

    /// A task can be stopped only on its page, so this lets go of it.
    fn cancel(&mut self, re: u64, out: &mut Out) {
        match &mut self.state {
            State::Free => {}
            State::Looking { .. } | State::Confirming(_) => {
                self.state = State::Free;
                self.news.say(&Line::Cancelling, Mood::Neutral, Some(re), out);
            }
            State::Busy(job) if job.session.is_some() => self.let_go(re, out),
            // As soon as it is known where it is.
            State::Busy(job) => job.stopping = Some(re),
        }
    }

    fn let_go(&mut self, re: u64, out: &mut Out) {
        if let State::Busy(job) = &self.state {
            let page = job.session.as_deref().map(routine::page).unwrap_or_default();
            tracing::warn!("task {} may still be running. Stop it there: {page}", job.id);
        }
        self.end(End::failed(Line::LetGo, Note::Cancelled, true), Some(re), out);
    }

    fn end(&mut self, end: End, re: Option<u64>, out: &mut Out) {
        let State::Busy(job) = std::mem::replace(&mut self.state, State::Free) else { return };
        self.news.end(&job.subject(), end, job.told(""), re, out);
        self.keep();
    }

    fn take(&mut self, reply: Reply, re: Option<u64>, now: u64, out: &mut Out) {
        let reply = match reply {
            Reply::Looked(found) => {
                let State::Looking { goal, re } = &self.state else { return };
                let (goal, re) = (goal.clone(), *re);
                self.state = State::Free;
                if let Some(goal) = self.news.goes_on(found, goal, re, out) {
                    self.prepare(goal, re, now, out);
                }
                return;
            }
            reply => reply,
        };
        let State::Busy(job) = &mut self.state else { return };
        let id = job.id.clone();
        // One that ends by itself just after it was cancelled answers that too.
        let re = re.or(job.stopping);
        match reply {
            Reply::Looked(_) => {}
            Reply::Started(Ok(session)) => {
                tracing::info!("task {id} is running: {}", routine::page(&session));
                job.session = Some(session);
                self.news.working(&job.subject(), Note::Working, job.told("working"), out);
                self.news.started(&job.subject(), re, out);
                let stopping = job.stopping;
                self.keep();
                if let Some(re) = stopping {
                    self.let_go(re, out);
                }
            }
            Reply::Started(Err(Unstarted { why, may_run })) => {
                let page = if may_run { ". It may be running: look on claude.ai/code" } else { "" };
                tracing::warn!(%why, "task {id} did not start{page}");
                self.end(News::unstarted(may_run), re, out);
            }
            Reply::Seen(Ok(Some(came))) => {
                tracing::info!(target: PRIVATE, "task {id} is done:\n{}\n{}", came.report, came.on_stream);
                self.end(self.news.finished(None, &came), re, out);
            }
            Reply::Seen(Ok(None)) if unix_ms().saturating_sub(job.began) > GIVE_UP_MS => {
                let page = job.session.as_deref().map(routine::page).unwrap_or_default();
                tracing::warn!("task {id} opened nothing in two hours. Look at its page: {page}");
                self.end(End::failed(Line::Failed, Note::Failed, false), re, out);
            }
            Reply::Seen(Ok(None)) => self.news.working(&job.subject(), Note::Working, job.told("working"), out),
            // It says nothing about the task, so it never ends one.
            Reply::Seen(Err(why)) => {
                tracing::warn!(%why, "task {id}");
                self.news.unseen(&job.subject(), job.told("not known now, because GitHub could not be read"), re, out);
            }
        }
    }
}

impl Node for TaskRunner {
    const WHO: &str = "task-runner";
    const MAY: Grant = Grant {
        say: &[persona::OFFER_ATTENTION, "task.*", stage::PUT],
        hear: &[host::CMD, persona::SPEAK],
        // Only whether a command came by the mic.
        peek: &[host::HEARD],
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if self.news.is_command(sig)
            && let Ok(cmd) = serde_json::from_value::<Cmd>(Value::clone(&sig.body))
        {
            self.command(&cmd, sig.n, steady_ms(), out);
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        match self.call.came() {
            Came::NotYet => return,
            Came::Idle => {}
            Came::Reply(reply, re) => self.take(reply, re, now, out),
        }
        let State::Busy(job) = &self.state else { return };
        if job.session.is_some() && now >= self.next_poll {
            self.next_poll = now + POLL_MS;
            let (repo, id) = (self.repo.clone(), job.id.clone());
            self.call.spawn(None, async move { Reply::Seen(repo.opened(&id).await) });
        }
    }
}

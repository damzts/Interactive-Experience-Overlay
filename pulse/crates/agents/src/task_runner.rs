//! Hands a job to a routine on claude.ai, which runs on the owner's Claude subscription: a task. It
//! starts once the host repeats a code that is printed only in this program's log. Nothing tells a
//! program how a task goes, so it is over when a pull request or issue with its id is on GitHub.
//! While its pull request is open, the host can ask for more rounds on it. Each is a run of its own,
//! with its own id. One runs at a time.

use crate::{
    budget::{load, save},
    github::{Pull, Repo},
    issue::Goal,
    job::{
        Call, Came, Cleared, Codes, End, Finished, Given, Looked, News, Shown, Subject, TASK as KIND, Unstarted,
        Waiting, code, poll_ms,
    },
    job_words::{Line, Note},
    known::{Cost, Known, Told},
    routine::{self, Routine},
};
use pulse_core::{
    Secret,
    cast::Cast,
    jobs::{GitHub, TaskTable},
    system,
};
use pulse_link::{Grant, Node, Out, PRIVATE, steady_ms, unix_ms};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Command},
    persona::{self, Mood},
    stage,
};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

/// Under the folder of `pulse.toml`.
const KEPT: &str = "cache/task.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Running {
    id: String,
    /// Its id on claude.ai. `None` until it is there.
    session: Option<String>,
    goal: String,
    /// The pull request that it goes on with, if it is another round.
    pull: Option<u64>,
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

/// A task under way, and what is shown of it.
struct Run {
    job: Running,
    shown: Shown,
}

#[derive(Clone)]
struct Asked {
    goal: Goal,
    /// The pull request to go on with, if it is another round.
    pull: Option<Arc<Pull>>,
}

impl AsRef<Goal> for Asked {
    fn as_ref(&self) -> &Goal {
        &self.goal
    }
}

enum State {
    Free,
    /// GitHub is looked at, before the first task, for an issue and before another round.
    Looking {
        goal: Goal,
        re: u64,
    },
    Confirming(Waiting<Asked>),
    Busy(Box<Run>),
}

/// What is kept between runs of the hub.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    job: Option<Running>,
    pull: Option<u64>,
}

enum Reply {
    Looked(Option<Looked>, Option<Result<Pull, String>>),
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
    /// What the newest task opened, if that is a pull request. It may be merged or closed by now.
    pull: Option<u64>,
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
        let pull = kept.pull;
        let mut news = News::new(KIND, table.into(), github, &[&table.routine_token], cast);
        let state = match kept.job {
            Some(job) if job.session.is_none() => {
                tracing::warn!("task {} was cut off while starting: look for it on claude.ai/code", job.id);
                State::Free
            }
            Some(job) => {
                tracing::info!(task = %job.id, "following a task from before the restart");
                news.told_by(None);
                State::Busy(Box::new(Run { shown: news.show(job.subject()), job }))
            }
            None => State::Free,
        };
        Ok(Self {
            confirm: table.confirm,
            token: github.github_token.clone(),
            routine: Routine::of(table, &github.base)?,
            repo: Repo::of(github)?,
            file,
            news,
            codes: Codes::default(),
            new_code: code,
            state,
            pull,
            call: Call::none(),
            next_poll: 0,
        })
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
        if let State::Busy(run) = &self.state {
            self.news.know(&run.shown, run.job.told("working"));
        }
        self
    }

    /// False if the task could not be written down.
    fn keep(&self) -> bool {
        let job = match &self.state {
            State::Busy(run) => Some(run.job.clone()),
            _ => None,
        };
        let written = save(&self.file, &Kept { job, pull: self.pull });
        if let Err(e) = &written {
            tracing::warn!(%e, "the task will be forgotten if the hub restarts");
        }
        written.is_ok()
    }

    fn command(&mut self, cmd: &Cmd, re: u64, now: u64, out: &mut Out) {
        match cmd.cmd {
            Command::Task | Command::Round => {
                // One that is under way stays with whoever told of it so far.
                if !matches!(self.state, State::Busy(_)) {
                    self.news.told_by(cmd.to.clone());
                }
                self.ask(cmd.args.trim(), cmd.cmd == Command::Round, re, now, out);
            }
            Command::Confirm => self.confirm(&cmd.args, re, now, out),
            Command::Cancel if KIND.is_meant(&cmd.args) => self.cancel(re, out),
            // One that is under way ends later, and viewers hear of it then.
            Command::Forget if !matches!(self.state, State::Busy(_)) => self.news.told_to_forget(&cmd.args),
            _ => {}
        }
    }

    /// `more` is another round on the pull request of the newest task.
    fn ask(&mut self, goal: &str, more: bool, re: u64, now: u64, out: &mut Out) {
        let busy = matches!(self.state, State::Busy(_));
        if self.news.refuses(goal, &self.token, busy, re, out) {
            return;
        }
        let pull = self.pull.filter(|_| more);
        if more && pull.is_none() {
            return self.news.say(&Line::NothingOpen, Mood::Neutral, Some(re), out);
        }
        if goal.is_empty() {
            return self.news.say(&Line::SayWhat, Mood::Neutral, Some(re), out);
        }
        let goal = self.news.goal(goal);
        let look = self.news.look(&goal);
        if look.is_none() && pull.is_none() {
            return self.prepare(Asked { goal, pull: None }, re, now, out);
        }
        self.state = State::Looking { goal, re };
        let repo = self.repo.clone();
        self.call.spawn(Some(re), async move {
            let looked = match look {
                Some(look) => Some(look.await),
                None => None,
            };
            let pull = match pull {
                Some(number) => Some(repo.pull(number).await),
                None => None,
            };
            Reply::Looked(looked, pull)
        });
    }

    /// What to go on with after a look, or nothing if the task must not start. Says why.
    fn goes_on(
        &mut self,
        looked: Option<Looked>,
        pull: Option<Result<Pull, String>>,
        goal: Goal,
        re: u64,
        out: &mut Out,
    ) -> Option<Asked> {
        let goal = match looked {
            Some(looked) => self.news.goes_on(looked, goal, re, out)?,
            None => goal,
        };
        match pull {
            None => Some(Asked { goal, pull: None }),
            Some(Ok(pull)) if pull.is_open() => Some(Asked { goal, pull: Some(Arc::new(pull)) }),
            Some(Ok(Pull { number, merged, .. })) => {
                self.pull = None;
                self.keep();
                self.news.say(&Line::PullOver { number, merged }, Mood::Neutral, Some(re), out);
                None
            }
            Some(Err(why)) => {
                tracing::warn!(%why, "the pull request of the task could not be read");
                self.news.cannot_start(re, out);
                None
            }
        }
    }

    fn prepare(&mut self, asked: Asked, re: u64, now: u64, out: &mut Out) {
        let code = self.codes.draw(KIND, self.new_code);
        let goal = &asked.goal;
        let next = self.news.next_step(goal, self.confirm, &code);
        let on = asked.pull.as_ref().map_or_else(String::new, |pull| format!(", on pull request {}", pull.number));
        tracing::info!(target: PRIVATE, "task asked: {:?}{on}, on your Claude subscription. {next}", goal.words());
        let line = Line::Ready { agent: None, goal: self.news.repeated(goal) };
        match Waiting::new(asked, code, now).without_code(self.confirm) {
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

    fn start(&mut self, cleared: Cleared<Asked>, re: u64, out: &mut Out) {
        // The code makes its id one that nobody can guess.
        let (Asked { goal, pull }, code) = cleared.take();
        let began = unix_ms();
        let id = format!("{}-{code}", began / 1_000);
        let job = Running {
            id: id.clone(),
            goal: goal.words().into(),
            pull: pull.as_ref().map(|pull| pull.number),
            began,
            ..Running::default()
        };
        let (shown, told) = (self.news.show(job.subject()), job.told("starting"));
        self.state = State::Busy(Box::new(Run { job, shown }));
        if !self.keep() {
            self.state = State::Free;
            return self.news.cannot_start(re, out);
        }
        if let State::Busy(run) = &mut self.state {
            self.news.working(&mut run.shown, Note::Starting, told, out);
        }
        let routine = self.routine.clone();
        self.call
            .spawn(Some(re), async move { Reply::Started(routine.fire(&id, &goal.brief(), pull.as_deref()).await) });
    }

    /// A task can be stopped only on its page, so this lets go of it.
    fn cancel(&mut self, re: u64, out: &mut Out) {
        match &mut self.state {
            State::Free => {}
            State::Looking { .. } | State::Confirming(_) => {
                self.state = State::Free;
                self.news.say(&Line::Cancelling, Mood::Neutral, Some(re), out);
            }
            State::Busy(run) if run.job.session.is_some() => self.let_go(re, out),
            // As soon as it is known where it is.
            State::Busy(run) => run.job.stopping = Some(re),
        }
    }

    fn let_go(&mut self, re: u64, out: &mut Out) {
        if let State::Busy(run) = &self.state {
            let job = &run.job;
            let page = job.session.as_deref().map(routine::page).unwrap_or_default();
            tracing::warn!("task {} may still be running. Stop it there: {page}", job.id);
        }
        self.end(End::failed(Line::LetGo, Note::Cancelled, true), Some(re), out);
    }

    fn end(&mut self, end: End, re: Option<u64>, out: &mut Out) {
        let State::Busy(run) = std::mem::replace(&mut self.state, State::Free) else { return };
        let Run { job, shown } = *run;
        self.news.end(shown, end, job.told(""), re, out);
        self.keep();
    }

    fn take(&mut self, reply: Reply, re: Option<u64>, now: u64, out: &mut Out) {
        let reply = match reply {
            Reply::Looked(looked, pull) => {
                let State::Looking { goal, re } = &self.state else { return };
                let (goal, re) = (goal.clone(), *re);
                self.state = State::Free;
                if let Some(asked) = self.goes_on(looked, pull, goal, re, out) {
                    self.prepare(asked, re, now, out);
                }
                return;
            }
            reply => reply,
        };
        let State::Busy(run) = &mut self.state else { return };
        let Run { job, shown } = &mut **run;
        let id = job.id.clone();
        // One that ends by itself just after it was cancelled answers that too.
        let re = re.or(job.stopping);
        match reply {
            Reply::Looked(..) => {}
            Reply::Started(Ok(session)) => {
                tracing::info!("task {id} is running: {}", routine::page(&session));
                job.session = Some(session);
                // A new task leaves the pull request of the last one behind.
                self.pull = job.pull;
                self.news.working(shown, Note::Working, job.told("working"), out);
                self.news.started(shown, re, out);
                let stopping = job.stopping;
                self.keep();
                if let Some(re) = stopping {
                    self.let_go(re, out);
                }
            }
            Reply::Started(Err(Unstarted { why, may_run })) => {
                let page = if may_run { ". It may be running: look on claude.ai/code" } else { "" };
                tracing::warn!(%why, "task {id} did not start{page}");
                if may_run {
                    self.pull = job.pull;
                }
                self.end(News::unstarted(may_run), re, out);
            }
            Reply::Seen(Ok(Some(came))) => {
                tracing::info!(target: PRIVATE, "task {id} is done:\n{}\n{}", came.report, came.on_stream);
                self.pull = came.pull.or(job.pull);
                self.end(self.news.finished(None, &came), re, out);
            }
            Reply::Seen(Ok(None)) if unix_ms().saturating_sub(job.began) > system::get().jobs.task_minutes * 60_000 => {
                let page = job.session.as_deref().map(routine::page).unwrap_or_default();
                let minutes = system::get().jobs.task_minutes;
                tracing::warn!("task {id} opened nothing in {minutes} minutes. Look at its page: {page}");
                self.end(End::failed(Line::Failed, Note::Failed, false), re, out);
            }
            Reply::Seen(Ok(None)) => self.news.working(shown, Note::Working, job.told("working"), out),
            // It says nothing about the task, so it never ends one.
            Reply::Seen(Err(why)) => {
                tracing::warn!(%why, "task {id}");
                self.news.unseen(shown, job.told("not known now, because GitHub could not be read"), re, out);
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
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if self.news.is_command(sig)
            && let Some(cmd) = sig.read::<Cmd>()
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
        let State::Busy(run) = &self.state else { return };
        let job = &run.job;
        if job.session.is_some() && now >= self.next_poll {
            self.next_poll = now + poll_ms();
            let (repo, id, pull) = (self.repo.clone(), job.id.clone(), job.pull);
            self.call.spawn(None, async move { Reply::Seen(repo.came(&id, pull).await) });
        }
    }
}

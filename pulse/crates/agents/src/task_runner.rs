//! Hands a job to a routine on claude.ai, which runs on the owner's Claude subscription: a task. Nothing tells a
//! program how a task goes, so it is over when a pull request or issue with its id is on GitHub.
//! While its pull request is open, the host can ask for more rounds on it. Each is a run of its own,
//! with its own id. One runs at a time.

use crate::{
    budget::{load, save},
    github::{Pull, Repo},
    job::{Call, Came, End, Finished, Looked, News, Shown, Subject, TASK as KIND, Unstarted, new_id, poll_ms},
    job_words::{Line, Note},
    kit::{Kit, Wish},
    known::{Cost, Known, Told},
    routine::{self, Routine},
};
use pulse_link::{Grant, Node, Out, PRIVATE, unix_ms};
use pulse_settings::{
    cast::Cast,
    jobs::{GitHub, TaskTable},
    system,
};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Command},
    persona::{self, Mood},
    stage,
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};

/// Under the folder of `pulse.toml`.
const KEPT: &str = "cache/task.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Running {
    id: String,
    /// Its id on claude.ai. `None` until it is there.
    session: Option<String>,
    agent: Option<String>,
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
        Subject { id: self.id.clone(), agent: self.agent.clone(), goal: self.goal.clone() }
    }

    /// What the personas know of it when it is at `state`.
    fn told(&self, state: &str) -> Told {
        Told { agent: self.agent.clone(), state: state.into(), cost: Cost::Plan, began: self.began, ..Told::default() }
    }
}

/// A task under way, and what is shown of it.
struct Run {
    job: Running,
    shown: Shown,
}

struct Asked {
    wish: Wish,
    /// The pull request to go on with, if it is another round.
    pull: Option<Pull>,
}

enum State {
    Free,
    /// GitHub is looked at, before the first task, for an issue and before another round.
    Looking {
        wish: Wish,
        re: u64,
    },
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
    kit: Kit,
    routine: Routine,
    repo: Repo,
    file: PathBuf,
    news: News,
    state: State,
    /// What the newest task opened, if that is a pull request. It may be merged or closed by now.
    pull: Option<u64>,
    call: Call<Reply>,
    next_poll: u64,
}

impl TaskRunner {
    pub fn new(table: &TaskTable, github: &GitHub, kit: Kit, cast: &Cast) -> Result<Self, String> {
        let file = kit.home().join(KEPT);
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
                news.next_teller();
                State::Busy(Box::new(Run { shown: news.show(job.subject()), job }))
            }
            None => State::Free,
        };
        Ok(Self {
            kit,
            routine: Routine::of(table, &github.base)?,
            repo: Repo::of(github)?,
            file,
            news,
            state,
            pull,
            call: Call::none(),
            next_poll: 0,
        })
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

    fn command(&mut self, cmd: &Cmd, re: u64, out: &mut Out) {
        match cmd.cmd {
            Command::Task | Command::Round => {
                self.ask(&cmd.args, cmd.cmd == Command::Round, re, out);
            }
            Command::Cancel if KIND.is_meant(&cmd.args) => self.cancel(&cmd.args, re, out),
            Command::Forget => self.news.told_to_forget(&cmd.args),
            _ => {}
        }
    }

    /// `more` is another round on the pull request of the newest task.
    fn ask(&mut self, said: &str, more: bool, re: u64, out: &mut Out) {
        let busy = !matches!(self.state, State::Free);
        let Some(wish) = self.news.wish(&self.kit, said, busy, re, out) else { return };
        let pull = self.pull.filter(|_| more);
        if more && pull.is_none() {
            return self.news.say(&Line::NothingOpen, Mood::Neutral, Some(re), out);
        }
        let look = self.news.look(&wish.goal);
        if look.is_none() && pull.is_none() {
            return self.start(Asked { wish, pull: None }, re, out);
        }
        self.state = State::Looking { wish, re };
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
        wish: Wish,
        re: u64,
        out: &mut Out,
    ) -> Option<Asked> {
        let wish = match looked {
            Some(looked) => self.news.goes_on(looked, wish, re, out)?,
            None => wish,
        };
        match pull {
            None => Some(Asked { wish, pull: None }),
            Some(Ok(pull)) if pull.is_open() => Some(Asked { wish, pull: Some(pull) }),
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

    fn start(&mut self, asked: Asked, re: u64, out: &mut Out) {
        let Asked { wish: Wish { agent, with, goal }, pull } = asked;
        let on = pull.as_ref().map_or_else(String::new, |pull| format!(", on pull request {}", pull.number));
        let stop = self.news.how_to_stop();
        tracing::info!(target: PRIVATE, "task asked: {:?}{on}, on your Claude subscription. {stop}", goal.words());
        let by = self.news.teller();
        let Some(pack) = self.news.pack(&self.kit, (agent.as_deref(), &with), by, Some(re), out) else { return };
        let (began, id) = (unix_ms(), new_id());
        let brief = match self.routine.brief(&id, &pack, &goal.brief(), pull.as_ref()) {
            Ok(brief) => brief,
            Err(why) => {
                tracing::warn!("the task does not start: {why}");
                return self.news.cannot_start(re, out);
            }
        };
        let job = Running {
            id,
            agent,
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
        self.call.spawn(Some(re), async move { Reply::Started(routine.fire(&brief).await) });
    }

    /// A task can be stopped only on its page, so this lets go of it.
    fn cancel(&mut self, said: &str, re: u64, out: &mut Out) {
        let agent = match &self.state {
            State::Free => None,
            State::Looking { wish, .. } => wish.agent.as_ref(),
            State::Busy(run) => run.job.agent.as_ref(),
        };
        // `!cancel coder` may be about a session.
        if !KIND.is_named(said) && self.kit.named_in(said).is_some_and(|named| Some(&named) != agent) {
            return;
        }
        match &mut self.state {
            State::Free => {}
            State::Looking { .. } => {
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

    fn take(&mut self, reply: Reply, re: Option<u64>, out: &mut Out) {
        let reply = match reply {
            Reply::Looked(looked, pull) => {
                let State::Looking { wish, re } = &self.state else { return };
                let (wish, re) = (wish.clone(), *re);
                self.state = State::Free;
                if let Some(asked) = self.goes_on(looked, pull, wish, re, out) {
                    self.start(asked, re, out);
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
        hear: &[host::DO_TASK, host::DO_ROUND, host::DO_CANCEL, host::DO_FORGET],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(cmd) = Cmd::of(sig) {
            self.command(&cmd, sig.n, out);
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        match self.call.came() {
            Came::NotYet => return,
            Came::Idle => {}
            Came::Reply(reply, re) => self.take(reply, re, out),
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

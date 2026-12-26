//! Hands a job to a routine on claude.ai, which runs on the owner's Claude subscription: a task. Nothing tells a
//! program how a task goes, so it is over when a pull request or issue with its id is on GitHub.
//! Any number run at once, and no one waits for another. While the pull request of one is open, the host can ask
//! for more rounds on it. Each is a run of its own, with its own id, and only those on the same pull request go one after
//! another.

use crate::{
    budget::{load, save},
    github::{Newest, Pull, Repo},
    issue::Goal,
    job::{
        Call, Came, End, Finished, Looked, Meant, News, Open, Shown, Subject, TASK as KIND, Turn, Unstarted, new_id,
        poll_ms,
    },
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
    job,
    persona::{self, Mood},
    stage,
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::Duration};

/// How long Pulse goes on looking for what a task opened after it was told as over, and how often. Most open nothing any more.
const LATE_MS: u64 = 24 * 60 * 60_000;
const LATE_LOOK_MS: u64 = 60_000;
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
    /// Its start.
    call: Call<Result<String, Unstarted>>,
}

/// What came of a look at GitHub before a task: what [`News::look`] saw, and the pull request to go on with.
type Seen = (Option<Looked>, Option<Result<Pull, String>>);

/// What the host asked for, while GitHub is looked at for it.
struct Asked {
    wish: Wish,
    turn: Turn,
    /// The pull request to go on with, if it is another round.
    on: Option<u64>,
    call: Call<Seen>,
}

/// A round that starts when the one before it on the same pull request is over.
#[derive(Clone, Serialize, Deserialize)]
struct Later {
    pull: u64,
    agent: Option<String>,
    with: Vec<String>,
    goal: String,
}

/// A task that was told as over, or whose start was cut off, while it may still open something.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Late {
    job: Running,
    /// Since when, in unix milliseconds.
    since: u64,
}

impl Late {
    fn new(job: Running) -> Self {
        Self { job, since: unix_ms() }
    }
}

/// What is kept between runs of the hub.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    jobs: Vec<Running>,
    pulls: Vec<u64>,
    later: Vec<Later>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    late: Vec<Late>,
    /// The only ones, in a file from before there could be several.
    #[serde(skip_serializing)]
    job: Option<Running>,
    #[serde(skip_serializing)]
    pull: Option<u64>,
}

pub struct TaskRunner {
    kit: Kit,
    routine: Routine,
    repo: Repo,
    file: PathBuf,
    news: News,
    asked: Vec<Asked>,
    /// Those under way, the oldest first.
    runs: Vec<Run>,
    later: Vec<Later>,
    late: Vec<Late>,
    /// The pull requests of tasks, the newest last. One may be merged or closed by now.
    pulls: Vec<u64>,
    /// One look at GitHub tells of all that are under way.
    look: Call<Result<Newest, String>>,
    last_look: Option<u64>,
}

impl TaskRunner {
    pub fn new(table: &TaskTable, github: &GitHub, kit: Kit, cast: &Cast) -> Result<Self, String> {
        let file = kit.home().join(KEPT);
        let mut kept = load::<Kept>(&file).map(Option::unwrap_or_default).unwrap_or_else(|_| {
            tracing::warn!("{} is damaged, so tasks that were under way are not followed", file.display());
            Kept::default()
        });
        kept.jobs.extend(kept.job.take());
        kept.pulls.extend(kept.pull.take());
        let mut news = News::new(KIND, table.into(), github, &[&table.routine_token], cast);
        let mut runs = vec![];
        let mut found = false;
        for job in kept.jobs {
            if job.session.is_none() {
                tracing::warn!("task {} was cut off while starting: look for it on claude.ai/code", job.id);
                kept.late.push(Late::new(job));
                found = true;
                continue;
            }
            tracing::info!(task = %job.id, "following a task from before the restart");
            let by = news.next_teller();
            runs.push(Run { shown: news.show(by, job.subject()), job, call: Call::none() });
        }
        let node = Self {
            kit,
            routine: Routine::of(table, &github.base)?,
            repo: Repo::of(github)?,
            file,
            news,
            asked: vec![],
            runs,
            later: kept.later,
            late: kept.late,
            pulls: kept.pulls,
            look: Call::none(),
            last_look: None,
        };
        // Else its day would begin again with each restart.
        if found {
            node.keep();
        }
        Ok(node)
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
        for run in &self.runs {
            self.news.know(&run.shown, run.job.told("working"));
        }
        self
    }

    /// False if the tasks could not be written down.
    fn keep(&self) -> bool {
        let jobs = self.runs.iter().map(|run| run.job.clone()).collect();
        let (pulls, later, late) = (self.pulls.clone(), self.later.clone(), self.late.clone());
        let kept = Kept { jobs, pulls, later, late, ..Kept::default() };
        let written = save(&self.file, &kept);
        if let Err(e) = &written {
            tracing::warn!(%e, "tasks will be forgotten if the hub restarts");
        }
        written.is_ok()
    }

    fn command(&mut self, cmd: &Cmd, re: u64, out: &mut Out) {
        match cmd.cmd {
            Command::Task => {
                if let Some((wish, turn)) = self.news.wish(&self.kit, &cmd.args, re, out) {
                    self.look_at(wish, turn, None, out);
                }
            }
            Command::Round => self.round(&cmd.args, re, out),
            Command::Cancel if KIND.is_meant(&cmd.args) => self.cancel(&cmd.args, re, out),
            Command::Forget => self.news.told_to_forget(&cmd.args),
            _ => {}
        }
    }

    /// Another round on the pull request that the host names, or on the newest one of a task.
    fn round(&mut self, said: &str, re: u64, out: &mut Out) {
        let Some((mut wish, turn)) = self.news.wish(&self.kit, said, re, out) else { return };
        let named = numbered(wish.goal.words()).map(|(number, goal)| (number, goal.to_string()));
        let on = match named {
            None => self.pulls.last().copied(),
            Some((_, goal)) if goal.is_empty() => {
                return self.news.answer(&turn, &Line::SayWhat, Mood::Neutral, out);
            }
            Some((number, goal)) => {
                // The branch of anybody else's could hold orders for Claude.
                if !self.pulls.contains(&number) {
                    return self.news.answer(&turn, &Line::NotATasks(number), Mood::Neutral, out);
                }
                wish.goal = Goal::said(&goal);
                Some(number)
            }
        };
        let Some(on) = on else { return self.news.answer(&turn, &Line::NothingOpen, Mood::Neutral, out) };
        // Two at once on one branch would write over each other.
        if self.is_taken(on) {
            let Wish { agent, with, goal } = wish;
            self.later.push(Later { pull: on, agent, with, goal: goal.words().into() });
            if !self.keep() {
                self.later.pop();
                return self.news.cannot_start(&turn, out);
            }
            return self.news.answer(&turn, &Line::WaitsFor(on), Mood::Neutral, out);
        }
        self.look_at(wish, turn, Some(on), out);
    }

    /// Whether a round on this pull request is under way or about to start.
    fn is_taken(&self, pull: u64) -> bool {
        self.runs.iter().any(|run| run.job.pull == Some(pull)) || self.asked.iter().any(|one| one.on == Some(pull))
    }

    /// Looks at GitHub if there is something to see before this starts.
    fn look_at(&mut self, wish: Wish, turn: Turn, on: Option<u64>, out: &mut Out) {
        let look = self.news.look(&wish.goal);
        if look.is_none() && on.is_none() {
            return self.start(wish, turn, None, out);
        }
        let (repo, mut call) = (self.repo.clone(), Call::none());
        call.spawn(turn.re, async move {
            let looked = match look {
                Some(look) => Some(look.await),
                None => None,
            };
            let pull = match on {
                Some(number) => Some(repo.pull(number).await),
                None => None,
            };
            (looked, pull)
        });
        self.asked.push(Asked { wish, turn, on, call });
    }

    /// Goes on after a look, unless the task must not start. Says why.
    fn seen(&mut self, asked: Asked, (looked, pull): Seen, out: &mut Out) {
        let Asked { wish, turn, .. } = asked;
        let wish = match looked {
            Some(looked) => self.news.goes_on(looked, wish, &turn, out),
            None => Some(wish),
        };
        let Some(wish) = wish else { return };
        match pull {
            None => self.start(wish, turn, None, out),
            Some(Ok(pull)) if pull.is_open() => self.start(wish, turn, Some(pull), out),
            Some(Ok(Pull { number, merged, .. })) => {
                self.pulls.retain(|pull| *pull != number);
                self.keep();
                self.news.answer(&turn, &Line::PullOver { number, merged }, Mood::Neutral, out);
            }
            Some(Err(why)) => {
                tracing::warn!(%why, "the pull request of the task could not be read");
                self.news.cannot_start(&turn, out);
            }
        }
    }

    fn start(&mut self, wish: Wish, turn: Turn, pull: Option<Pull>, out: &mut Out) {
        let Wish { agent, with, goal } = wish;
        let on = pull.as_ref().map_or_else(String::new, |pull| format!(", on pull request {}", pull.number));
        let stop = self.news.how_to_stop();
        tracing::info!(target: PRIVATE, "task asked: {:?}{on}, on your Claude subscription. {stop}", goal.words());
        let (by, re) = (turn.by.clone(), turn.re);
        let Some(pack) = self.news.pack(&self.kit, (agent.as_deref(), &with), by, re, out) else { return };
        let (began, id) = (unix_ms(), new_id());
        let brief = match self.routine.brief(&id, &pack, &goal.brief(), pull.as_ref()) {
            Ok(brief) => brief,
            Err(why) => {
                tracing::warn!("the task does not start: {why}");
                return self.news.cannot_start(&turn, out);
            }
        };
        let pull = pull.map(|pull| pull.number);
        let job = Running { id, agent, goal: goal.words().into(), pull, began, ..Running::default() };
        let shown = self.news.show(turn.by.clone(), job.subject());
        self.runs.push(Run { job, shown, call: Call::none() });
        if !self.keep() {
            self.runs.pop();
            return self.news.cannot_start(&turn, out);
        }
        let routine = self.routine.clone();
        if let Some(Run { job, shown, call }) = self.runs.last_mut() {
            self.news.working(shown, Note::Starting, job.told("starting"), out);
            call.spawn(re, async move { routine.fire(&brief).await });
        }
    }

    /// A task can be stopped only on its page, so this lets go of it.
    fn cancel(&mut self, said: &str, re: u64, out: &mut Out) {
        // Places in the lists: under way, waiting, asked for.
        let runs = self.runs.iter().enumerate().filter(|(_, run)| run.job.stopping.is_none());
        let runs: Vec<_> = runs.collect();
        let open: Vec<Open> = runs
            .iter()
            .map(|(_, run)| Open { agent: run.job.agent.as_deref(), goal: &run.job.goal, is_new: false })
            .chain(self.later.iter().map(|one| Open { agent: one.agent.as_deref(), goal: &one.goal, is_new: false }))
            .chain(self.asked.iter().map(|Asked { wish, .. }| Open {
                agent: wish.agent.as_deref(),
                goal: wish.goal.words(),
                is_new: true,
            }))
            .collect();
        let stopped: Vec<usize> = match KIND.meant(&self.kit, said, &open) {
            Meant::Nothing => return,
            Meant::Unclear => return self.news.which_one(&open, re, out),
            Meant::All => {
                let stopped = runs.iter().map(|(at, _)| *at).collect();
                if !self.later.is_empty() || !self.asked.is_empty() {
                    self.news.say(&Line::Cancelling, Mood::Neutral, Some(re), out);
                }
                self.later.clear();
                self.asked.clear();
                stopped
            }
            Meant::One(at) if at < runs.len() => vec![runs[at].0],
            Meant::One(at) => {
                match at - runs.len() {
                    at if at < self.later.len() => drop(self.later.remove(at)),
                    at => drop(self.asked.remove(at - self.later.len())),
                }
                self.news.say(&Line::Cancelling, Mood::Neutral, Some(re), out);
                vec![]
            }
        };
        self.keep();
        // From the end, because one that is let go of leaves the list.
        for at in stopped.into_iter().rev() {
            self.runs[at].job.stopping = Some(re);
            // Else as soon as it is known where it is.
            if self.runs[at].job.session.is_some() {
                self.let_go(at, re, out);
            }
        }
    }

    fn let_go(&mut self, at: usize, re: u64, out: &mut Out) {
        let job = &self.runs[at].job;
        let page = job.session.as_deref().map(routine::page).unwrap_or_default();
        tracing::warn!("task {} may still be running. Stop it there: {page}", job.id);
        self.end(at, End::failed(Line::LetGo, Note::Cancelled, true), Some(re), out);
    }

    fn end(&mut self, at: usize, end: End, re: Option<u64>, out: &mut Out) {
        let Run { job, shown, .. } = self.runs.remove(at);
        self.news.end(shown, end, job.told(""), re, out);
        self.keep();
    }

    fn started(&mut self, at: usize, started: Result<String, Unstarted>, re: Option<u64>, out: &mut Out) {
        let Run { job, shown, .. } = &mut self.runs[at];
        match started {
            Ok(session) => {
                tracing::info!("task {} is running: {}", job.id, routine::page(&session));
                job.session = Some(session);
                self.news.working(shown, Note::Working, job.told("working"), out);
                self.news.started(shown, job.pull, re, out);
                let stopping = job.stopping;
                self.keep();
                if let Some(re) = stopping {
                    self.let_go(at, re, out);
                }
            }
            Err(Unstarted { why, may_run }) => {
                let page = if may_run { ". It may be running: look on claude.ai/code" } else { "" };
                tracing::warn!(%why, "task {} did not start{page}", job.id);
                if may_run && job.stopping.is_none() {
                    self.late.push(Late::new(job.clone()));
                }
                self.end(at, News::unstarted(may_run), re, out);
            }
        }
    }

    /// What a look at GitHub says about the task at this place.
    fn looked(&mut self, at: usize, newest: &Result<Newest, String>, out: &mut Out) {
        let Run { job, shown, .. } = &mut self.runs[at];
        let newest = match newest {
            Ok(newest) => newest,
            // It says nothing about the task, so it never ends one.
            Err(_) => {
                let told = job.told("not known now, because GitHub could not be read");
                return self.news.unseen(shown, told, None, out);
            }
        };
        let minutes = system::get().jobs.task_minutes;
        if let Some(came) = newest.came(&job.id, job.pull) {
            let job = job.clone();
            let end = self.done(&job, &came);
            self.end(at, end, None, out);
        } else if unix_ms().saturating_sub(job.began) > minutes * 60_000 {
            let page = job.session.as_deref().map(routine::page).unwrap_or_default();
            tracing::warn!("task {} opened nothing in {minutes} minutes. Look at its page: {page}", job.id);
            self.late.push(Late::new(job.clone()));
            self.end(at, End::failed(Line::Failed, Note::Failed, false), None, out);
        } else {
            self.news.working(shown, Note::Working, job.told("working"), out);
        }
    }

    /// A task whose result is on GitHub. More rounds can follow on it.
    fn done(&mut self, job: &Running, came: &Finished) -> End {
        tracing::info!(target: PRIVATE, "task {} is done:\n{}\n{}", job.id, came.report, came.on_stream);
        if let Some(pull) = came.pull.or(job.pull) {
            self.pulls.retain(|other| *other != pull);
            self.pulls.push(pull);
            let over = self.pulls.len().saturating_sub(system::get().jobs.rounds);
            self.pulls.drain(..over);
        }
        self.news.finished(job.agent.clone(), came)
    }

    /// Tells of those that opened something after all, and gives up on the oldest.
    fn looked_late(&mut self, newest: &Newest, out: &mut Out) {
        let before = self.late.len();
        for late in std::mem::take(&mut self.late) {
            if let Some(came) = newest.came(&late.job.id, late.job.pull) {
                let by = self.news.next_teller();
                let shown = self.news.show(by, late.job.subject());
                let end = self.done(&late.job, &came);
                self.news.end(shown, end, late.job.told(""), None, out);
            } else if unix_ms().saturating_sub(late.since) < LATE_MS {
                self.late.push(late);
            }
        }
        if self.late.len() != before {
            self.keep();
        }
    }

    /// Whether to look at GitHub now. For those that are late that is seldom.
    fn is_look_due(&self, now: u64) -> bool {
        let runs = self.runs.iter().any(|run| run.job.session.is_some());
        let every = if runs { poll_ms() } else { LATE_LOOK_MS };
        (runs || !self.late.is_empty())
            && self.look.is_idle()
            && self.last_look.is_none_or(|last| now >= last.saturating_add(every))
    }

    /// Starts the rounds whose pull request is free again. No command of the host is answered then.
    fn start_later(&mut self, out: &mut Out) {
        while let Some(at) = self.later.iter().position(|one| !self.is_taken(one.pull)) {
            let Later { pull, agent, with, goal } = self.later.remove(at);
            self.keep();
            let turn = Turn { by: self.news.next_teller(), re: None };
            self.look_at(Wish { agent, with, goal: Goal::said(&goal) }, turn, Some(pull), out);
        }
    }
}

/// "#12 make it smaller", as the number and the rest.
fn numbered(goal: &str) -> Option<(u64, &str)> {
    let (number, rest) = goal.strip_prefix('#')?.split_once(char::is_whitespace).unwrap_or((&goal[1..], ""));
    Some((number.trim_end_matches([',', ':']).parse().ok()?, rest.trim()))
}

impl Node for TaskRunner {
    const WHO: &str = "task-runner";
    const MAY: Grant = Grant {
        say: &[
            persona::OFFER_ATTENTION,
            job::TASK_START,
            job::TASK_DONE,
            job::TASK_FAILED,
            job::TASK_MERGED,
            stage::PUT,
        ],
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
        let mut at = 0;
        while at < self.asked.len() {
            match self.asked[at].call.came() {
                Came::NotYet => at += 1,
                Came::Reply(seen, _) => {
                    let asked = self.asked.remove(at);
                    self.seen(asked, seen, out);
                }
                Came::Idle => {
                    let asked = self.asked.remove(at);
                    self.news.cannot_start(&asked.turn, out);
                }
            }
        }
        // From the end, because one that is over leaves the list.
        for at in (0..self.runs.len()).rev() {
            if let Came::Reply(started, re) = self.runs[at].call.came() {
                self.started(at, started, re, out);
            }
        }
        if let Came::Reply(newest, _) = self.look.came() {
            if let Err(why) = &newest {
                tracing::warn!(%why, "nobody knows how the tasks are doing");
            }
            for at in (0..self.runs.len()).rev() {
                if self.runs[at].job.session.is_some() {
                    self.looked(at, &newest, out);
                }
            }
            if let Ok(newest) = &newest {
                self.looked_late(newest, out);
            }
        }
        self.start_later(out);
        if self.is_look_due(now) {
            self.last_look = Some(now);
            let repo = self.repo.clone();
            self.look.spawn(None, async move { repo.newest().await });
        }
        self.news.tick(now, out);
    }
}

//! Hands a job to one of the host's own agents, on the API key: a session. It stops at a limit
//! in dollars, and its agent never asks anything. Each goes its own way from the moment it is asked for, and waits
//! for no other. Only the money for the day is shared: one that it cannot pay yet starts when others give some back.

use crate::{
    budget::{Book, DAY_FULL, Day, Spent, dollars, load, save, worst_case},
    claude::{Ask, ask, quoted, unhurried},
    cloud::{self, Made, Order, Progress, Usage, Workshop},
    job::{
        Call, Came, End, Finished, Looked, Meant, News, Open, SESSION as KIND, Shown, Subject, Turn, Unstarted, new_id,
        poll_ms,
    },
    job_words::{Line, Note},
    kit::{Kit, Wish},
    known::{Cost, Known, Told},
    watch::Watch,
};
use anthropic::Client;
use pulse_link::{Grant, Node, Out, PRIVATE, unix_ms};
use pulse_settings::{
    Language,
    cast::Cast,
    config::Model,
    jobs::{GitHub, SessionTable},
    prompts, system,
};
use pulse_wire::{
    Signal,
    claude::{self, Done, Work},
    host::{self, Cmd, Command},
    job,
    persona::{self, Mood},
    stage,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{path::Path, sync::Arc, time::Duration};

/// In `cache` under the folder of `pulse.toml`, and the name under which the limit of the day counts sessions.
pub(crate) const KEPT: &str = "session.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Running {
    id: String,
    /// Its id at Anthropic. `None` until it is there.
    session: Option<String>,
    agent: String,
    goal: String,
    /// The most it may spend.
    max_usd: f64,
    /// When it was started, in unix milliseconds.
    began: u64,
    /// The command that cancelled it.
    #[serde(skip)]
    stopping: Option<u64>,
    /// As far as it is known.
    #[serde(skip)]
    used: Usage,
}

impl Running {
    fn subject(&self) -> Subject {
        Subject { id: self.id.clone(), agent: Some(self.agent.clone()), goal: self.goal.clone() }
    }
}

/// A session under way, with its own call and card.
struct Run {
    job: Running,
    shown: Shown,
    call: Call<Reply>,
    next_poll: u64,
}

impl Run {
    fn new(job: Running, by: Option<String>, news: &News) -> Self {
        Self { shown: news.show(by, job.subject()), job, call: Call::none(), next_poll: 0 }
    }

    /// Looks at it when that is due, or stops it if the host said so. It has to exist, and no call may be in flight.
    fn follow(&mut self, client: &Client, now: u64) {
        let Some(session) = self.job.session.clone().filter(|_| self.call.is_idle()) else { return };
        let client = client.clone();
        if let re @ Some(_) = self.job.stopping {
            self.call.spawn(re, async move {
                let sent = cloud::stop(&client, &session).await;
                Reply::Stopped(sent, cloud::spent(&client, &session).await)
            });
        } else if now >= self.next_poll {
            self.next_poll = now + poll_ms();
            self.call.spawn(None, async move {
                let seen = cloud::progress(&client, &session).await;
                let used = if seen.is_ok() { cloud::spent(&client, &session).await } else { None };
                Reply::Seen(seen, used)
            });
        }
    }
}

/// A session that starts once the day can pay for it.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Next {
    id: String,
    agent: String,
    /// As it is shown, and as the agent gets it.
    goal: String,
    brief: String,
    /// What the host added by name.
    with: Vec<String>,
    max_usd: f64,
    /// Who tells about it. After a restart that is whose turn it is.
    #[serde(skip)]
    by: Option<String>,
}

/// What the host asked for and is not handed over yet: GitHub is looked at for it, or a model is choosing the agent.
struct Asked {
    wish: Wish,
    turn: Turn,
    call: Call<Found>,
    /// Its call still tells what it cost.
    cancelled: bool,
}

/// What is kept between runs of the hub.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    made: Made,
    jobs: Vec<Running>,
    /// The only one, in a file from before there could be several.
    #[serde(skip_serializing)]
    job: Option<Running>,
    waiting: Vec<Next>,
    spent: Spent,
}

fn read(file: &Path) -> Result<Kept, String> {
    let mut kept = load::<Kept>(file)?.unwrap_or_default();
    kept.jobs.extend(kept.job.take());
    Ok(kept)
}

/// What a file says that sessions cost, with all that those under way may use up.
pub(crate) fn book(file: &Path) -> Result<Book, String> {
    let Kept { jobs, spent, .. } = read(file)?;
    Ok(Book { spent, open: jobs.iter().map(|job| (job.began, job.max_usd)).collect(), ..Book::default() })
}

#[derive(Deserialize)]
struct Pick {
    agent: String,
}

/// What came of a call for one that is asked for.
enum Found {
    Looked(Looked),
    /// The agent, and what choosing cost above the worst case already counted, in dollars.
    Picked(Result<Pick, String>, f64),
}

/// What came of a call about one that is under way.
enum Reply {
    Started(Result<String, Unstarted>),
    /// Where it stands, and what it has used if that was read.
    Seen(Result<Progress, String>, Option<Usage>),
    Stopped(Result<(), String>, Option<Usage>),
    /// It reached its limit, and this is its open pull request.
    Opened(Result<Option<Finished>, String>),
}

pub struct SessionRunner {
    table: SessionTable,
    github: GitHub,
    deny: Vec<String>,
    client: Client,
    kit: Kit,
    news: News,
    asked: Vec<Asked>,
    /// Those under way, the oldest first.
    runs: Vec<Run>,
    /// Those that start once the day can pay for them, in their order.
    waiting: Vec<Next>,
    workshop: Arc<Workshop>,
    spent: Spent,
    day: Day,
    /// Whether viewers may follow the agent's steps and what it uses.
    watched: bool,
    /// One for each choice of an agent under way. A cancelled one may still run beside the next.
    picks: Vec<Watch>,
}

impl SessionRunner {
    pub fn new(table: SessionTable, github: GitHub, kit: Kit, cast: &Cast, client: Client) -> Self {
        let read = read(&kit.home().join("cache").join(KEPT));
        // Spending found out only now, which is written down at once.
        let mut found = read.is_err();
        let mut kept = read.unwrap_or_else(|why| {
            tracing::warn!("{why}");
            let mut kept = Kept::default();
            kept.spent.add(unix_ms(), table.max_usd_per_day);
            kept
        });
        let mut news = News::new(KIND, (&table).into(), &github, &[], cast);
        let mut runs = vec![];
        for job in kept.jobs {
            // It may be there all the same, and then it may spend all it was allowed.
            if job.session.is_none() {
                tracing::warn!("session {} was cut off while starting: check the Console", job.id);
                kept.spent.add(unix_ms(), job.max_usd);
                found = true;
                continue;
            }
            tracing::info!(session = %job.id, "following a session from before the restart");
            let by = news.next_teller();
            runs.push(Run::new(job, by, &news));
        }
        for next in &mut kept.waiting {
            tracing::info!("session {} for the {} still waits for its turn", next.id, next.agent);
            next.by = news.next_teller();
        }
        let node = Self {
            news,
            table,
            github,
            deny: cast.deny.clone(),
            client,
            kit,
            asked: vec![],
            runs,
            waiting: kept.waiting,
            workshop: Arc::new(Workshop::with(kept.made)),
            spent: kept.spent,
            day: Day::default(),
            watched: false,
            picks: vec![],
        };
        if found {
            node.keep();
        }
        node
    }

    /// Asks `url` instead of GitHub, so a test can answer.
    pub fn served_by(mut self, url: &str) -> Self {
        self.news.at(url);
        self
    }

    /// Leaves out the look at GitHub before the first session, for tests.
    pub fn trusting_github(mut self) -> Self {
        self.news.trusting();
        self
    }

    /// Shares the limit of the day with the features that ask Claude by themselves.
    pub fn within(mut self, day: Day) -> Self {
        self.day = day;
        self.count();
        self
    }

    /// Whether viewers may follow a session: the kind of step it is on, and what it used.
    pub fn watched(mut self, on: bool) -> Self {
        self.watched = on;
        self
    }

    /// Shares what a session does with every persona, one from before a restart too.
    pub fn knowing(mut self, known: Known) -> Self {
        self.news.share(known);
        for run in &self.runs {
            self.news.know(&run.shown, told(&run.job, "working"));
        }
        self
    }

    /// Whether one that may cost this much can start now. Beside others only with all of it, because with less it would
    /// stop half way, and it gets more when they have ended.
    fn has_room(&self, max_usd: f64) -> bool {
        self.runs.is_empty() || self.left_usd().min(self.day.left_usd()) >= max_usd
    }

    /// What those under way may still use up.
    fn running_usd(&self) -> f64 {
        self.runs.iter().map(|run| run.job.max_usd).sum()
    }

    /// Of what all sessions may spend.
    fn left_usd(&self) -> f64 {
        self.table.max_usd_per_day - self.spent.today(unix_ms()) - self.running_usd()
    }

    /// Tells the others what sessions cost. Each that is under way counts with all that it may use up.
    fn count(&self) {
        self.day.put(KEPT, &self.spent, self.running_usd());
    }

    /// False if what sessions cost could not be written down.
    fn keep(&self) -> bool {
        self.count();
        let jobs = self.runs.iter().map(|run| run.job.clone()).collect();
        let (made, waiting, spent) = (self.workshop.made(), self.waiting.clone(), self.spent.clone());
        let kept = Kept { made, jobs, job: None, waiting, spent };
        let written = save(&self.kit.home().join("cache").join(KEPT), &kept);
        if let Err(e) = &written {
            tracing::warn!(%e, "sessions and their cost will be forgotten if the hub restarts");
        }
        written.is_ok()
    }

    fn command(&mut self, cmd: &Cmd, re: u64, out: &mut Out) {
        match cmd.cmd {
            Command::Session => self.ask(&cmd.args, re, out),
            Command::Cancel if KIND.is_meant(&cmd.args) => self.cancel(&cmd.args, re, out),
            Command::Forget => self.news.told_to_forget(&cmd.args),
            _ => {}
        }
    }

    fn ask(&mut self, said: &str, re: u64, out: &mut Out) {
        let Some((wish, turn)) = self.news.wish(&self.kit, said, re, out) else { return };
        let Some(look) = self.news.look(&wish.goal) else { return self.assign(wish, turn, out) };
        let mut call = Call::none();
        call.spawn(Some(re), async move { Found::Looked(look.await) });
        self.asked.push(Asked { wish, turn, call, cancelled: false });
    }

    /// Finds somebody for a job if the host named nobody.
    fn assign(&mut self, wish: Wish, turn: Turn, out: &mut Out) {
        let agents = self.kit.agents();
        let only = agents.keys().next().filter(|_| agents.len() == 1);
        if let Some(agent) = wish.agent.clone().or_else(|| only.cloned()) {
            return self.prepare(agent, wish, turn, out);
        }
        let mut data: String = agents.iter().map(|(name, a)| format!("{name}: {}\n", a.description.trim())).collect();
        data += &format!("<job>{}</job>", quoted(wish.goal.words()));
        let mut names: Vec<&str> = agents.keys().map(String::as_str).collect();
        names.push("");
        let schema = json!({
            "type": "object",
            "properties": {"agent": {"type": "string", "enum": names}},
            "required": ["agent"],
            "additionalProperties": false,
        });
        let told = prompts::get().jobs.pick.as_str();
        // Counted before it is spent, so that nothing is forgotten if this node stops meanwhile.
        let worst =
            dollars(worst_case(Model::Haiku, (told.len() + data.len()) as u64, system::get().claude.pick_tokens));
        if self.day.give(KEPT, worst, worst).is_none() {
            return self.nothing_left(turn.by, turn.re, out);
        }
        self.spent.add(unix_ms(), worst);
        self.keep();
        let mut pick = Watch::new(Work::Session, &self.deny, false);
        pick.on = self.watched;
        let teller = pick.start(out);
        if self.watched {
            self.picks.push(pick);
        }
        let client = self.client.clone();
        let mut call = Call::none();
        call.spawn(turn.re, async move {
            let request = Ask {
                model: Model::Haiku,
                system: told,
                data: &data,
                schema,
                max_tokens: system::get().claude.pick_tokens,
                limit: unhurried(),
                tool: None,
            };
            let (pick, cost) = ask(&client, request, &teller).await;
            Found::Picked(pick, cost as f64 / 1e9 - worst)
        });
        self.asked.push(Asked { wish, turn, call, cancelled: false });
    }

    /// The log says which limit it is.
    fn nothing_left(&mut self, by: Option<String>, re: Option<u64>, out: &mut Out) {
        match self.day.usd() {
            Some((spent, cap)) if self.day.left_usd() < self.left_usd() => {
                tracing::warn!("{DAY_FULL}: ${spent:.2} of ${cap:.2} in 24 hours is spent or set aside");
            }
            _ => tracing::warn!("sessions may spend ${:.2} in 24 hours, and did", self.table.max_usd_per_day),
        }
        self.news.say_by(by, &Line::NothingLeftToday, Mood::Sad, re, out);
    }

    /// She keeps nothing of it, so the host asks again with a name.
    fn say_who(&mut self, turn: &Turn, out: &mut Out) {
        self.news.answer(turn, &Line::say_who(&self.kit), Mood::Neutral, out);
    }

    fn prepare(&mut self, agent: String, wish: Wish, turn: Turn, out: &mut Out) {
        let Wish { goal, with, .. } = wish;
        let cap = self.kit.agents().get(&agent).and_then(|a| a.max_usd).unwrap_or(self.table.max_usd);
        // It can wait for what the others may still give back.
        let left = self.left_usd().min(self.day.left_usd()) + self.running_usd();
        let max_usd = cap.min(left);
        if max_usd < cap.min(system::get().jobs.least_usd) {
            return self.nothing_left(turn.by, turn.re, out);
        }
        tracing::info!(
            target: PRIVATE,
            "session asked: {:?} for the {agent}, on {} from {}, on your API key, up to ${max_usd:.2} \
             (${left:.2} left today). {}",
            goal.words(),
            self.github.repo,
            self.github.base,
            self.news.how_to_stop(),
        );
        let by = turn.by.clone();
        let next = Next { id: new_id(), agent, goal: goal.words().into(), brief: goal.brief(), with, max_usd, by };
        if self.has_room(max_usd) {
            return self.launch(next, turn.re, out);
        }
        // Better to say now than when its turn has come that something is not there.
        if self.news.pack(&self.kit, (Some(&next.agent), &next.with), next.by.clone(), turn.re, out).is_none() {
            return;
        }
        let line = Line::Waits { agent: next.agent.clone(), goal: self.news.repeated(&goal) };
        self.waiting.push(next);
        if !self.keep() {
            self.waiting.pop();
            return self.news.cannot_start(&turn, out);
        }
        self.news.answer(&turn, &line, Mood::Neutral, out);
    }

    /// Starts those that waited and that the day can pay for now. No command of the host is answered then.
    fn launch_waiting(&mut self, out: &mut Out) {
        while let Some(at) = self.waiting.iter().position(|next| self.has_room(next.max_usd)) {
            let next = self.waiting.remove(at);
            self.launch(next, None, out);
            // Also if it did not start.
            self.keep();
        }
    }

    fn launch(&mut self, next: Next, re: Option<u64>, out: &mut Out) {
        let Next { id, agent, goal, brief, with, max_usd: most, by } = next;
        let Some(pack) = self.news.pack(&self.kit, (Some(&agent), &with), by.clone(), re, out) else { return };
        // The others may have spent something since the host asked.
        let left = self.left_usd();
        let least = most.min(system::get().jobs.least_usd);
        let given = (left >= least).then(|| self.day.give(KEPT, most.min(left), least));
        let Some(max_usd) = given.flatten() else {
            return self.nothing_left(by, re, out);
        };
        if max_usd < most {
            tracing::info!("${max_usd:.2} is left of the day, so the session gets no more");
        }
        let began = unix_ms();
        let job = Running { id, agent: agent.clone(), goal, max_usd, began, ..Running::default() };
        let (skills, brief) = (pack.skills().to_vec(), pack.brief(&brief));
        let language = self.news.language_of(by.as_deref());
        let order = Order { id: job.id.clone(), agent, skills, brief, max_usd, language };
        self.runs.push(Run::new(job, by.clone(), &self.news));
        if !self.keep() {
            self.runs.pop();
            self.count();
            return self.news.say_by(by, &Line::CannotStart, Mood::Sad, re, out);
        }
        let (client, kit, workshop) = (self.client.clone(), self.kit.clone(), self.workshop.clone());
        let (table, github) = (self.table.clone(), self.github.clone());
        if let Some(run) = self.runs.last_mut() {
            self.news.working(&mut run.shown, Note::Starting, told(&run.job, "starting"), out);
            run.call.spawn(re, async move {
                Reply::Started(cloud::begin(&client, &table, &kit, &github, &workshop, &order).await)
            });
        }
    }

    /// One under way is stopped on a later tick, once it exists and no call is in flight.
    fn cancel(&mut self, said: &str, re: u64, out: &mut Out) {
        // Places in the lists: under way, waiting, asked for.
        let runs = self.runs.iter().enumerate().filter(|(_, run)| run.job.stopping.is_none());
        let asked = self.asked.iter().enumerate().filter(|(_, one)| !one.cancelled);
        let (runs, asked): (Vec<_>, Vec<_>) = (runs.collect(), asked.collect());
        let open: Vec<Open> = runs
            .iter()
            .map(|(_, run)| Open { agent: Some(&run.job.agent), goal: &run.job.goal, is_new: false })
            .chain(self.waiting.iter().map(|next| Open { agent: Some(&next.agent), goal: &next.goal, is_new: false }))
            .chain(asked.iter().map(|(_, Asked { wish, .. })| Open {
                agent: wish.agent.as_deref(),
                goal: wish.goal.words(),
                is_new: true,
            }))
            .collect();
        match KIND.meant(&self.kit, said, &open) {
            Meant::Nothing => return,
            Meant::Unclear => return self.news.which_one(&open, re, out),
            Meant::All => {
                self.asked.iter_mut().for_each(|one| one.cancelled = true);
                self.runs.iter_mut().for_each(|run| run.job.stopping = Some(re));
                self.waiting.clear();
                self.keep();
            }
            Meant::One(at) if at < runs.len() => {
                let run = runs[at].0;
                let run = &mut self.runs[run];
                run.job.stopping = Some(re);
                return self.news.say_of(&run.shown, &Line::Cancelling, Mood::Neutral, Some(re), out);
            }
            Meant::One(at) if at < runs.len() + self.waiting.len() => {
                let at = at - runs.len();
                self.waiting.remove(at);
                self.keep();
            }
            Meant::One(at) => {
                let at = asked[at - runs.len() - self.waiting.len()].0;
                self.asked[at].cancelled = true;
            }
        }
        self.news.say(&Line::Cancelling, Mood::Neutral, Some(re), out);
    }

    fn end(&mut self, at: usize, usd: f64, end: End, re: Option<u64>, out: &mut Out) {
        let Run { job, shown, .. } = self.runs.remove(at);
        self.spent.add(unix_ms(), usd);
        self.count();
        let (max, today) = (self.table.max_usd_per_day, self.spent.today(unix_ms()));
        let all = self.day.usd().map(|(usd, cap)| format!(". All that uses your API key: ${usd:.2} of ${cap:.2}"));
        let all = all.unwrap_or_default();
        tracing::info!("session {} cost ${usd:.2}. In the last 24 hours: ${today:.2} of ${max:.2}{all}", job.id);
        self.news.end(shown, end, told(&job, ""), re, out);
        if self.watched {
            let Usage { model, input_tokens, output_tokens, .. } = job.used;
            // The API does not count a session's thinking apart.
            let done = Done { work: Work::Session, model, input_tokens, output_tokens, thinking_tokens: 0, usd };
            out.say(claude::DONE, json!(done));
        }
        self.keep();
    }

    /// What came of the call for something that was asked for.
    fn found(&mut self, asked: Asked, found: Found, out: &mut Out) {
        let Asked { wish, turn, cancelled, .. } = asked;
        if let Found::Picked(_, usd) = &found {
            self.spent.add(unix_ms(), *usd);
            self.keep();
        }
        if cancelled {
            return;
        }
        match found {
            Found::Looked(looked) => {
                if let Some(wish) = self.news.goes_on(looked, wish, &turn, out) {
                    self.assign(wish, turn, out);
                }
            }
            Found::Picked(Ok(pick), _) if self.kit.agents().contains_key(&pick.agent) => {
                self.prepare(pick.agent, wish, turn, out)
            }
            Found::Picked(Ok(_), _) => self.say_who(&turn, out),
            Found::Picked(Err(why), _) => {
                tracing::warn!(%why, "no agent was chosen");
                self.say_who(&turn, out)
            }
        }
    }

    /// News of the session at this place in the list.
    fn take(&mut self, at: usize, reply: Reply, re: Option<u64>, out: &mut Out) {
        let Run { job, shown, .. } = &mut self.runs[at];
        let (id, cap) = (job.id.clone(), job.max_usd);
        // One that ends by itself just after it was cancelled answers that too.
        let re = re.or(job.stopping);
        if let Reply::Seen(_, used) | Reply::Stopped(_, used) = &reply {
            // Without an answer the tokens seen last still hold, but the cost is unknown.
            job.used = used.clone().unwrap_or(Usage { usd: None, ..std::mem::take(&mut job.used) });
        }
        let cost = job.used.usd.unwrap_or(cap);
        match reply {
            Reply::Started(Ok(session)) => {
                tracing::info!("session {id} is running: {}", cloud::page(&session));
                job.session = Some(session);
                self.news.working(shown, Note::Working, told(job, "working"), out);
                self.news.started(shown, None, re, out);
                self.keep();
            }
            Reply::Started(Err(Unstarted { why, may_run })) => {
                if may_run {
                    tracing::warn!(%why, "session {id} may be running: check the Console. ${cap:.2} is counted for it");
                } else {
                    tracing::warn!(%why, "the session did not start");
                }
                self.end(at, if may_run { cap } else { 0.0 }, News::unstarted(may_run), re, out);
            }
            Reply::Seen(Ok(Progress::Working(step)), _) => {
                let note = match self.watched {
                    true => Note::At(step, job.used.usd.map(|usd| (usd, cap))),
                    false => Note::Working,
                };
                self.news.working(shown, note, told(job, step.words(Language::English)), out);
            }
            Reply::Seen(Ok(Progress::Finished(came)), _) => {
                tracing::info!(target: PRIVATE, "session {id} is done:\n{}\n{}", came.report, came.on_stream);
                let end = self.news.finished(Some(job.agent.clone()), &came);
                self.end(at, cost, end, re, out);
            }
            Reply::Seen(Ok(Progress::OutOfBudget), _) => {
                tracing::warn!("session {id} reached its limit of ${cap:.2}");
                // It may have opened its pull request before that.
                let (repo, branch) = (self.news.repo(), cloud::branch(&id));
                self.runs[at].call.spawn(re, async move {
                    Reply::Opened(match repo {
                        Some(repo) => repo.opened_from(&branch).await,
                        None => Ok(None),
                    })
                });
            }
            Reply::Opened(opened) => {
                let opened = opened.unwrap_or_else(|why| {
                    tracing::warn!(%why, "nobody knows whether session {id} opened a pull request");
                    None
                });
                let end = match opened {
                    Some(came) => {
                        tracing::info!(target: PRIVATE, "session {id} has opened this before:\n{}", came.report);
                        self.news.cut_short(Some(job.agent.clone()), &came)
                    }
                    None => End::failed(Line::OutOfBudget, Note::OutOfBudget, false),
                };
                self.end(at, cost, end, re, out);
            }
            Reply::Seen(Ok(Progress::Failed(why)), _) => {
                tracing::warn!(%why, "session {id} failed");
                self.end(at, cost, End::failed(Line::Failed, Note::Failed, false), re, out);
            }
            Reply::Seen(Err(why), _) => {
                tracing::warn!(%why, "session {id}");
                self.news.unseen(shown, told(job, "not known now, because it could not be read"), re, out);
            }
            Reply::Stopped(Ok(()), _) => {
                self.end(at, cost, End::failed(Line::Cancelled, Note::Cancelled, false), re, out);
            }
            // It may spend all it was allowed.
            Reply::Stopped(Err(why), _) => {
                let page = job.session.as_deref().map(cloud::page).unwrap_or_default();
                tracing::warn!(%why, "session {id} may still be running: {page}");
                self.end(at, cap, End::failed(Line::LetGo, Note::Cancelled, true), re, out);
            }
        }
    }
}

/// What the personas know of a job that is at `state`.
fn told(job: &Running, state: &str) -> Told {
    let Usage { input_tokens, output_tokens, usd, .. } = job.used;
    let tokens = input_tokens.saturating_add(output_tokens);
    Told {
        agent: Some(job.agent.clone()),
        state: state.into(),
        cost: Cost::Key { usd, max_usd: job.max_usd, tokens },
        began: job.began,
        ..Told::default()
    }
}

impl Node for SessionRunner {
    const WHO: &str = "session-runner";
    const MAY: Grant = Grant {
        say: &[
            persona::OFFER_ATTENTION,
            job::SESSION_START,
            job::SESSION_DONE,
            job::SESSION_FAILED,
            job::SESSION_MERGED,
            stage::PUT,
            claude::DONE,
        ],
        hear: &[host::DO_SESSION, host::DO_CANCEL, host::DO_FORGET],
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
        // A choice says one thing, what it used, and is over then.
        self.picks.retain_mut(|pick| {
            let mut news = Out::new(None);
            pick.pass_on(&mut news);
            let news = news.drain();
            let over = !news.is_empty();
            news.into_iter().for_each(|(topic, body, _)| out.say(&topic, body));
            !over
        });
        let mut at = 0;
        while at < self.asked.len() {
            match self.asked[at].call.came() {
                Came::NotYet => at += 1,
                Came::Reply(found, _) => {
                    let asked = self.asked.remove(at);
                    self.found(asked, found, out);
                }
                Came::Idle => {
                    let asked = self.asked.remove(at);
                    self.news.cannot_start(&asked.turn, out);
                }
            }
        }
        // From the end, because one that is over leaves the list.
        for at in (0..self.runs.len()).rev() {
            if let Came::Reply(reply, re) = self.runs[at].call.came() {
                self.take(at, reply, re, out);
            }
        }
        self.launch_waiting(out);
        for run in &mut self.runs {
            run.follow(&self.client, now);
        }
        self.news.tick(now, out);
    }
}

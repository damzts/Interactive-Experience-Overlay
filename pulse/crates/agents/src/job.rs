//! What a session and a task have in common, so that each has only what is its own: the card, what is said about it, and what the personas know of it.

use crate::{
    github::{Missing, Repo},
    issue::{Goal, Issue, Unfit},
    job_words::{self, Line, Note},
    kit::{Kit, Pack, Wish},
    known::{Cost, Known, Told},
    private::Private,
    record::{Entry, Opened, Stands},
};
use pulse_core::Secret;
use pulse_link::{Out, PRIVATE, unix_ms};
use pulse_settings::{
    Language,
    cast::{Cast, Who},
    jobs::{GitHub, SessionTable, TaskTable},
    system,
    words::fold,
};
use pulse_wire::{
    job::{self, Job},
    persona::{self, Mood, Offer},
    stage::{self, JobProps, JobState},
};
use serde_json::json;
use std::{
    collections::VecDeque,
    hash::{BuildHasher, RandomState},
    sync::mpsc::{Receiver, TryRecvError, channel},
};

pub(crate) fn poll_ms() -> u64 {
    system::get().jobs.look_seconds * 1_000
}

/// What fits on the card, and in a line with a few words before it.
pub(crate) const PUBLIC_CHARS: usize = 160;
/// Of what a persona repeats, with the words around it in a line of the mouth.
pub(crate) const REPEATED_CHARS: usize = 120;
const REPORT_CHARS: usize = 3_000;
/// Between two lines that answer no command, because many jobs may end together and the mouth has room for only so many.
const BETWEEN_MS: u64 = 200;
/// With one of these words `!cancel` means every job.
const ALL: [&str; 6] = ["all", "every", "everything", "todo", "todos", "todas"];
/// These are in most goals, and tell none from another.
const SMALL: [&str; 10] = ["the", "and", "for", "about", "please", "sobre", "por", "favor", "las", "los"];
/// So many she names when `!cancel` could mean each, and so much of all their goals together.
const NAMED: usize = 5;
const WHICH_CHARS: usize = 100;
/// How fast a report is read, which is a little faster than people read aloud.
const READ_CHARS_PER_SECOND: u64 = 20;

/// What a kind of job is called, by its topics and in words.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Kind {
    pub name: &'static str,
    spanish: &'static str,
    /// How the host may call it, in English and Spanish.
    words: &'static [&'static str],
    start: &'static str,
    done: &'static str,
    failed: &'static str,
    merged: &'static str,
    /// Whether an agent has to do it.
    needs_agent: bool,
    /// What `!cancel` stops: the job, or only that Pulse follows it.
    stops: &'static str,
}

pub(crate) const SESSION: Kind = Kind {
    name: "session",
    spanish: "sesión",
    words: &["session", "sessions", "sesión", "sesion", "sesiones"],
    start: job::SESSION_START,
    done: job::SESSION_DONE,
    failed: job::SESSION_FAILED,
    merged: job::SESSION_MERGED,
    needs_agent: true,
    stops: "it",
};
pub(crate) const TASK: Kind = Kind {
    name: "task",
    spanish: "tarea",
    words: &["task", "tasks", "tarea", "tareas"],
    start: job::TASK_START,
    done: job::TASK_DONE,
    failed: job::TASK_FAILED,
    merged: job::TASK_MERGED,
    needs_agent: false,
    stops: "following it",
};
/// Every kind, which only the words of the host need.
const KINDS: [Kind; 2] = [SESSION, TASK];

impl Kind {
    pub fn called(self, language: Language) -> &'static str {
        match language {
            Language::English => self.name,
            Language::Spanish => self.spanish,
        }
    }

    /// Whether `!cancel <said>` is for this kind. Words that name none are for all of them, so that
    /// nothing goes on that the host wanted to stop.
    pub fn is_meant(self, said: &str) -> bool {
        self.is_named(said) || !KINDS.into_iter().any(|kind| kind.is_named(said))
    }

    pub fn is_named(self, said: &str) -> bool {
        said.to_lowercase().split(|c: char| !c.is_alphabetic()).any(|word| self.is_word(word))
    }

    /// Whether the host calls this kind so.
    pub fn is_word(self, word: &str) -> bool {
        self.words.contains(&word)
    }

    /// Which of the jobs that can be cancelled `!cancel <said>` means.
    pub fn meant(self, kit: &Kit, said: &str, open: &[Open]) -> Meant {
        let split = |text: &str| -> Vec<String> {
            text.split(|c: char| !c.is_alphanumeric()).map(fold).filter(|word| !word.is_empty()).collect()
        };
        let words = split(said);
        let agent = words.iter().find(|word| kit.agents().contains_key(*word));
        let is_theirs = |one: &Open| agent.is_none_or(|agent| one.agent == Some(agent.as_str()));
        let is_named = self.is_named(said);
        // `!cancel coder` may be about a job of the other kind.
        if open.is_empty() || !is_named && !open.iter().any(is_theirs) {
            return Meant::Nothing;
        }
        if words.iter().any(|word| ALL.contains(&word.as_str())) || !is_named && agent.is_none() {
            return Meant::All;
        }
        // How many of the other words are in the goal. Without an agent that fits it is not that one.
        let fits = |one: &Open| {
            let goal = split(one.goal);
            let tells = |word: &&String| word.len() > 2 && !SMALL.contains(&word.as_str()) && !self.is_word(word);
            let hits = words.iter().filter(tells).filter(|word| Some(*word) != agent);
            is_theirs(one).then(|| hits.filter(|word| goal.contains(word)).count())
        };
        let hits: Vec<Option<usize>> = open.iter().map(fits).collect();
        let most = hits.iter().flatten().max();
        let best: Vec<usize> = (0..open.len()).filter(|at| hits[*at].is_some() && hits[*at].as_ref() == most).collect();
        // What was asked for just now goes before what was handed over.
        match (best.iter().rfind(|at| open[**at].is_new), &best[..]) {
            (Some(newest), _) => Meant::One(*newest),
            (None, [only]) => Meant::One(*only),
            _ => Meant::Unclear,
        }
    }
}

/// A job that can be cancelled.
pub(crate) struct Open<'a> {
    pub agent: Option<&'a str>,
    pub goal: &'a str,
    /// It is looked at, and was not handed over yet.
    pub is_new: bool,
}

/// What the host wants to cancel.
#[derive(Debug, PartialEq)]
pub(crate) enum Meant {
    /// Nothing of this kind.
    Nothing,
    All,
    /// The one at this place.
    One(usize),
    /// It could be several, or none that is there.
    Unclear,
}

/// Who talks with the host about something that they asked for, and the command that it answers.
#[derive(Debug, Clone)]
pub(crate) struct Turn {
    pub by: Option<String>,
    /// Nothing if it comes long after the command.
    pub re: Option<u64>,
}

pub(crate) struct Unstarted {
    pub why: String,
    /// Nobody knows whether it was started. If so it is running.
    pub may_run: bool,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Finished {
    pub report: String,
    /// One sentence for viewers, or nothing.
    pub on_stream: String,
    /// The number of the pull request, if that is what it opened.
    pub pull: Option<u64>,
}

/// The id of a new job. A task's result is found by it on GitHub, where strangers write too, so nobody may guess it.
pub(crate) fn new_id() -> String {
    let now = unix_ms();
    format!("{}-{:016x}", now / 1_000, RandomState::new().hash_one(now))
}

/// The one call that a job, or the wish for one, has in flight, and the host's command that it is for.
pub(crate) struct Call<T>(Option<(Receiver<T>, Option<u64>)>);

pub(crate) enum Came<T> {
    Idle,
    NotYet,
    Reply(T, Option<u64>),
}

impl<T: Send + 'static> Call<T> {
    pub fn none() -> Self {
        Self(None)
    }

    /// Takes the place of one in flight, whose reply nobody wants then.
    pub fn spawn(&mut self, re: Option<u64>, call: impl Future<Output = T> + Send + 'static) {
        let (send, reply) = channel();
        tokio::spawn(async move {
            // The node may be gone by then, and then nobody wants it.
            let _ = send.send(call.await);
        });
        self.0 = Some((reply, re));
    }

    pub fn is_idle(&self) -> bool {
        self.0.is_none()
    }

    pub fn came(&mut self) -> Came<T> {
        let Some((reply, re)) = &self.0 else { return Came::Idle };
        let re = *re;
        match reply.try_recv() {
            Err(TryRecvError::Empty) => Came::NotYet,
            Err(TryRecvError::Disconnected) => {
                self.0 = None;
                Came::Idle
            }
            Ok(reply) => {
                self.0 = None;
                Came::Reply(reply, re)
            }
        }
    }
}

/// What came of a look at GitHub before a job.
pub(crate) struct Looked {
    /// What the repository lacks, if that was looked at.
    missing: Option<Result<Option<Missing>, String>>,
    issue: Option<Result<Issue, Unfit>>,
}

/// What the table says about telling of its jobs.
pub(crate) struct Manner {
    pub who: Who,
    pub on_stream: bool,
    pub full_report: bool,
    pub show_seconds: u64,
}

impl From<&SessionTable> for Manner {
    fn from(table: &SessionTable) -> Self {
        let SessionTable { who, on_stream, full_report, show_seconds, .. } = table;
        Self { who: who.clone(), on_stream: *on_stream, full_report: *full_report, show_seconds: *show_seconds }
    }
}

impl From<&TaskTable> for Manner {
    fn from(table: &TaskTable) -> Self {
        let TaskTable { who, on_stream, full_report, show_seconds, .. } = table;
        Self { who: who.clone(), on_stream: *on_stream, full_report: *full_report, show_seconds: *show_seconds }
    }
}

/// A job as it is told of.
pub(crate) struct Subject {
    pub id: String,
    /// Nobody by name, if it is a task.
    pub agent: Option<String>,
    pub goal: String,
}

/// What everybody sees and hears of one job, from its start to its end. [`News::show`] makes one.
pub(crate) struct Shown {
    of: Subject,
    /// Who tells about it.
    by: Option<String>,
    card: JobProps,
    /// How many looks in a row have failed.
    unseen: u8,
}

pub(crate) struct End {
    done: bool,
    line: Line,
    note: Note,
    /// For the card. Without it the goal stays.
    text: String,
    report: Option<String>,
    opened: Option<Opened>,
    may_run: bool,
}

impl End {
    pub fn failed(line: Line, note: Note, may_run: bool) -> Self {
        Self { done: false, line, note, text: String::new(), report: None, opened: None, may_run }
    }
}

/// What the host, viewers and the personas get to know of the jobs of one kind. What belongs to one job is in its [`Shown`].
pub(crate) struct News {
    kind: Kind,
    manner: Manner,
    private: Private,
    cast: Cast,
    known: Known,
    /// Who talks with the host about the newest job.
    by: Option<String>,
    said: u64,
    /// What answers no command and waits to be offered, and when the next may be.
    untold: VecDeque<Offer>,
    next_line: u64,
    /// The look at how what earlier jobs opened stands now, and when the next is due. Nothing if nobody looks.
    stands: Call<Vec<(u64, Stands)>>,
    next_stands: Option<u64>,
    /// Where jobs work, if it is on GitHub.
    repo: Option<Repo>,
    base: String,
    /// Whether everything that a job needs was seen on GitHub, or the owner was told.
    looked: bool,
    /// Whether there is a token for GitHub.
    set_up: bool,
}

impl News {
    /// `tokens` are what the feature uses besides the GitHub token, and are never shown.
    pub fn new(kind: Kind, manner: Manner, github: &GitHub, tokens: &[&Secret], cast: &Cast) -> Self {
        Self {
            kind,
            manner,
            private: Private::new(github, tokens, &cast.deny),
            cast: cast.clone(),
            known: Known::default(),
            by: None,
            said: 0,
            untold: VecDeque::new(),
            next_line: 0,
            stands: Call::none(),
            next_stands: Some(0),
            repo: Repo::of(github).ok(),
            base: github.base.clone(),
            looked: false,
            set_up: github.github_token.reveal().is_some(),
        }
    }

    /// Asks `url` instead of GitHub, for tests.
    pub fn at(&mut self, url: &str) {
        self.repo = self.repo.take().map(|repo| repo.at(url));
    }

    /// As if GitHub had everything, for tests.
    pub fn trusting(&mut self) {
        self.looked = true;
        self.next_stands = None;
    }

    /// What to await before a job: what is missing on GitHub, until that was seen, and the issue that
    /// the host named.
    pub fn look(&self, goal: &Goal) -> Option<impl Future<Output = Looked> + Send + use<>> {
        let named = goal.unread();
        let repo = self.repo.clone();
        let lacks = repo.clone().filter(|_| !self.looked);
        if lacks.is_none() && named.is_none() {
            return None;
        }
        let base = self.base.clone();
        Some(async move {
            let missing = match lacks {
                Some(repo) => Some(repo.missing(&base).await),
                None => None,
            };
            let read = async |number| match repo {
                Some(repo) => repo.issue(number).await,
                None => Err("[github] `repo` is not on github.com".into()),
            };
            let issue = match named {
                None => None,
                Some(Err(unfit)) => Some(Err(unfit)),
                Some(Ok(number)) => Some(read(number).await.unwrap_or_else(|why| {
                    tracing::warn!(%why, "issue {number} could not be read");
                    Err(Unfit::Unread(number))
                })),
            };
            Looked { missing, issue }
        })
    }

    /// The wish with the issue that it names, or nothing if a job must not start. Says why.
    pub fn goes_on(&mut self, found: Looked, wish: Wish, turn: &Turn, out: &mut Out) -> Option<Wish> {
        if !found.missing.is_none_or(|missing| self.is_ready(missing, turn, out)) {
            return None;
        }
        match found.issue {
            None => Some(wish),
            Some(Ok(issue)) => {
                let Issue { number, title, text } = &issue;
                tracing::info!(target: PRIVATE, "issue {number}, as Claude gets it: {title}\n{text}");
                Some(Wish { goal: wish.goal.with(issue), ..wish })
            }
            Some(Err(unfit)) => {
                if let Unfit::NotOwners(number) = unfit {
                    tracing::warn!(
                        "issue {number} was not passed on. Only an issue that the owner of the repository wrote, and \
                         that nobody else edited or renamed, is. Say it in your own words, or write an issue of your own"
                    );
                }
                self.answer(turn, &Line::Unfit(unfit), Mood::Neutral, out);
                None
            }
        }
    }

    /// Says what is missing. False if a job would only fail.
    fn is_ready(&mut self, missing: Result<Option<Missing>, String>, turn: &Turn, out: &mut Out) -> bool {
        match missing {
            Ok(None) => self.looked = true,
            Ok(Some(missing)) => {
                tracing::warn!("{}", missing.advice());
                self.answer(turn, &Line::Missing(missing), Mood::Sad, out);
                // What stops a job is looked for again, because the owner may mend it meanwhile.
                self.looked = !missing.stops();
                return self.looked;
            }
            // It says nothing about the repository. The next job looks again.
            Err(why) => tracing::warn!(%why, "nobody knows whether GitHub is ready for a {}", self.kind.name),
        }
        true
    }

    /// The goal as a persona may repeat it, or nothing if viewers may not know it.
    pub fn repeated(&self, goal: &Goal) -> Option<String> {
        self.in_short(goal.words(), REPEATED_CHARS)
    }

    /// The goal of a job in at most so many letters, to tell it from others. Nothing if viewers may not know it.
    pub fn in_short(&self, goal: &str, chars: usize) -> Option<String> {
        self.manner.on_stream.then(|| self.private.line(goal, chars)).flatten()
    }

    /// For the hub's window: how to stop a job that was asked for.
    pub fn how_to_stop(&self) -> String {
        format!("To stop {}: !cancel {}", self.kind.stops, self.kind.name)
    }

    pub fn share(&mut self, known: Known) {
        self.known = known;
        // The node before this one may have stopped in the middle of a job.
        self.forget();
    }

    /// After `!forget` with these words. A job that ended on another day is kept.
    pub fn told_to_forget(&self, args: &str) {
        self.known.forget_job(self.kind.name, args);
    }

    fn forget(&self) {
        self.known.unset(self.kind.name);
    }

    /// The next job is told by whose turn it is.
    pub fn next_teller(&mut self) -> Option<String> {
        self.by = self.manner.who.turn();
        self.by.clone()
    }

    /// The text as viewers may get it, or nothing if they may not.
    pub fn public(&self, text: &str) -> Option<String> {
        self.manner.on_stream.then(|| self.private.line(text, PUBLIC_CHARS)).flatten()
    }

    pub fn language_of(&self, by: Option<&str>) -> Language {
        self.cast.get(by).language()
    }

    /// Something for a persona to say. It is public, so what others wrote comes here through
    /// [`Self::public`]. `re` is the command that it answers. What answers none is said in [`Self::tick`].
    pub fn say(&mut self, line: &Line, mood: Mood, re: Option<u64>, out: &mut Out) {
        self.say_by(self.by.clone(), line, mood, re, out);
    }

    /// As [`Self::say`], by whoever talks with the host about this.
    pub fn answer(&mut self, turn: &Turn, line: &Line, mood: Mood, out: &mut Out) {
        self.say_by(turn.by.clone(), line, mood, turn.re, out);
    }

    /// As [`Self::say`], by whoever tells about this job.
    pub fn say_of(&mut self, job: &Shown, line: &Line, mood: Mood, re: Option<u64>, out: &mut Out) {
        self.say_by(job.by.clone(), line, mood, re, out);
    }

    pub fn say_by(&mut self, by: Option<String>, line: &Line, mood: Mood, re: Option<u64>, out: &mut Out) {
        self.said += 1;
        let offer = Offer {
            line_id: format!("{}-{}-{}", self.kind.name, unix_ms(), self.said),
            text: line.text(self.language_of(by.as_deref()), self.kind),
            mood,
            about: None,
            persona: by,
        };
        match re {
            Some(re) => out.answer(re, persona::OFFER_ATTENTION, json!(offer)),
            None => self.untold.push_back(offer),
        }
    }

    /// Offers the next line that answers no command, when the mouth takes one.
    pub fn tick(&mut self, now: u64, out: &mut Out) {
        if now >= self.next_line
            && let Some(offer) = self.untold.pop_front()
        {
            self.next_line = now + system::get().mouth.gap_seconds * 1_000 + BETWEEN_MS;
            out.say(persona::OFFER_ATTENTION, json!(offer));
        }
        self.look_what_stands(now, out);
    }

    /// Tells of the pull requests that were merged since the last look: a signal for each job, and one line for all.
    fn landed(&mut self, merged: &[Entry], out: &mut Out) {
        let mut numbers: Vec<u64> = merged.iter().filter_map(|job| job.opened).map(|opened| opened.number).collect();
        if numbers.is_empty() {
            return;
        }
        for job in merged {
            out.say(self.kind.merged, json!(Job { id: job.id.clone() }));
        }
        let more = numbers.len().saturating_sub(NAMED);
        // The newest.
        numbers.drain(..more);
        let goal = match merged {
            [only] => self.in_short(&only.asked, REPEATED_CHARS),
            _ => None,
        };
        let by = self.manner.who.turn();
        self.say_by(by, &Line::Merged { numbers, more, goal }, Mood::Excited, None, out);
    }

    /// Whether what earlier jobs opened is merged or closed by now, so that nobody tells an old state.
    fn look_what_stands(&mut self, now: u64, out: &mut Out) {
        if let Came::Reply(stands, _) = self.stands.came() {
            let merged = self.known.stands(&stands);
            self.landed(&merged, out);
        }
        let Some(repo) = self.repo.clone().filter(|_| self.set_up && self.stands.is_idle()) else { return };
        if self.next_stands.is_none_or(|next| now < next) {
            return;
        }
        let jobs = &system::get().jobs;
        self.next_stands = Some(now + jobs.stands_minutes * 60_000);
        let open: Vec<u64> = self.known.still_open(self.kind.name).iter().map(|one| one.number).collect();
        if !open.is_empty() {
            let most = jobs.stands_most;
            self.stands.spawn(None, async move { repo.stands(open.into_iter().take(most)).await });
        }
    }

    /// Asks which of these to cancel.
    pub fn which_one(&mut self, open: &[Open], re: u64, out: &mut Out) {
        let language = self.language_of(self.by.as_deref());
        let named = open.len().min(NAMED);
        // The newest, because the host has just asked for them.
        let one = |one: &Open| {
            let who = one.agent.unwrap_or(self.kind.called(language));
            (who.to_string(), self.in_short(one.goal, WHICH_CHARS / named.max(1)))
        };
        let line =
            Line::WhichOne { some: open[open.len() - named..].iter().map(one).collect(), more: open.len() - named };
        self.say(&line, Mood::Neutral, Some(re), out);
    }

    /// What the host wants after `!session`, `!task` or `!round` and who talks with them about it, or nothing if no job
    /// can come of it. Says why.
    pub fn wish(&mut self, kit: &Kit, said: &str, re: u64, out: &mut Out) -> Option<(Wish, Turn)> {
        let turn = Turn { by: self.next_teller(), re: Some(re) };
        let name = self.kind.name;
        let (line, mood) = if !self.set_up {
            tracing::warn!("a {name} needs `github_token` under [github]");
            (Line::NotSetUp, Mood::Sad)
        } else if said.chars().count() > system::get().jobs.goal_letters {
            (Line::TooLong, Mood::Neutral)
        } else {
            match kit.wish(said.trim()) {
                Ok(wish) if !wish.goal.words().is_empty() => return Some((wish, turn)),
                Ok(Wish { agent: None, .. }) if self.kind.needs_agent => (Line::say_who(kit), Mood::Neutral),
                Ok(_) => (Line::SayWhat, Mood::Neutral),
                Err(why) => {
                    tracing::warn!("the {name} does not start: {why}");
                    (Line::NoSuchName, Mood::Neutral)
                }
            }
        };
        self.answer(&turn, &line, mood, out);
        None
    }

    /// What goes with a job, read now, or nothing if it must not start. Says why.
    pub fn pack(
        &mut self,
        kit: &Kit,
        wish: (Option<&str>, &[String]),
        by: Option<String>,
        re: Option<u64>,
        out: &mut Out,
    ) -> Option<Pack> {
        let pack = kit.pack(wish.0, wish.1);
        if let Err(why) = &pack {
            tracing::warn!("the {} does not start: {why}", self.kind.name);
            self.say_by(by, &Line::CannotStart, Mood::Sad, re, out);
        }
        pack.ok()
    }

    pub fn cannot_start(&mut self, turn: &Turn, out: &mut Out) {
        self.answer(turn, &Line::CannotStart, Mood::Sad, out);
    }

    /// A job that begins, or one from before a restart. Whoever talked with the host about it tells of it to its end.
    /// Its card comes with the first news.
    pub fn show(&self, by: Option<String>, of: Subject) -> Shown {
        let card = self.card(&of, JobState::Working, "", &Note::Working);
        Shown { of, by, card, unseen: 0 }
    }

    /// Shows a job that starts or is under way, and has the personas know of it.
    pub fn working(&self, job: &mut Shown, note: Note, told: Told, out: &mut Out) {
        job.unseen = 0;
        let state = if note == Note::Starting { JobState::Starting } else { JobState::Working };
        job.card = self.card(&job.of, state, "", &note);
        self.know(job, told);
        self.put(job, system::get().job_card_ms(), out);
    }

    /// Says on the bus and aloud that a job began.
    /// `on` is the pull request that it goes on with.
    pub fn started(&mut self, job: &Shown, on: Option<u64>, re: Option<u64>, out: &mut Out) {
        out.say(self.kind.start, json!(Job { id: job.of.id.clone() }));
        let goal = self.manner.on_stream.then(|| self.private.line(&job.of.goal, REPEATED_CHARS)).flatten();
        let line = Line::Started { agent: job.of.agent.clone(), on, goal };
        self.say_of(job, &line, Mood::Happy, re, out);
    }

    /// A look at the job failed. The next one tries again, because the job carries on without us.
    pub fn unseen(&mut self, job: &mut Shown, told: Told, re: Option<u64>, out: &mut Out) {
        job.unseen = job.unseen.saturating_add(1);
        if job.unseen >= system::get().jobs.lost_looks {
            job.card.note = Note::Unknown.text(self.cast.main().language());
        }
        self.know(job, told);
        if job.unseen == system::get().jobs.lost_looks {
            self.say_of(job, &Line::Unseen, Mood::Sad, re, out);
        }
        self.put(job, system::get().job_card_ms(), out);
    }

    pub fn finished(&self, agent: Option<String>, came: &Finished) -> End {
        let (opened, on_github) = (self.private.opened(&came.report), self.private.on_github(&came.report));
        let shown = self.manner.on_stream && self.manner.full_report;
        let result = match (self.public(&came.on_stream), &opened) {
            (Some(result), _) => job_words::Came::Result(result),
            (None, Some(opened)) => job_words::Came::Opened(opened.clone()),
            (None, None) => job_words::Came::Untold,
        };
        End {
            done: true,
            line: Line::Done { agent, came: result },
            note: opened.map_or(Note::Done, Note::Opened),
            text: came.on_stream.clone(),
            report: shown.then(|| self.private.report(&came.report, REPORT_CHARS)).flatten(),
            opened: on_github,
            may_run: false,
        }
    }

    /// A job that reached its limit, with what it has opened by then.
    pub fn cut_short(&self, agent: Option<String>, came: &Finished) -> End {
        let end = self.finished(agent, came);
        match self.private.opened(&came.report) {
            Some(opened) => End { line: Line::OutOfBudgetWith(opened), ..end },
            None => end,
        }
    }

    /// Where jobs open what they made, or nothing if that is not on GitHub.
    pub fn repo(&self) -> Option<Repo> {
        self.repo.clone()
    }

    pub fn unstarted(may_run: bool) -> End {
        match may_run {
            true => End::failed(Line::MaybeStarted, Note::MaybeStarted, true),
            false => End::failed(Line::NotStarted, Note::NotStarted, false),
        }
    }

    /// Tells everybody how a job ended, and keeps that for later streams.
    pub fn end(&mut self, mut job: Shown, end: End, told: Told, re: Option<u64>, out: &mut Out) {
        let End { done, line, note, text, report, opened, may_run } = end;
        let (state, topic, mood) = match done {
            true => (JobState::Done, self.kind.done, Mood::Happy),
            false => (JobState::Failed, self.kind.failed, Mood::Sad),
        };
        job.card = self.card(&job.of, state, &text, &note);
        if let Some(report) = &report {
            job.card.what = format!("{}\n{report}", job.card.what).trim_start().into();
            job.card.read_seconds = Some(job.card.what.chars().count() as u64 / READ_CHARS_PER_SECOND + 10);
        }
        let seconds = self.manner.show_seconds.max(job.card.read_seconds.unwrap_or(0));
        self.put(&job, seconds.saturating_mul(1_000), out);
        let language = self.language_of(job.by.as_deref());
        let said = line.text(language, self.kind);
        let ended = unix_ms();
        // Only what viewers got, because it may be repeated.
        if let Some(asked) = self.public(&job.of.goal) {
            self.known.job_ended(Entry {
                id: job.of.id.clone(),
                kind: self.kind.name.into(),
                agent: job.of.agent.clone(),
                asked,
                ended: note.ending(may_run).into(),
                result: said.clone(),
                opened,
                minutes: if told.began > 0 { ended.saturating_sub(told.began) / 60_000 } else { 0 },
                usd: if let Cost::Key { usd, .. } = told.cost { usd } else { None },
                report: report.clone(),
                ..Entry::default()
            });
        }
        let told = Told { state: said, ended: Some(ended), may_run, report, ..told };
        self.know(&job, told);
        let Shown { of, by, .. } = job;
        out.say(topic, json!(Job { id: of.id }));
        self.say_by(by, &line, mood, re, out);
    }

    /// Has the personas know where a job stands.
    pub fn know(&self, job: &Shown, told: Told) {
        self.known.set(self.kind.name, &job.of.id, Told { asked: self.public(&job.of.goal), ..told });
    }

    /// Without `text` it shows the goal.
    fn card(&self, of: &Subject, state: JobState, text: &str, note: &Note) -> JobProps {
        let what = self.public(if text.is_empty() { &of.goal } else { text }).unwrap_or_default();
        // The card is for everybody, whoever tells of the job.
        let language = self.cast.main().language();
        let who = of.agent.clone().unwrap_or(self.kind.called(language).into());
        JobProps { who, what, note: note.text(language), state, used: note.used(), read_seconds: None }
    }

    fn put(&self, job: &Shown, ttl_ms: u64, out: &mut Out) {
        let (id, props) = (format!("{}-{}", self.kind.name, job.of.id), &job.card);
        out.say(stage::PUT, json!({"id": id, "kind": "job", "props": props, "ttl_ms": ttl_ms}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::cast::{Persona, Shared};

    #[test]
    fn a_cancel_is_for_what_it_names_or_for_everything() {
        for (said, session, task) in [
            ("", true, true),
            ("session", true, false),
            ("the task, please", false, true),
            ("la Sesión", true, false),
            ("tarea", false, true),
            ("it now", true, true),
            ("all sessions", true, false),
            ("todas las tareas", false, true),
        ] {
            assert_eq!((SESSION.is_meant(said), TASK.is_meant(said)), (session, task), "{said:?}");
        }
    }

    #[test]
    fn a_cancel_means_the_job_that_fits_best_or_asks() {
        let agent = |description| serde_json::from_value(json!({"description": description})).unwrap();
        let agents = [("coder", "x"), ("writer", "y")].map(|(name, what)| (name.to_string(), agent(what)));
        let kit = Kit::new(agents.into(), Default::default(), &[], std::path::Path::new(""));
        let one = |agent, goal, is_new| Open { agent, goal, is_new };
        let open = [one(Some("coder"), "fix the readme", false), one(None, "fix the tests", false)];
        let new = [one(None, "fix the readme", false), one(None, "write docs", true), one(None, "add sound", true)];
        for (said, open, meant) in [
            ("", &open[..], Meant::All),
            ("all tasks", &open, Meant::All),
            ("task", &open, Meant::Unclear),
            ("task about the tests", &open, Meant::One(1)),
            ("coder", &open, Meant::One(0)),
            ("writer", &open, Meant::Nothing),
            ("the writer's task", &open, Meant::Unclear),
            ("task", &new, Meant::One(2)),
            ("task docs", &new, Meant::One(1)),
            ("task readme", &new, Meant::One(0)),
            ("task", &[], Meant::Nothing),
        ] {
            assert_eq!(TASK.meant(&kit, said, open), meant, "{said:?}");
        }
    }

    #[test]
    fn two_jobs_of_the_same_second_have_other_ids() {
        assert_ne!(new_id().split_once('-').unwrap().1, new_id().split_once('-').unwrap().1);
    }

    #[test]
    fn viewers_get_no_links_denied_words_or_long_text() {
        let github: GitHub = serde_json::from_value(json!({"repo": "https://github.com/o/r", "base": "b"})).unwrap();
        let manner = Manner { who: Who::default(), on_stream: true, full_report: true, show_seconds: 1 };
        let shared = Shared { deny: vec!["secret".into()], ..Default::default() };
        let cast = Cast::new(shared, vec![Persona::new("ene", "Ene", "a tease")]).unwrap();
        let mut news = News::new(SESSION, manner, &github, &[], &cast);
        assert_eq!(news.public("Fixed README.md at https://x.y now").as_deref(), Some("Fixed README.md at now"));
        assert_eq!(news.public("the SECRET plan"), None);
        assert!(news.public(&"word ".repeat(100)).unwrap().chars().count() <= PUBLIC_CHARS);
        news.manner.on_stream = false;
        assert_eq!(news.public("fine"), None);
    }
}

//! What a session and a task have in common, so that each has only what is its own: the code that
//! starts one, the card, what is said about it, and what the personas know of it.

use crate::{
    github::{Missing, Repo},
    huddle_script::{IDEA, bare},
    issue::{Goal, Issue, Unfit},
    job_words::{self, Line, Note, remembered},
    known::{Known, Told},
    private::Private,
    recall::repeats,
};
use pulse_core::Secret;
use pulse_link::{Out, PRIVATE, unix_ms};
use pulse_settings::{
    Language,
    cast::{Cast, Who},
    jobs::{GitHub, SessionTable, TaskTable},
    system,
};
use pulse_wire::{
    Signal, host,
    job::{self, Job},
    persona::{self, Mood, Offer, Speak},
    stage::{self, JobProps, JobState},
};
use serde_json::json;
use std::{
    collections::{BTreeMap, VecDeque},
    hash::{BuildHasher, RandomState},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, TryRecvError, channel},
    },
};

/// How long a job waits for its code, or for a name.
pub(crate) fn confirm_ms() -> u64 {
    system::get().jobs.code_minutes * 60_000
}

const TRIES: u8 = 3;
pub(crate) fn poll_ms() -> u64 {
    system::get().jobs.look_seconds * 1_000
}

const GOAL_CHARS: usize = 1_000;
/// What fits on the card, and in a line with a few words before it.
pub(crate) const PUBLIC_CHARS: usize = 160;
/// Of what a persona repeats, with the words around it in a line of the mouth.
pub(crate) const REPEATED_CHARS: usize = 120;
/// So many of the newest lines are looked at for the words of a persona.
const LINES: usize = 50;
const REPORT_CHARS: usize = 3_000;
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
    stops: "it",
};
pub(crate) const TASK: Kind = Kind {
    name: "task",
    spanish: "tarea",
    words: &["task", "tasks", "tarea", "tareas"],
    start: job::TASK_START,
    done: job::TASK_DONE,
    failed: job::TASK_FAILED,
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
        let said = said.to_lowercase();
        let named = |kind: Kind| said.split(|c: char| !c.is_alphabetic()).any(|word| kind.is_word(word));
        named(self) || !KINDS.into_iter().any(named)
    }

    /// Whether the host calls this kind so.
    pub fn is_word(self, word: &str) -> bool {
        self.words.contains(&word)
    }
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

/// Four digits from the system's randomness.
pub(crate) fn code() -> String {
    format!("{:04}", RandomState::new().hash_one(unix_ms()) % 10_000)
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// The newest code of each kind of job. Clones share them, so that a code for one kind is no
/// wrong try for another that waits too.
#[derive(Debug, Clone, Default)]
pub struct Codes(Arc<Mutex<BTreeMap<&'static str, String>>>);

impl Codes {
    /// A code that no other kind has.
    pub(crate) fn draw(&self, kind: Kind, new: fn() -> String) -> String {
        let mut codes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            let code = new();
            if !codes.iter().any(|(other, theirs)| *other != kind.name && *theirs == code) {
                codes.insert(kind.name, code.clone());
                return code;
            }
        }
    }

    fn of_another(&self, kind: Kind, code: &str) -> bool {
        let codes = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        codes.iter().any(|(other, theirs)| *other != kind.name && theirs == code)
    }
}

/// A job that may start now, with the code that goes into its id. Only [`Waiting`] makes one: for the right
/// code, or without it if the owner set `confirm = false` and the goal is not an idea. The fields are
/// private, so a runner cannot start anything else.
#[derive(Debug, PartialEq)]
pub(crate) struct Cleared<T> {
    what: T,
    code: String,
}

impl<T> Cleared<T> {
    pub fn take(self) -> (T, String) {
        (self.what, self.code)
    }
}

/// Whether a job waits for its code. An idea always does, because chat may be behind it.
fn needs_code(goal: &Goal, confirm: bool) -> bool {
    confirm || goal.is_idea()
}

/// A job that starts once the host repeats its code.
pub(crate) struct Waiting<T> {
    what: T,
    code: String,
    tries: u8,
    until: u64,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Given<T> {
    Right(Cleared<T>),
    /// It goes on waiting.
    Wrong,
    /// It was wrong too often, or too late.
    Dropped,
    NotOurs,
}

impl<T: Clone + AsRef<Goal>> Waiting<T> {
    /// `confirm` is what the table says. It comes back if it has to wait all the same.
    pub fn without_code(self, confirm: bool) -> Result<Cleared<T>, Self> {
        if needs_code(self.what.as_ref(), confirm) {
            return Err(self);
        }
        Ok(Cleared { what: self.what, code: self.code })
    }

    pub fn new(what: T, code: String, now: u64) -> Self {
        Self { what, code, tries: TRIES, until: now + confirm_ms() }
    }

    pub fn what(&self) -> &T {
        &self.what
    }

    /// `said` is what came after `!confirm`, by typing or by speech.
    pub fn given(&mut self, said: &str, kind: Kind, codes: &Codes, now: u64) -> Given<T> {
        let given = digits(said);
        if given != self.code && codes.of_another(kind, &given) {
            return Given::NotOurs;
        }
        if now > self.until {
            return Given::Dropped;
        }
        if given == self.code {
            return Given::Right(Cleared { what: self.what.clone(), code: self.code.clone() });
        }
        self.tries = self.tries.saturating_sub(1);
        if self.tries == 0 { Given::Dropped } else { Given::Wrong }
    }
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
    may_run: bool,
}

impl End {
    pub fn failed(line: Line, note: Note, may_run: bool) -> Self {
        Self { done: false, line, note, text: String::new(), report: None, may_run }
    }
}

/// What the host, viewers and the personas get to know of the jobs of one kind. What belongs to one job is in its [`Shown`].
pub(crate) struct News {
    kind: Kind,
    manner: Manner,
    private: Private,
    cast: Cast,
    known: Known,
    /// Who talks with the host about the job that they ask for, and tells about it once it starts.
    by: Option<String>,
    said: u64,
    /// What personas said last, besides about jobs. The mic may hear it and take it for the host.
    lines: VecDeque<String>,
    /// The newest signals that say that the mic heard something. One may come before the command of the last.
    mic: VecDeque<u64>,
    /// The command of the moment came by the mic.
    is_spoken: bool,
    /// Where jobs work, if it is on GitHub.
    repo: Option<Repo>,
    base: String,
    /// Whether everything that a job needs was seen on GitHub, or the owner was told.
    looked: bool,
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
            lines: VecDeque::new(),
            mic: VecDeque::new(),
            is_spoken: false,
            repo: Repo::of(github).ok(),
            base: github.base.clone(),
            looked: false,
        }
    }

    /// Asks `url` instead of GitHub, for tests.
    pub fn at(&mut self, url: &str) {
        self.repo = self.repo.take().map(|repo| repo.at(url));
    }

    /// As if GitHub had everything, for tests.
    pub fn trusting(&mut self) {
        self.looked = true;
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

    /// The goal with the issue that it names, or nothing if a job must not start. Says why.
    pub fn goes_on(&mut self, found: Looked, goal: Goal, re: u64, out: &mut Out) -> Option<Goal> {
        if !found.missing.is_none_or(|missing| self.is_ready(missing, re, out)) {
            return None;
        }
        match found.issue {
            None => Some(goal),
            Some(Ok(issue)) => {
                let Issue { number, title, text } = &issue;
                tracing::info!(target: PRIVATE, "issue {number}, as Claude gets it: {title}\n{text}");
                Some(goal.with(issue))
            }
            Some(Err(unfit)) => {
                if let Unfit::NotOwners(number) = unfit {
                    tracing::warn!(
                        "issue {number} was not passed on. Only an issue that the owner of the repository wrote, and \
                         that nobody else edited or renamed, is. Say it in your own words, or write an issue of your own"
                    );
                }
                self.say(&Line::Unfit(unfit), Mood::Neutral, Some(re), out);
                None
            }
        }
    }

    /// Says what is missing. False if a job would only fail.
    fn is_ready(&mut self, missing: Result<Option<Missing>, String>, re: u64, out: &mut Out) -> bool {
        match missing {
            Ok(None) => self.looked = true,
            Ok(Some(missing)) => {
                tracing::warn!("{}", missing.advice());
                self.say(&Line::Missing(missing), Mood::Sad, Some(re), out);
                // What stops a job is looked for again, because the owner may mend it meanwhile.
                self.looked = !missing.stops();
                return self.looked;
            }
            // It says nothing about the repository. The next job looks again.
            Err(why) => tracing::warn!(%why, "nobody knows whether GitHub is ready for a {}", self.kind.name),
        }
        true
    }

    /// Takes what is no command, and notes where a command came from. True if it was one.
    pub fn is_command(&mut self, sig: &Signal) -> bool {
        match sig.topic.as_str() {
            host::HEARD => {
                self.mic.push_back(sig.n);
                self.mic.drain(..self.mic.len().saturating_sub(LINES));
            }
            persona::SPEAK => {
                let Some(speak) = sig.read::<Speak>() else { return false };
                // What is said about a job repeats what the host asked for.
                if !KINDS.iter().any(|kind| speak.line_id.starts_with(&format!("{}-", kind.name))) {
                    self.lines.push_back(speak.text);
                    self.lines.drain(..self.lines.len().saturating_sub(LINES));
                }
            }
            _ => {
                self.is_spoken = sig.re.is_some_and(|re| self.mic.contains(&re));
                return true;
            }
        }
        false
    }

    /// What the host asks for with these words. They are an idea if they repeat one, or if they came by the
    /// mic and a persona has just said them.
    pub fn goal(&self, words: &str) -> Goal {
        let ideas = self.known.past().map(|past| past.all_from(&[IDEA])).unwrap_or_default();
        let is_theirs = ideas.iter().any(|idea| repeats(words, bare(idea)))
            || self.is_spoken && self.lines.iter().any(|line| repeats(words, line));
        if is_theirs { Goal::idea(words) } else { Goal::said(words) }
    }

    /// "That one": the newest idea of today, if there is one.
    pub fn idea(&self) -> Option<Goal> {
        Some(Goal::idea(bare(&self.known.past()?.newest_today(IDEA)?)))
    }

    /// The goal as a persona may repeat it, or nothing if viewers may not know it. They heard an idea already,
    /// and the host has to hear which one it is.
    pub fn repeated(&self, goal: &Goal) -> Option<String> {
        let is_public = self.manner.on_stream || goal.is_idea();
        is_public.then(|| self.private.line(goal.words(), REPEATED_CHARS)).flatten()
    }

    /// The goal of a job in at most so many letters, to tell it from others. Nothing if viewers may not know it.
    pub fn in_short(&self, goal: &str, chars: usize) -> Option<String> {
        self.manner.on_stream.then(|| self.private.line(goal, chars)).flatten()
    }

    /// For the hub's window: what starts this job, and with which code.
    pub fn next_step(&self, goal: &Goal, confirm: bool, code: &str) -> String {
        let name = self.kind.name;
        match (needs_code(goal, confirm), goal.is_idea()) {
            (true, true) => format!(
                "These are words of a persona, and chat may be behind them, so read them first. No issue is read for \
                 them. To start it: !confirm {code}"
            ),
            (true, false) => format!("To start it: !confirm {code}"),
            (false, _) => format!("It starts now. To stop {}: !cancel {name}", self.kind.stops),
        }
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

    /// The next job is told by whom the host named, or by whose turn it is.
    pub fn told_by(&mut self, named: Option<String>) {
        self.by = named.or_else(|| self.manner.who.turn());
    }

    /// The text as viewers may get it, or nothing if they may not.
    pub fn public(&self, text: &str) -> Option<String> {
        self.manner.on_stream.then(|| self.private.line(text, PUBLIC_CHARS)).flatten()
    }

    /// Who talks with the host about the next job.
    pub fn teller(&self) -> Option<String> {
        self.by.clone()
    }

    pub fn language_of(&self, by: Option<&str>) -> Language {
        self.cast.get(by).language()
    }

    /// Something for a persona to say. It is public, so what others wrote comes here through
    /// [`Self::public`]. `re` is the command that it answers. Without one the mouth may drop it, as
    /// too much at once.
    pub fn say(&mut self, line: &Line, mood: Mood, re: Option<u64>, out: &mut Out) {
        self.say_by(self.by.clone(), line, mood, re, out);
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
            None => out.say(persona::OFFER_ATTENTION, json!(offer)),
        }
    }

    /// Says why a new job cannot be asked for now, if so.
    pub fn refuses(&mut self, goal: &str, token: &Secret, busy: bool, re: u64, out: &mut Out) -> bool {
        let name = self.kind.name;
        let (line, mood) = if token.reveal().is_none() {
            tracing::warn!("a {name} needs `github_token` under [github]");
            (Line::NotSetUp, Mood::Sad)
        } else if busy {
            (Line::Busy, Mood::Neutral)
        } else if goal.chars().count() > GOAL_CHARS {
            (Line::TooLong, Mood::Neutral)
        } else {
            return false;
        };
        self.say(&line, mood, Some(re), out);
        true
    }

    /// Says what came of a code that did not start anything.
    pub fn unconfirmed<T>(&mut self, given: &Given<T>, re: u64, out: &mut Out) {
        match given {
            Given::Wrong => self.say(&Line::WrongCode, Mood::Neutral, Some(re), out),
            Given::Dropped => {
                tracing::warn!("the {} was dropped: the code was wrong or too late", self.kind.name);
                self.say(&Line::Dropped, Mood::Sad, Some(re), out);
            }
            Given::Right(_) | Given::NotOurs => {}
        }
    }

    pub fn cannot_start(&mut self, re: u64, out: &mut Out) {
        self.say(&Line::CannotStart, Mood::Sad, Some(re), out);
    }

    /// A job that begins, or one from before a restart. Whoever talked with the host about it tells of it to its end.
    /// Its card comes with the first news.
    pub fn show(&self, of: Subject) -> Shown {
        self.show_by(self.by.clone(), of)
    }

    pub fn show_by(&self, by: Option<String>, of: Subject) -> Shown {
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
    pub fn started(&mut self, job: &Shown, re: Option<u64>, out: &mut Out) {
        out.say(self.kind.start, json!(Job { id: job.of.id.clone() }));
        let goal = self.manner.on_stream.then(|| self.private.line(&job.of.goal, REPEATED_CHARS)).flatten();
        let line = Line::Started { agent: job.of.agent.clone(), goal };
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
        let opened = self.private.opened(&came.report);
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
            may_run: false,
        }
    }

    pub fn unstarted(may_run: bool) -> End {
        match may_run {
            true => End::failed(Line::MaybeStarted, Note::MaybeStarted, true),
            false => End::failed(Line::NotStarted, Note::NotStarted, false),
        }
    }

    /// Tells everybody how a job ended, and keeps that for later streams.
    pub fn end(&mut self, mut job: Shown, end: End, told: Told, re: Option<u64>, out: &mut Out) {
        let End { done, line, note, text, report, may_run } = end;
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
        let told = Told { state: said.clone(), ended: Some(unix_ms()), may_run, report, ..told };
        self.know(&job, told);
        let Shown { of, by, .. } = job;
        out.say(topic, json!(Job { id: of.id }));
        // Only what viewers got, because it may be repeated. What came of it goes first, as a long text is cut.
        if let Some(goal) = self.public(&of.goal) {
            let text = remembered(language, self.kind, of.agent.as_deref(), &said, &goal);
            self.known.remember(self.kind.name, &text);
        }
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
    fn a_code_is_four_digits_and_is_read_from_typing_or_speech() {
        assert_eq!(code().len(), 4);
        assert_eq!(digits("1 2, 3-4."), "1234");
    }

    #[test]
    fn a_code_for_one_kind_is_no_wrong_try_for_another() {
        let codes = Codes::default();
        let what = Goal::said("x");
        let mut a = Waiting::new(what.clone(), codes.draw(SESSION, || "1111".into()), 0);
        let mut b = Waiting::new(what, codes.draw(TASK, || "2222".into()), 0);
        for _ in 0..5 {
            assert_eq!(b.given("1 1 1 1", TASK, &codes, 1), Given::NotOurs);
        }
        assert!(matches!(a.given("1111", SESSION, &codes, 1), Given::Right(_)));
        assert_eq!(b.given("1111", TASK, &codes, 1), Given::NotOurs, "also once the other has started");
        assert_eq!([(); 3].map(|()| b.given("3333", TASK, &codes, 1)), [Given::Wrong, Given::Wrong, Given::Dropped]);
        assert_eq!(a.given("1111", SESSION, &codes, confirm_ms() + 1), Given::Dropped, "too late");
    }

    #[test]
    fn only_the_code_starts_an_idea() {
        let waiting = |goal| Waiting::new(goal, "1111".into(), 0);
        assert!(waiting(Goal::said("x")).without_code(false).is_ok());
        assert!(waiting(Goal::said("x")).without_code(true).is_err());
        for confirm in [false, true] {
            let mut idea = waiting(Goal::idea("x")).without_code(confirm).expect_err("it waits");
            assert_eq!(idea.given("2222", SESSION, &Codes::default(), 1), Given::Wrong);
            assert!(matches!(idea.given("1111", SESSION, &Codes::default(), 1), Given::Right(_)));
        }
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

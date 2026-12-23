//! What a session and a task have in common, so that each has only what is its own: the code that
//! starts one, the card, what is said about it, and what the personas know of it.

use crate::{
    github::{Missing, Repo},
    issue::{Goal, Issue, Unfit},
    job_words::{self, Line, Note, remembered},
    known::{Known, Told},
    private::Private,
};
use pulse_core::{
    Language, Secret,
    cast::{Cast, Who},
    jobs::{GitHub, SessionTable, TaskTable},
};
use pulse_link::{Out, PRIVATE, unix_ms};
use pulse_wire::{
    job::{self, Job},
    persona::{self, Mood, Offer},
    stage::{self, Area, CardProps, CardTone, TagProps},
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    hash::{BuildHasher, RandomState},
    sync::{
        Arc, Mutex, PoisonError,
        mpsc::{Receiver, TryRecvError, channel},
    },
};

/// How long a job waits for its code, or for a name.
pub(crate) const CONFIRM_MS: u64 = 5 * 60_000;
const TRIES: u8 = 3;
/// The time between two looks at a job.
pub(crate) const POLL_MS: u64 = 10_000;
/// This many failed looks in a row are more than a blip, so it is said.
const LOST: u8 = 6;
const GOAL_CHARS: usize = 1_000;
/// The card is renewed at each look, so it goes away by itself if this program does.
const CARD_MS: u64 = 60_000;
/// What fits on the card, and in a line with a few words before it.
pub(crate) const PUBLIC_CHARS: usize = 160;
/// Of what a persona repeats, with the words around it in a line of the mouth.
pub(crate) const REPEATED_CHARS: usize = 120;
/// Of a report, on the card and in what the personas know.
const REPORT_CHARS: usize = 3_000;
/// How fast a report scrolls by, which is a little faster than people read aloud.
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
}

pub(crate) const SESSION: Kind = Kind {
    name: "session",
    spanish: "sesión",
    words: &["session", "sesión", "sesion"],
    start: job::SESSION_START,
    done: job::SESSION_DONE,
    failed: job::SESSION_FAILED,
};
pub(crate) const TASK: Kind = Kind {
    name: "task",
    spanish: "tarea",
    words: &["task", "tarea"],
    start: job::TASK_START,
    done: job::TASK_DONE,
    failed: job::TASK_FAILED,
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
        let named = |kind: Kind| said.split(|c: char| !c.is_alphabetic()).any(|word| kind.words.contains(&word));
        named(self) || !KINDS.into_iter().any(named)
    }
}

/// Why there is no job to follow.
pub(crate) struct Unstarted {
    pub why: String,
    /// Nobody knows whether it was started. If so it is running.
    pub may_run: bool,
}

/// What came of a job.
#[derive(Debug, PartialEq)]
pub(crate) struct Finished {
    pub report: String,
    /// One sentence for viewers, or nothing.
    pub on_stream: String,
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

/// A job that starts once the host repeats its code.
pub(crate) struct Waiting<T> {
    pub what: T,
    pub code: String,
    tries: u8,
    until: u64,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Given {
    Right,
    /// It goes on waiting.
    Wrong,
    /// It was wrong too often, or too late.
    Dropped,
    /// It is for another job.
    NotOurs,
}

impl<T> Waiting<T> {
    pub fn new(what: T, code: String, now: u64) -> Self {
        Self { what, code, tries: TRIES, until: now + CONFIRM_MS }
    }

    /// `said` is what came after `!confirm`, by typing or by speech.
    pub fn given(&mut self, said: &str, kind: Kind, codes: &Codes, now: u64) -> Given {
        let given = digits(said);
        if given != self.code && codes.of_another(kind, &given) {
            return Given::NotOurs;
        }
        if now > self.until {
            return Given::Dropped;
        }
        if given == self.code {
            return Given::Right;
        }
        self.tries = self.tries.saturating_sub(1);
        if self.tries == 0 { Given::Dropped } else { Given::Wrong }
    }
}

/// The one call that a job has in flight, and the host's command that it is for.
pub(crate) struct Call<T>(Option<(Receiver<T>, Option<u64>)>);

pub(crate) enum Came<T> {
    /// Nothing is in flight.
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
    /// The issue that the host named, if any.
    issue: Option<Result<Issue, Unfit>>,
}

/// What the table says about telling of its jobs.
pub(crate) struct Manner {
    who: Who,
    on_stream: bool,
    full_report: bool,
    show_seconds: u64,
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

/// How a job ended.
pub(crate) struct End {
    done: bool,
    line: Line,
    note: Note,
    /// For the card. Without it the goal stays.
    text: String,
    report: Option<String>,
    /// Nobody knows whether it goes on.
    may_run: bool,
}

impl End {
    pub fn failed(line: Line, note: Note, may_run: bool) -> Self {
        Self { done: false, line, note, text: String::new(), report: None, may_run }
    }
}

/// What the host, viewers and the personas get to know of the jobs of one kind.
pub(crate) struct News {
    kind: Kind,
    manner: Manner,
    private: Private,
    cast: Cast,
    known: Known,
    /// Who tells about the job of the moment.
    by: Option<String>,
    said: u64,
    card: CardProps,
    /// Once a job is under way, how much of its limit is used, if that is known.
    away: Option<Option<f64>>,
    /// How many looks in a row have failed.
    unseen: u8,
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
            card: CardProps::default(),
            away: None,
            unseen: 0,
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

    /// The goal as a persona may repeat it, or nothing if viewers may not know it.
    pub fn repeated(&self, goal: &str) -> Option<String> {
        self.manner.on_stream.then(|| self.private.line(goal, REPEATED_CHARS)).flatten()
    }

    /// Shares what a job does with every persona.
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
        self.known.set(self.kind.name, None);
    }

    /// The next job is told by whom the host named, or by whose turn it is.
    pub fn told_by(&mut self, named: Option<String>) {
        self.by = named.or_else(|| self.manner.who.turn());
    }

    /// The text as viewers may get it, or nothing if they may not.
    pub fn public(&self, text: &str) -> Option<String> {
        self.manner.on_stream.then(|| self.private.line(text, PUBLIC_CHARS)).flatten()
    }

    /// Of whoever tells about the job of the moment.
    pub fn language(&self) -> Language {
        self.cast.get(self.by.as_deref()).language()
    }

    /// Something for a persona to say. It is public, so what others wrote comes here through
    /// [`Self::public`]. `re` is the command that it answers. Without one the mouth may drop it, as
    /// too much at once.
    pub fn say(&mut self, line: &Line, mood: Mood, re: Option<u64>, out: &mut Out) {
        self.said += 1;
        let offer = Offer {
            line_id: format!("{}-{}-{}", self.kind.name, unix_ms(), self.said),
            text: line.text(self.language(), self.kind),
            mood,
            about: None,
            persona: self.by.clone(),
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
    pub fn unconfirmed(&mut self, given: &Given, re: u64, out: &mut Out) {
        match given {
            Given::Wrong => self.say(&Line::WrongCode, Mood::Neutral, Some(re), out),
            Given::Dropped => {
                tracing::warn!("the {} was dropped: the code was wrong or too late", self.kind.name);
                self.say(&Line::Dropped, Mood::Sad, Some(re), out);
            }
            Given::Right | Given::NotOurs => {}
        }
    }

    pub fn cannot_start(&mut self, re: u64, out: &mut Out) {
        self.say(&Line::CannotStart, Mood::Sad, Some(re), out);
    }

    /// Shows a job under way, which is a tag once it has left, and has the personas know of it.
    pub fn working(&mut self, of: &Subject, note: Note, told: Told, out: &mut Out) {
        self.unseen = 0;
        self.set_card(of, CardTone::Working, "", &note);
        self.know(of, told);
        self.show_card(CARD_MS, out);
    }

    /// As [`Self::working`], for one from before a restart, whose card comes with the first look.
    pub fn resumes(&mut self, of: &Subject, told: Told) {
        self.set_card(of, CardTone::Working, "", &Note::Working);
        self.know(of, told);
    }

    /// Says on the bus and aloud that a job began.
    pub fn started(&mut self, of: &Subject, re: Option<u64>, out: &mut Out) {
        out.say(self.kind.start, json!(Job { id: of.id.clone() }));
        let goal = self.repeated(&of.goal);
        self.say(&Line::Started { agent: of.agent.clone(), goal }, Mood::Happy, re, out);
    }

    /// A look at the job failed. The next one tries again, because the job carries on without us.
    pub fn unseen(&mut self, of: &Subject, told: Told, re: Option<u64>, out: &mut Out) {
        self.unseen = self.unseen.saturating_add(1);
        if self.unseen >= LOST {
            self.card.note = Note::Unknown.text(self.cast.main().language());
        }
        self.know(of, told);
        if self.unseen == LOST {
            self.say(&Line::Unseen, Mood::Sad, re, out);
        }
        self.show_card(CARD_MS, out);
    }

    /// `agent` did it, if it was one.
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

    /// Why a job did not start, as it is said and shown.
    pub fn unstarted(may_run: bool) -> End {
        match may_run {
            true => End::failed(Line::MaybeStarted, Note::MaybeStarted, true),
            false => End::failed(Line::NotStarted, Note::NotStarted, false),
        }
    }

    /// Tells everybody how a job ended, and keeps that for later streams.
    pub fn end(&mut self, of: &Subject, end: End, told: Told, re: Option<u64>, out: &mut Out) {
        let End { done, line, note, text, report, may_run } = end;
        let (tone, topic, mood) = match done {
            true => (CardTone::Done, self.kind.done, Mood::Happy),
            false => (CardTone::Failed, self.kind.failed, Mood::Sad),
        };
        self.set_card(of, tone, &text, &note);
        if let Some(report) = &report {
            self.card.text = format!("{}\n{report}", self.card.text).trim_start().into();
            self.card.scroll_seconds = Some(self.card.text.chars().count() as u64 / READ_CHARS_PER_SECOND + 10);
        }
        let seconds = self.manner.show_seconds.max(self.card.scroll_seconds.unwrap_or(0));
        self.show_card(seconds.saturating_mul(1_000), out);
        let (language, said) = (self.language(), line.text(self.language(), self.kind));
        let told = Told { state: said.clone(), ended: Some(unix_ms()), may_run, report, ..told };
        self.know(of, told);
        out.say(topic, json!(Job { id: of.id.clone() }));
        // Only what viewers got, because it may be repeated. What came of it goes first, as a long text is cut.
        if let Some(goal) = self.public(&of.goal) {
            let text = remembered(language, self.kind, of.agent.as_deref(), &said, &goal);
            self.known.remember(self.kind.name, &text);
        }
        self.say(&line, mood, re, out);
        self.unseen = 0;
    }

    fn know(&self, of: &Subject, told: Told) {
        self.known.set(self.kind.name, Some(Told { asked: self.public(&of.goal), ..told }));
    }

    /// Without `text` it shows the goal.
    fn set_card(&mut self, of: &Subject, tone: CardTone, text: &str, note: &Note) {
        let text = self.public(if text.is_empty() { &of.goal } else { text }).unwrap_or_default();
        self.away = (tone == CardTone::Working && *note != Note::Starting).then(|| note.used());
        // The card is for everybody, whoever tells of the job.
        let language = self.cast.main().language();
        let title = of.agent.clone().unwrap_or(self.kind.called(language).into());
        self.card = CardProps { title, text, note: note.text(language), tone, scroll_seconds: None };
    }

    fn show_card(&self, ttl_ms: u64, out: &mut Out) {
        let (id, card) = (self.kind.name, self.card.clone());
        let put = match self.away {
            Some(used) => {
                let tag = TagProps { on: "pole".into(), used, card };
                json!({"id": id, "kind": "tag", "area": Area::Board, "props": tag, "ttl_ms": ttl_ms})
            }
            None => json!({"id": id, "kind": "card", "area": Area::Board, "props": card, "ttl_ms": ttl_ms}),
        };
        out.say(stage::PUT, put);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_core::cast::{Persona, Shared};

    #[test]
    fn a_cancel_is_for_what_it_names_or_for_everything() {
        for (said, session, task) in [
            ("", true, true),
            ("session", true, false),
            ("the task, please", false, true),
            ("la Sesión", true, false),
            ("tarea", false, true),
            ("it now", true, true),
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
        let mut a = Waiting::new((), codes.draw(SESSION, || "1111".into()), 0);
        let mut b = Waiting::new((), codes.draw(TASK, || "2222".into()), 0);
        for _ in 0..5 {
            assert_eq!(b.given("1 1 1 1", TASK, &codes, 1), Given::NotOurs);
        }
        assert_eq!(a.given("1111", SESSION, &codes, 1), Given::Right);
        assert_eq!(b.given("1111", TASK, &codes, 1), Given::NotOurs, "also once the other has started");
        assert_eq!([(); 3].map(|()| b.given("3333", TASK, &codes, 1)), [Given::Wrong, Given::Wrong, Given::Dropped]);
        assert_eq!(a.given("1111", SESSION, &codes, CONFIRM_MS + 1), Given::Dropped, "too late");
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

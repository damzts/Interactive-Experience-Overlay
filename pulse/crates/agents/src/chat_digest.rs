use crate::ResponderNode;
use crate::{
    budget::Budget,
    claude::on_now,
    day::{CHAT, named},
    past::{Forget, Kept, Past, read},
    summarize::{Noted, Reply, request, summarize, system},
    tidy::{Job, Missed},
    watch::Watch,
    window::{MAX_MESSAGES, Talk, Window},
};
use anthropic::Client;
use chrono::NaiveDate;
use pulse_core::{Language, cast::Cast, config::Digest, text::denied};
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal,
    claude::{self, Work},
    digest::{self, Question, Ready, Unavailable},
    host::{self, Cmd, Command, Now},
    persona::{self, Offer, Speak},
    twitch::{self, Chat, Event, Happening, Origin, Removed},
    vote,
};
use serde_json::{Value, json};
use std::{
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

/// `!digest` is answered no more often than this.
const MIN_GAP_MS: u64 = 60_000;

/// How often to look whether a day of the memory needs tidying, and how long to wait after a failure.
const LOOK_MS: u64 = 60_000;
const AGAIN_MS: u64 = 60 * 60_000;

/// A day that is tidied, and whether it was over.
type Turn = (NaiveDate, bool);

/// Who was told to by `!tidy`, and the number of that signal.
type Asker = (Option<String>, u64);

struct Tidying {
    turn: Turn,
    /// Why it was not tidied, if it was not.
    end: Receiver<Result<(), Missed>>,
    asked: Option<Asker>,
}

const NOT_TIDIED: [&str; 2] =
    ["I could not tidy up my notes. Check the console.", "No pude ordenar mis notas. Revisa la consola."];

/// The most notes of one recap.
const MAX_NOTES: usize = 3;

/// Nobody asks later about a raid that was smaller.
const RAID: u32 = 5;

struct Calling {
    reply: Receiver<Reply>,
    /// The id of the persona that it is written as, who will say it.
    by: String,
    /// Who wrote each message, in the order of their numbers.
    viewers: Vec<(Origin, String)>,
    /// What a moderator took away meanwhile.
    removed: Vec<Removed>,
    /// Messages that her answers in this recap were to.
    answered: Vec<Origin>,
    /// She was told to forget everything meanwhile.
    forget: bool,
    /// The `!digest` that asked, if one did.
    re: Option<u64>,
}

pub struct DigestNode {
    config: Digest,
    cast: Cast,
    /// `None` without an API key: nothing is ever sent.
    client: Option<Client>,
    budget: Budget,
    window: Window,
    /// What the host says is on.
    now: String,
    calling: Option<Calling>,
    started: Option<u64>,
    last_try: Option<u64>,
    made: u64,
    watch: Watch,
    /// Nothing if she is not to remember.
    past: Option<Past>,
    talk: Talk,
    /// Whether viewers can read what the host says. If not, it goes in no recap.
    host_is_public: bool,
    tidying: Option<Tidying>,
    /// The file of today, as it was after it was last tidied or paid for in vain.
    tidied: String,
    /// What is not paid for again while the hub runs.
    given_up: Vec<Turn>,
    next_look: u64,
    /// Of the tidying. Viewers see nothing of it but what it used.
    tidy_watch: Watch,
}

/// Where a note is from and whose messages are behind it, or nothing if it may not be kept. The model
/// says only which messages. Whoever wrote them decides the rest.
fn source(note: &Noted, viewers: &[(Origin, String)]) -> Option<(&'static str, Vec<Origin>)> {
    let numbers = || note.from.iter().filter_map(|n| usize::try_from(n.as_u64()?).ok());
    let of_chat: Vec<&(Origin, String)> = numbers().filter_map(|n| viewers.get(n.checked_sub(1)?)).collect();
    let Some((first, _)) = of_chat.first() else {
        return numbers().any(|n| n > MAX_MESSAGES).then_some(("host", vec![]));
    };
    // What one viewer says is about that viewer, or a lie that nobody else believes.
    let several = of_chat.iter().any(|(from, _)| from.user_id != first.user_id);
    several.then(|| (CHAT, of_chat.iter().map(|(from, _)| from.clone()).collect()))
}

impl DigestNode {
    pub fn new(config: Digest, cast: &Cast, client: Option<Client>, budget: Budget) -> Self {
        Self {
            config,
            cast: cast.clone(),
            client,
            budget,
            window: Window::default(),
            now: String::new(),
            calling: None,
            started: None,
            last_try: None,
            made: 0,
            watch: Watch::new(Work::Digest, &cast.deny, true),
            past: None,
            talk: Talk::default(),
            host_is_public: false,
            tidying: None,
            tidied: String::new(),
            given_up: vec![],
            next_look: 0,
            tidy_watch: Watch::new(Work::Digest, &cast.deny, false),
        }
    }

    /// Whether viewers may follow the calls: what the model is thinking about, and what it used.
    pub fn watched(mut self, on: bool) -> Self {
        self.watch.on = on;
        self.tidy_watch.on = on;
        self
    }

    /// Keeps notes for later streams. They cover what the host says to her only if viewers can
    /// read that anyway, because she may repeat what she remembers.
    pub fn remembering(mut self, past: Option<Past>, host_is_public: bool) -> Self {
        self.past = past;
        self.host_is_public = host_is_public;
        self
    }

    /// Everything from before and this stream too, or one day. `by` is whoever was told to.
    fn forget(&mut self, args: &str, by: Option<String>, re: u64, out: &mut Out) {
        let Some(past) = &self.past else { return };
        let (what, today) = (Forget::read(args, past.today()), past.today());
        let text = match what {
            Forget::Everything => {
                past.forget();
                ["Done. I forgot everything from before.", "Listo. Olvidé todo lo de antes."].map(String::from)
            }
            Forget::Day(day) if past.forget_day(day) => {
                [format!("Done. I forgot {}.", named(day)), format!("Listo. Olvidé el {day}.")]
            }
            Forget::Day(day) => [format!("I have nothing from {}.", named(day)), format!("No tengo nada del {day}.")],
            Forget::Unclear => [
                "I forgot nothing. Tell me one day, like yesterday or 2026-12-08.",
                "No olvidé nada. Dime un solo día, como ayer o 2026-12-08.",
            ]
            .map(String::from),
        };
        if what.is_now(today) {
            self.talk = Talk::default();
            self.window = Window::default();
            if let Some(calling) = &mut self.calling {
                calling.forget = true;
            }
        }
        self.reply(text, by, re, out);
    }

    /// Keeps what the host asked for, and says so.
    fn keep(&mut self, fact: &str, by: Option<String>, re: u64, out: &mut Out) {
        let Some(past) = &self.past else { return };
        let text = match past.ask_to_keep(fact) {
            Ok(()) => ["Got it. I will remember that.", "Anotado. Lo voy a recordar."],
            Err(Kept::Unfit) => [
                "I can't keep that. It is empty, too long, or has something I may not say.",
                "Eso no lo puedo guardar. Está vacío, es muy largo o tiene algo que no puedo decir.",
            ],
            Err(Kept::Full) => [
                "My list is full. Take something out of always.md first.",
                "Mi lista está llena. Quita algo de always.md primero.",
            ],
            Err(Kept::Unwritten) => ["I could not write that down.", "No lo pude anotar."],
        };
        self.reply(text.map(String::from), by, re, out);
    }

    /// Answers a command in the language of whoever says it: English, or else Spanish.
    fn reply(&mut self, [english, spanish]: [String; 2], by: Option<String>, re: u64, out: &mut Out) {
        let text = match self.cast.get(by.as_deref()).language() {
            Language::English => english,
            Language::Spanish => spanish,
        };
        self.made += 1;
        let line_id = format!("digest-{}", self.made);
        let line = Offer { line_id, text, mood: Default::default(), about: None, persona: by };
        out.answer(re, persona::OFFER_DIGEST, json!(line));
    }

    /// Keeps what a recap found worth it. True if some of it is from chat.
    fn remember(&self, notes: &[Noted], viewers: &[(Origin, String)]) -> bool {
        let Some(past) = &self.past else { return false };
        let mut of_chat = false;
        // A shorter name is also a word that anybody may use.
        let names: Vec<String> =
            viewers.iter().map(|(_, name)| name.clone()).filter(|name| name.chars().count() > 2).collect();
        for note in notes.iter().take(MAX_NOTES).filter(|note| !denied(&note.text, &names)) {
            if let Some((from, who)) = source(note, viewers) {
                of_chat |= from == CHAT;
                past.add_from(from, &note.text, who);
            }
        }
        of_chat
    }

    /// Tidies a day of the memory that is over or full, one at a time.
    fn tidy(&mut self, now: u64, out: &mut Out) {
        self.tidy_watch.pass_on(out);
        if let Some(tidying) = &self.tidying {
            let end = match tidying.end.try_recv() {
                Err(TryRecvError::Empty) => return,
                // Nobody knows what it cost.
                Err(TryRecvError::Disconnected) => Err(Missed::Never("the call broke off".into())),
                Ok(end) => end,
            };
            self.end_tidying(end, now, out);
        }
        let (Some(past), true) = (self.past.clone(), self.client.is_some()) else { return };
        if now < self.next_look {
            return;
        }
        self.next_look = now.saturating_add(LOOK_MS);
        let Some(job) = past.untidy(&self.given_up) else { return };
        if !job.is_worth_it() {
            if let Err(why) = past.name(&job) {
                self.missed(job.turn(), why, now);
            }
            return;
        }
        let turn = job.turn();
        if let Err(why) = self.start_tidying(job, None, out) {
            self.missed(turn, Missed::Later(why.into()), now);
        }
    }

    /// The error says why no call was made.
    fn start_tidying(&mut self, job: Job, asked: Option<Asker>, out: &mut Out) -> Result<(), &'static str> {
        let (Some(past), Some(client)) = (self.past.clone(), self.client.clone()) else {
            return Err("no API key under [digest]");
        };
        let (budget, model) = (self.budget.clone(), self.config.tidy_model);
        let worst = job.worst_case(model);
        budget.reserve(worst)?;
        let teller = self.tidy_watch.start(out);
        let (turn, (send, end)) = (job.turn(), channel());
        tokio::spawn(async move {
            let (tidied, cost) = past.tidy(&job, &client, model, &teller).await;
            budget.settle(worst, cost);
            // The node may be gone by now, and then nobody asks.
            let _ = send.send(tidied);
        });
        self.tidying = Some(Tidying { turn, end, asked });
        Ok(())
    }

    /// `!tidy`: today, which goes on. When it is over it is tidied like any other day.
    fn tidy_now(&mut self, by: Option<String>, re: u64, out: &mut Out) {
        let Some(past) = &self.past else { return };
        let text = if self.tidying.is_some() {
            ["I am tidying up already.", "Ya estoy ordenando."]
        } else if let Some(job) = past.so_far(&self.tidied) {
            let Err(why) = self.start_tidying(job, Some((by.clone(), re)), out) else { return };
            tracing::warn!(%why, "`!tidy` did nothing");
            NOT_TIDIED
        } else {
            ["There is nothing new to tidy up.", "No hay nada nuevo que ordenar."]
        };
        self.reply(text.map(String::from), by, re, out);
    }

    fn end_tidying(&mut self, end: Result<(), Missed>, now: u64, out: &mut Out) {
        let Some(Tidying { turn, asked, .. }) = self.tidying.take() else { return };
        let (day, is_over) = turn;
        if let Some(past) = &self.past
            && !is_over
            && !matches!(end, Err(Missed::Later(_)))
        {
            self.tidied = read(&past.file(day));
        }
        let Some((by, re)) = asked else {
            if let Err(why) = end {
                self.missed(turn, why, now);
            }
            return;
        };
        let text = match end {
            Ok(()) => ["Done. My notes of today are tidy.", "Listo. Ordené mis notas de hoy."],
            // What Pulse does by itself goes on as if nobody had asked.
            Err(Missed::Later(why) | Missed::Never(why)) => {
                tracing::warn!(%why, "`!tidy` did nothing");
                NOT_TIDIED
            }
        };
        self.reply(text.map(String::from), by, re, out);
    }

    fn missed(&mut self, turn: Turn, missed: Missed, now: u64) {
        let (day, _) = turn;
        match missed {
            Missed::Later(why) => {
                tracing::warn!(%why, "{day} was not tidied up. The next try is in an hour");
                self.next_look = now.saturating_add(AGAIN_MS);
            }
            // The next day need not wait for this one.
            Missed::Never(why) => {
                tracing::warn!(%why, "{day} was not tidied up, and its notes stay as they are");
                self.given_up.push(turn);
            }
        }
    }

    /// Keeps what happened, without asking a model.
    fn happened(&self, from: &str, text: &str) {
        if let Some(past) = &self.past {
            past.add(from, text);
        }
    }

    fn unavailable(why: impl Into<String>, re: Option<u64>, out: &mut Out) {
        let why = why.into();
        tracing::warn!(%why, "no digest");
        let body = json!(Unavailable { why });
        match re {
            Some(n) => out.answer(n, digest::UNAVAILABLE, body),
            None => out.say(digest::UNAVAILABLE, body),
        }
    }

    /// Starts a digest of what is in the window, or says why not. `by` is whoever the host named.
    fn start(&mut self, now: u64, by: Option<String>, re: Option<u64>, out: &mut Out) {
        self.last_try = Some(now);
        if self.calling.is_some() {
            return;
        }
        let Some(client) = self.client.clone() else {
            return Self::unavailable("no API key under [digest]", re, out);
        };
        if self.window.fresh() == 0 {
            return Self::unavailable("chat has said nothing new", re, out);
        }
        let (chat, viewers) = self.window.take();
        let by = by.or_else(|| self.config.who.turn());
        let me = self.cast.get(by.as_deref());
        let (talk, answered) = self.talk.take(&me.name);
        let past = self.past.as_ref().map(Past::block).unwrap_or_default();
        let (model, remember) = (self.config.model, self.past.is_some());
        let system = system(me, remember, !past.is_empty());
        let block = [on_now(&self.now), past, talk, chat].concat();
        let worst = request(model, remember, &system, &block).worst_case();
        if let Err(why) = self.budget.reserve(worst) {
            return Self::unavailable(why, re, out);
        }
        let (send, reply) = channel();
        let (deny, budget) = (self.cast.deny.clone(), self.budget.clone());
        let teller = self.watch.start(out);
        tokio::spawn(async move {
            let reply = summarize(&client, request(model, remember, &system, &block), &deny, &teller).await;
            budget.settle(worst, reply.cost);
            // The node may be gone by now, and then nobody wants the answer.
            let _ = send.send(reply);
        });
        self.calling =
            Some(Calling { reply, by: me.id.clone(), viewers, removed: vec![], answered, forget: false, re });
    }

    fn finish(&mut self, out: &mut Out) {
        let Some(calling) = &self.calling else { return };
        let reply = match calling.reply.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.calling = None;
                return;
            }
            Ok(reply) => reply,
        };
        let Some(Calling { by, viewers, removed, answered, forget, re, .. }) = self.calling.take() else { return };
        let (day_usd, day_cap_usd) = self.budget.day_usd().unzip();
        let (spent_usd, cap_usd) = (self.budget.spent_usd(), self.config.max_usd);
        tracing::info!(spent_usd, cap_usd, day_usd, day_cap_usd, "digest spend");
        let summary = match reply.summary {
            Ok(summary) => summary,
            Err(why) => return Self::unavailable(why, re, out),
        };
        self.made += 1;
        // Only here does a number become a name. A wrong one is nobody.
        let asked_by = |n: &Value| viewers.get((n.as_u64()? as usize).checked_sub(1)?).cloned();
        let gone = |from: &Origin| removed.iter().any(|r| r.covers(from));
        let any_gone = viewers.iter().any(|(from, _)| gone(from));
        // Nobody can tell what in it came from the message that was removed.
        let noted = !any_gone && !forget && !answered.iter().any(gone) && self.remember(&summary.notes, &viewers);
        let questions = summary.questions.into_iter().filter_map(|q| {
            let (about, viewer) = asked_by(&q.n).unzip();
            // Nobody's question may be the one that was removed.
            let unfit = about.as_ref().map_or(any_gone, gone);
            (!unfit).then_some(Question { viewer, about, text: q.text })
        });
        let ready = json!(Ready {
            summary: summary.summary.clone(),
            questions: questions.collect(),
            covers: viewers.len() as u32,
            noted,
        });
        let text = match self.cast.get(Some(&by)).language() {
            Language::English => format!("Chat recap: {}", summary.summary),
            Language::Spanish => format!("Resumen del chat: {}", summary.summary),
        };
        let line = json!(Offer {
            line_id: format!("digest-{}", self.made),
            text,
            mood: summary.mood,
            about: None,
            persona: Some(by),
        });
        match re {
            Some(n) => {
                out.answer(n, digest::READY, ready);
                out.answer(n, persona::OFFER_DIGEST, line);
            }
            None => {
                out.say(digest::READY, ready);
                out.say(persona::OFFER_DIGEST, line);
            }
        }
    }
}

impl Node for DigestNode {
    const WHO: &str = "chat-digest";
    const MAY: Grant = Grant {
        say: &[
            digest::READY,
            digest::UNAVAILABLE,
            persona::OFFER_DIGEST,
            claude::START,
            claude::THINKING,
            claude::DONE,
        ],
        hear: &[
            twitch::CHAT,
            twitch::EVENT,
            twitch::REMOVED,
            vote::RESULT,
            host::CMD,
            host::NOW,
            persona::OFFER_REPLY,
            persona::SPEAK,
        ],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == twitch::CHAT {
            if let Some(chat) = sig.read::<Chat>() {
                self.window.hear(&chat, &self.cast.deny);
            }
        } else if sig.topic == twitch::REMOVED {
            if let Some(removed) = sig.read::<Removed>() {
                self.window.forget(&removed);
                self.talk.forget(&removed);
                if let Some(past) = &self.past {
                    past.removed(&removed);
                }
                if let Some(calling) = &mut self.calling {
                    if calling.viewers.iter().any(|(from, _)| removed.covers(from)) {
                        self.watch.hush(out);
                    }
                    calling.removed.push(removed);
                }
            }
        } else if sig.topic == host::NOW {
            if let Some(now) = sig.read::<Now>() {
                if !now.text.is_empty() {
                    self.happened("now", &format!("On stream: {}", now.text));
                }
                self.now = now.text;
            }
        } else if sig.topic == twitch::EVENT {
            if let Some(Event { what: Happening::Raid { viewers, .. }, .. }) = sig.read()
                && viewers >= RAID
            {
                self.happened("raid", &format!("{viewers} viewers came with a raid."));
            }
        } else if sig.topic == vote::RESULT {
            // By the words in the signal, so that a new subject needs no change here.
            let word = |key: &str| sig.body[key].as_str().unwrap_or_default().replace('_', " ");
            let (about, pick, votes, voters) = (word("about"), word("pick"), &sig.body["votes"], &sig.body["voters"]);
            self.happened("vote", &format!("Chat voted on the {about}: {pick} won with {votes} of {voters} votes."));
        } else if sig.topic == persona::OFFER_REPLY {
            // A vote is announced in the same way, and is no talk.
            if sig.from == ResponderNode::WHO
                && let Some(offer) = sig.read::<Offer>()
            {
                let name = &self.cast.get(offer.persona.as_deref()).name;
                self.talk.offered(offer, name);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = sig.read::<Speak>() {
                self.talk.spoken(&speak.line_id);
            }
        } else if let Some(Cmd { cmd, args, to }) = sig.read() {
            match cmd {
                Command::Talk if self.host_is_public => self.talk.host(&args, &self.cast.deny),
                Command::Forget => self.forget(&args, to, sig.n, out),
                Command::Remember => self.keep(&args, to, sig.n, out),
                Command::Tidy => self.tidy_now(to, sig.n, out),
                Command::Digest => {
                    let now = steady_ms();
                    if self.last_try.is_some_and(|at| now.saturating_sub(at) < MIN_GAP_MS) {
                        return Self::unavailable("asked again too soon", Some(sig.n), out);
                    }
                    self.start(now, to, Some(sig.n), out);
                }
                _ => {}
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.watch.pass_on(out);
        self.finish(out);
        self.tidy(now, out);
        let every = self.config.every_minutes.saturating_mul(60_000);
        let started = *self.started.get_or_insert(now);
        let waited = now.saturating_sub(self.last_try.unwrap_or(started)) >= every;
        // Without a key the timer stays quiet. Only `!digest` says why there is none.
        if every > 0 && waited && self.client.is_some() && self.window.fresh() >= self.config.min_messages {
            self.start(now, None, None, out);
        }
    }
}

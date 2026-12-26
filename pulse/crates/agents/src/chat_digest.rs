//! Sums up what chat wrote when the host asks, and keeps the memory of the streams. One call to Claude does both.

use crate::ResponderNode;
use crate::{
    budget::Budget,
    caller::Caller,
    claude::on_now,
    day::{CHAT, named},
    past::{Forget, Kept, Past, read},
    summarize::{self, Noted, Summary, request, summarize},
    tidy::{Job, Missed},
    watch::Watch,
    window::{MAX_MESSAGES, Senders, Talk, Window},
};
use anthropic::Client;
use chrono::NaiveDate;
use pulse_link::{Grant, Node, Out};
use pulse_settings::{Language, cast::Cast, config::Digest, system, text::denied};
use pulse_wire::{
    Signal,
    claude::{self, Work},
    digest::{self, Ready, Unavailable},
    host::{self, Cmd, Command, Now},
    persona::{self, Offer, Speak},
    twitch::{self, Chat, Event, Happening, Origin, Removed},
    vote,
};
use serde_json::json;
use std::time::Duration;

/// How often to look whether a day of the memory needs tidying.
const LOOK_MS: u64 = 60_000;

/// A day that is tidied, and whether it was over.
type Turn = (NaiveDate, bool);

/// What asked for something.
#[derive(Clone, Copy)]
struct Re {
    n: u64,
    /// Whether the host typed it. Nobody waits for an answer to a rule or a program.
    host: bool,
}

struct Tidying {
    turn: Turn,
    /// The `!tidy` that asked, if one did.
    asked: Option<Re>,
}

const NOT_TIDIED: [&str; 2] =
    ["I could not tidy up my notes. Check the console.", "No pude ordenar mis notas. Revisa la consola."];

/// Why there is no recap, in English and in Spanish.
const BUSY: [&str; 2] = ["I am reading chat already.", "Ya estoy leyendo el chat."];
const NOTHING_NEW: [&str; 2] = ["Chat has said nothing new.", "El chat no ha dicho nada nuevo."];
/// Only the host said something, and that is no recap of chat.
const WENT_OVER: [&str; 2] = [
    "Chat has said nothing new, but I went over what you told me.",
    "El chat no ha dicho nada nuevo, pero repasé lo que me contaste.",
];
const NO_KEY: [&str; 2] = ["I can't recap chat without an API key.", "Sin una clave de API no puedo resumir el chat."];
const NO_MONEY: [&str; 2] =
    ["I can't recap chat. The money for it is used up.", "No puedo resumir el chat. Se acabó el dinero para eso."];
const FAILED: [&str; 2] = ["I could not recap chat. Check the console.", "No pude resumir el chat. Revisa la consola."];

struct Calling {
    /// The id of the persona that it is written as, who will say it.
    by: String,
    /// Who wrote each message, in the order of their numbers.
    viewers: Vec<Senders>,
    /// What it was made from. If the call fails, the next recap covers it.
    before: (Window, Talk),
    /// What a moderator took away meanwhile.
    removed: Vec<Removed>,
    /// Messages that her answers in this recap were to.
    answered: Vec<Origin>,
    /// She was told to forget everything meanwhile.
    forget: bool,
    /// The `!digest` that asked.
    re: Re,
}

pub struct DigestNode {
    config: Digest,
    cast: Cast,
    /// `None` without an API key: nothing is ever sent.
    client: Option<Client>,
    window: Window,
    /// What the host says is on.
    now: String,
    recap: Caller<Result<Summary, String>, Calling>,
    made: u64,
    /// Nothing if she is not to remember.
    past: Option<Past>,
    talk: Talk,
    /// Whether viewers can read what the host says. If not, it goes in no recap.
    host_is_public: bool,
    /// Says why the day was not tidied, if it was not. Viewers see nothing of it but what it used.
    tidying: Caller<Result<(), Missed>, Tidying>,
    /// The file of today, as it was after it was last tidied or paid for in vain.
    tidied: String,
    /// What is not paid for again while the hub runs.
    given_up: Vec<Turn>,
    next_look: u64,
}

/// Where a note is from and whose messages are behind it, or nothing if it may not be kept. The model
/// says only which messages. Whoever wrote them decides the rest.
fn source(note: &Noted, viewers: &[Senders]) -> Option<(&'static str, Vec<Origin>)> {
    let numbers = || note.from.iter().filter_map(|n| usize::try_from(n.as_u64()?).ok());
    let of_chat: Vec<&(Origin, String)> = numbers().filter_map(|n| viewers.get(n.checked_sub(1)?)).flatten().collect();
    let Some((first, _)) = of_chat.first() else {
        return numbers().any(|n| n > MAX_MESSAGES).then_some(("host", vec![]));
    };
    // What one viewer says is about that viewer, or a lie that nobody else believes.
    let several = of_chat.iter().any(|(from, _)| from.user_id != first.user_id);
    several.then(|| (CHAT, of_chat.iter().map(|(from, _)| from.clone()).collect()))
}

impl DigestNode {
    pub fn new(config: Digest, cast: &Cast, client: Option<Client>, budget: Budget) -> Self {
        let watch = |titles| Watch::new(Work::Digest, &cast.deny, titles);
        Self {
            config,
            cast: cast.clone(),
            client,
            window: Window::default(),
            now: String::new(),
            recap: Caller::new(watch(true), &budget),
            made: 0,
            past: None,
            talk: Talk::default(),
            host_is_public: false,
            tidying: Caller::new(watch(false), &budget),
            tidied: String::new(),
            given_up: vec![],
            next_look: 0,
        }
    }

    /// Whether viewers may follow the calls: what the model is thinking about, and what it used.
    pub fn watched(mut self, on: bool) -> Self {
        self.recap.watch.on = on;
        self.tidying.watch.on = on;
        self
    }

    /// Keeps notes for later streams. They cover what the host says to her only if viewers can
    /// read that anyway, because she may repeat what she remembers.
    pub fn remembering(mut self, past: Option<Past>, host_is_public: bool) -> Self {
        self.past = past;
        self.host_is_public = host_is_public;
        self
    }

    /// Everything from before and this stream too, or one day.
    fn forget(&mut self, args: &str, re: Re, out: &mut Out) {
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
            if let Some(calling) = self.recap.about_mut() {
                calling.forget = true;
                calling.before = Default::default();
            }
        }
        self.reply(text, None, re, out);
    }

    /// Keeps what the host asked for, and says so.
    fn keep(&mut self, fact: &str, re: Re, out: &mut Out) {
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
        self.reply(text.map(String::from), None, re, out);
    }

    /// Answers a command in the language of whoever says it: English, or else Spanish. Nobody is the main one.
    fn reply(&mut self, [english, spanish]: [String; 2], by: Option<String>, re: Re, out: &mut Out) {
        if !re.host {
            return tracing::info!("to a rule or a program: {english}");
        }
        let text = match self.cast.get(by.as_deref()).language() {
            Language::English => english,
            Language::Spanish => spanish,
        };
        self.made += 1;
        let line_id = format!("digest-{}", self.made);
        let line = Offer { line_id, text, mood: Default::default(), about: None, persona: by };
        out.answer(re.n, persona::OFFER_DIGEST, json!(line));
    }

    /// Keeps what a recap found worth it. True if some of it is from chat.
    fn remember(&self, notes: &[Noted], viewers: &[Senders]) {
        let Some(past) = &self.past else { return };
        // A shorter name is also a word that anybody may use.
        let names: Vec<String> =
            viewers.iter().flatten().map(|(_, name)| name.clone()).filter(|name| name.chars().count() > 2).collect();
        for note in notes.iter().take(system::get().memory.recap_notes).filter(|note| !denied(&note.text, &names)) {
            if let Some((from, who)) = source(note, viewers) {
                past.add_from(from, &note.text, who);
            }
        }
    }

    /// Tidies a day of the memory that is over or full, one at a time.
    fn tidy(&mut self, now: u64, out: &mut Out) {
        if let Some((end, tidying)) = self.tidying.came(out) {
            // Nobody knows what one that broke off cost.
            self.end_tidying(end.unwrap_or_else(|why| Err(Missed::Never(why.into()))), tidying, now, out);
        }
        if self.tidying.is_busy() {
            return;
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
    fn start_tidying(&mut self, job: Job, asked: Option<Re>, out: &mut Out) -> Result<(), &'static str> {
        let (Some(past), Some(client)) = (self.past.clone(), self.client.clone()) else {
            return Err("no API key under [digest]");
        };
        let model = self.config.tidy_model;
        let set_aside = self.tidying.reserve(job.worst_case(model))?;
        self.tidying.start(set_aside, Tidying { turn: job.turn(), asked }, out, |teller| async move {
            past.tidy(&job, &client, model, &teller).await
        });
        Ok(())
    }

    /// `!tidy`: today, which goes on. When it is over it is tidied like any other day.
    fn tidy_now(&mut self, re: Re, out: &mut Out) {
        let Some(past) = &self.past else { return };
        let text = if self.tidying.is_busy() {
            ["I am tidying up already.", "Ya estoy ordenando."]
        } else if let Some(job) = past.so_far(&self.tidied) {
            let Err(why) = self.start_tidying(job, Some(re), out) else { return };
            tracing::warn!(%why, "`!tidy` did nothing");
            NOT_TIDIED
        } else {
            ["There is nothing new to tidy up.", "No hay nada nuevo que ordenar."]
        };
        self.reply(text.map(String::from), None, re, out);
    }

    fn end_tidying(&mut self, end: Result<(), Missed>, tidying: Tidying, now: u64, out: &mut Out) {
        let Tidying { turn, asked } = tidying;
        let (day, is_over) = turn;
        if let Some(past) = &self.past
            && !is_over
            && !matches!(end, Err(Missed::Later(_)))
        {
            self.tidied = read(&past.file(day));
        }
        let Some(re) = asked else {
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
        self.reply(text.map(String::from), None, re, out);
    }

    fn missed(&mut self, turn: Turn, missed: Missed, now: u64) {
        let (day, _) = turn;
        match missed {
            Missed::Later(why) => {
                let minutes = system::get().memory.retry_minutes;
                tracing::warn!(%why, "{day} was not tidied up. The next try is in {minutes} minutes");
                self.next_look = now.saturating_add(minutes * 60_000);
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

    /// The log says why, and so does whoever was asked, in few words.
    fn unavailable(&mut self, why: &str, says: [&str; 2], by: Option<String>, re: Re, out: &mut Out) {
        tracing::warn!(%why, "no digest");
        out.answer(re.n, digest::UNAVAILABLE, json!(Unavailable { why: why.into(), lasts: false }));
        self.reply(says.map(String::from), by, re, out);
    }

    /// `!digest`: what is in the window, or why not.
    fn start(&mut self, re: Re, out: &mut Out) {
        if self.recap.is_busy() {
            let by = self.recap.about().map(|calling| calling.by.clone());
            return self.reply(BUSY.map(String::from), by, re, out);
        }
        let by = self.config.who.turn();
        let Some(client) = self.client.clone() else {
            return self.unavailable("no API key under [digest]", NO_KEY, by, re, out);
        };
        // What the host said is worth a call only if a note may come of it.
        if self.window.is_empty() && !(self.past.is_some() && self.talk.has_host()) {
            return self.unavailable("chat has said nothing new", NOTHING_NEW, by, re, out);
        }
        let me = self.cast.get(by.as_deref());
        // What no call was made for is still there the next time.
        let (mut window, mut said) = (self.window.clone(), self.talk.clone());
        let (chat, viewers) = window.take();
        let (talk, answered) = said.take(&me.name);
        let past = self.past.as_ref().map(Past::block).unwrap_or_default();
        let (model, remember) = (self.config.model, self.past.is_some());
        let system = summarize::system(me, remember, !past.is_empty());
        let block = [on_now(&self.now), past, talk, chat].concat();
        let set_aside = match self.recap.reserve(request(model, remember, &system, &block).worst_case()) {
            Ok(set_aside) => set_aside,
            Err(why) => return self.unavailable(why, NO_MONEY, by, re, out),
        };
        let before = (std::mem::replace(&mut self.window, window), std::mem::replace(&mut self.talk, said));
        let calling = Calling { by: me.id.clone(), viewers, before, removed: vec![], answered, forget: false, re };
        let deny = self.cast.deny.clone();
        self.recap.start(set_aside, calling, out, |teller| async move {
            summarize(&client, request(model, remember, &system, &block), &deny, &teller).await
        });
    }

    fn finish(&mut self, out: &mut Out) {
        let Some((summary, calling)) = self.recap.came(out) else { return };
        let Calling { by, viewers, before, removed, answered, forget, re } = calling;
        let summary = match summary.unwrap_or_else(|why| Err(why.into())) {
            Ok(summary) => summary,
            Err(why) => {
                self.window.put_back(before.0);
                self.talk.put_back(before.1);
                return self.unavailable(&why, FAILED, Some(by), re, out);
            }
        };
        let gone = |from: &Origin| removed.iter().any(|r| r.covers(from));
        // Nobody can tell what in it came from the message that was removed.
        if !viewers.iter().flatten().any(|(from, _)| gone(from)) && !forget && !answered.iter().any(gone) {
            self.remember(&summary.notes, &viewers);
        }
        if viewers.is_empty() {
            return self.reply(WENT_OVER.map(String::from), Some(by), re, out);
        }
        self.made += 1;
        let ready = Ready { summary: summary.summary.clone(), covers: viewers.len() as u32 };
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
        out.answer(re.n, digest::READY, json!(ready));
        out.answer(re.n, persona::OFFER_DIGEST, line);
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
            host::DO_TALK,
            host::DO_FORGET,
            host::DO_REMEMBER,
            host::DO_TIDY,
            host::DO_DIGEST,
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
                let is_behind =
                    |calling: &Calling| calling.viewers.iter().flatten().any(|(from, _)| removed.covers(from));
                if self.recap.about().is_some_and(is_behind) {
                    self.recap.watch.hush(out);
                }
                if let Some(calling) = self.recap.about_mut() {
                    calling.before.0.forget(&removed);
                    calling.before.1.forget(&removed);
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
                && viewers >= system::get().memory.raid_viewers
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
        } else if let Some(Cmd { cmd, args, .. }) = Cmd::of(sig) {
            let re = Re { n: sig.n, host: sig.from == host::GATE };
            match cmd {
                Command::Talk if self.host_is_public && re.host => self.talk.host(&args, &self.cast.deny),
                Command::Forget => self.forget(&args, re, out),
                Command::Remember => self.keep(&args, re, out),
                Command::Tidy => self.tidy_now(re, out),
                Command::Digest => self.start(re, out),
                _ => {}
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.finish(out);
        self.tidy(now, out);
    }
}

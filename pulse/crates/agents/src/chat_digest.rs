use crate::ResponderNode;
use crate::{
    budget::Budget,
    claude::on_now,
    day::{CHAT, named},
    past::{Forget, Kept, Past},
    summarize::{Noted, Reply, request, summarize, system},
    tidy::Missed,
    watch::Watch,
    window::{MAX_MESSAGES, Talk, Window},
};
use anthropic::Client;
use chrono::NaiveDate;
use pulse_core::{Language, cast::Cast, config::Digest};
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_persona::chat_reader::denied;
use pulse_wire::{
    Signal,
    claude::{self, Work},
    digest::{self, Question, Ready, Unavailable},
    host::{self, Now},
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
    /// The end of a day that is being tidied, and why it was not.
    tidying: Option<(Turn, Receiver<Result<(), Missed>>)>,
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
        if let Some((turn, end)) = &self.tidying {
            let end = match end.try_recv() {
                Err(TryRecvError::Empty) => return,
                // Nobody knows what it cost.
                Err(TryRecvError::Disconnected) => Err(Missed::Never("the call broke off".into())),
                Ok(end) => end,
            };
            let turn = *turn;
            self.tidying = None;
            if let Err(why) = end {
                self.missed(turn, why, now);
            }
        }
        let (Some(past), Some(client)) = (self.past.clone(), self.client.clone()) else { return };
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
        let (budget, model) = (self.budget.clone(), self.config.tidy_model);
        let worst = job.worst_case(model);
        if !budget.reserve(worst) {
            return self.missed(job.turn(), Missed::Later("the spend cap is reached".into()), now);
        }
        let teller = self.tidy_watch.start(out);
        let (turn, (send, end)) = (job.turn(), channel());
        tokio::spawn(async move {
            let (tidied, cost) = past.tidy(&job, &client, model, &teller).await;
            budget.settle(worst, cost);
            // The node may be gone by now, and then nobody asks.
            let _ = send.send(tidied);
        });
        self.tidying = Some((turn, end));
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
        if !self.budget.reserve(worst) {
            return Self::unavailable("the spend cap is reached", re, out);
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
        tracing::info!(spent_usd = self.budget.spent_usd(), cap_usd = self.config.max_usd, "digest spend");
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
        let named = || sig.body["to"].as_str().map(String::from);
        if sig.topic == twitch::CHAT {
            if let Ok(chat) = serde_json::from_value::<Chat>(Value::clone(&sig.body)) {
                self.window.hear(&chat, &self.cast.deny);
            }
        } else if sig.topic == twitch::REMOVED {
            if let Ok(removed) = serde_json::from_value::<Removed>(Value::clone(&sig.body)) {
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
            if let Ok(now) = serde_json::from_value::<Now>(Value::clone(&sig.body)) {
                if !now.text.is_empty() {
                    self.happened("now", &format!("On stream: {}", now.text));
                }
                self.now = now.text;
            }
        } else if sig.topic == twitch::EVENT {
            if let Ok(Event { what: Happening::Raid { viewers, .. }, .. }) =
                serde_json::from_value(Value::clone(&sig.body))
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
                && let Ok(offer) = serde_json::from_value::<Offer>(Value::clone(&sig.body))
            {
                let name = &self.cast.get(offer.persona.as_deref()).name;
                self.talk.offered(offer, name);
            }
        } else if sig.topic == persona::SPEAK {
            if let Ok(speak) = serde_json::from_value::<Speak>(Value::clone(&sig.body)) {
                self.talk.spoken(&speak.line_id);
            }
        } else if sig.body["cmd"] == "talk" {
            if self.host_is_public {
                self.talk.host(sig.body["args"].as_str().unwrap_or_default(), &self.cast.deny);
            }
        } else if sig.body["cmd"] == "forget" {
            self.forget(sig.body["args"].as_str().unwrap_or_default(), named(), sig.n, out);
        } else if sig.body["cmd"] == "remember" {
            self.keep(sig.body["args"].as_str().unwrap_or_default(), named(), sig.n, out);
        } else if sig.body["cmd"] == "digest" {
            let now = steady_ms();
            if self.last_try.is_some_and(|at| now.saturating_sub(at) < MIN_GAP_MS) {
                return Self::unavailable("asked again too soon", Some(sig.n), out);
            }
            self.start(now, named(), Some(sig.n), out);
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

//! The personas put their heads together about something that happened, aloud, and it ends in an idea
//! or a question for the host. One call writes the whole huddle, which is said line by line while
//! nobody else talks. No timer starts one.

use crate::{
    budget::Budget,
    floor::Floor,
    huddle_script::{Basis, Cause, Huddle, Leaves, Line},
    known::Known,
    watch::Watch,
};
use anthropic::Client;
use pulse_core::{Language, cast::Cast, config};
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal,
    claude::{self, Work},
    digest::{self, Ready},
    host::{self, Cmd, Now},
    job,
    persona::{self, Done, Mood, Offer, Speak},
    twitch::{self, Origin, Removed},
    vote::{self, Open},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{
    sync::mpsc::{Receiver, TryRecvError, channel},
    time::Duration,
};

/// Others write their notes about it meanwhile.
const SETTLE_MS: u64 = 1_000;

/// The host's command, if there was one, and whom it named.
#[derive(Debug, Clone, Default)]
struct Asked {
    re: Option<u64>,
    by: Option<String>,
}

struct Calling {
    huddle: Receiver<Result<Huddle, String>>,
    basis: Basis,
    asked: Asked,
    /// The host does not want it any more, or a moderator took away what it is about.
    unwanted: bool,
}

/// A line of a huddle, and what it leaves if it is the last one.
type Spoken = (Line, Option<Leaves>);

pub struct HuddleNode {
    config: config::Huddle,
    cast: Cast,
    /// `None` without an API key: nothing is ever sent.
    client: Option<Client>,
    budget: Budget,
    known: Known,
    /// Whom an idea can be handed to.
    agents: Vec<String>,
    /// What the host says is on.
    now: String,
    /// What happened, and when to begin.
    wanted: Option<(Cause, u64)>,
    /// When the last one was written.
    last: Option<u64>,
    calling: Option<Calling>,
    floor: Floor<Spoken>,
    /// Whose messages the model saw for the huddle that is being said.
    behind: Option<Basis>,
    watch: Watch,
}

fn body<T: DeserializeOwned>(sig: &Signal) -> Option<T> {
    serde_json::from_value(Value::clone(&sig.body)).ok()
}

impl HuddleNode {
    pub fn new(config: config::Huddle, cast: &Cast, client: Option<Client>, budget: Budget) -> Self {
        Self {
            config,
            cast: cast.clone(),
            client,
            budget,
            known: Known::default(),
            agents: vec![],
            now: String::new(),
            wanted: None,
            last: None,
            calling: None,
            floor: Floor::default(),
            behind: None,
            // It is a surprise, so its titles are not shown.
            watch: Watch::new(Work::Huddle, &cast.deny, false),
        }
    }

    /// Whether viewers may see what the calls used.
    pub fn watched(mut self, on: bool) -> Self {
        self.watch.on = on;
        self
    }

    pub fn knowing(mut self, known: Known) -> Self {
        self.known = known;
        self
    }

    /// An idea can be handed to one of these.
    pub fn handing_to(mut self, agents: Vec<String>) -> Self {
        self.agents = agents;
        self
    }

    /// Something happened. If it is too soon for another huddle there is none about it, but its note
    /// stays for the next.
    fn happened(&mut self, cause: Cause, now: u64) {
        let gap = self.config.gap_minutes.saturating_mul(60_000);
        let soon = self.last.is_some_and(|at| now.saturating_sub(at) < gap);
        if self.client.is_some() && !soon && self.calling.is_none() && !self.floor.busy() {
            self.wanted = Some((cause, now + SETTLE_MS));
        }
    }

    fn begin(&mut self, cause: &Cause, asked: Asked, now: u64, out: &mut Out) {
        if self.calling.is_some() || self.floor.busy() {
            return tracing::info!("no huddle: there is one already");
        }
        if let Err(why) = self.write(cause, asked.clone(), now, out) {
            self.nothing(why, &asked, out);
        }
    }

    fn write(&mut self, cause: &Cause, asked: Asked, now: u64, out: &mut Out) -> Result<(), &'static str> {
        let client = self.client.clone().ok_or("no API key under [claude]")?;
        let basis = Basis::of(cause, &self.known, &self.now, &self.cast, &self.agents)?;
        let (model, cast, budget) = (self.config.model, self.cast.clone(), self.budget.clone());
        let worst = basis.worst_case(model, &cast);
        if !budget.reserve(worst) {
            return Err("the spend cap is reached");
        }
        self.last = Some(now);
        let (send, huddle) = channel();
        let (teller, asks) = (self.watch.start(out), basis.clone());
        tokio::spawn(async move {
            let (huddle, cost) = asks.huddle(&client, model, &cast, &teller).await;
            budget.settle(worst, cost);
            // The node may be gone by now, and then nobody wants it.
            let _ = send.send(huddle);
        });
        self.calling = Some(Calling { huddle, basis, asked, unwanted: false });
        Ok(())
    }

    /// Only the host is told that nothing came of it, and only when the host asked.
    fn nothing(&self, why: &str, asked: &Asked, out: &mut Out) {
        tracing::warn!(%why, "no huddle");
        let Some(re) = asked.re else { return };
        let me = self.cast.get(asked.by.as_deref());
        let text = match me.language() {
            Language::English => "Nothing comes to mind right now that is worth your time.",
            Language::Spanish => "Ahora no se nos ocurre nada que valga la pena.",
        };
        let line_id = format!("huddle-none-{re}");
        let offer =
            Offer { line_id, text: text.into(), persona: Some(me.id.clone()), mood: Mood::Neutral, about: None };
        out.answer(re, persona::OFFER_HUDDLE, json!(offer));
    }

    fn receive(&mut self, now: u64, out: &mut Out) {
        let Some(calling) = &self.calling else { return };
        let huddle = match calling.huddle.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("the call broke off".into()),
            Ok(huddle) => huddle,
        };
        let Some(Calling { basis, asked, unwanted, .. }) = self.calling.take() else { return };
        tracing::info!(spent_usd = self.budget.spent_usd(), cap_usd = self.config.max_usd, "huddle spend");
        match huddle {
            _ if unwanted => tracing::info!("no huddle: it was not wanted any more"),
            Err(why) => self.nothing(&why, &asked, out),
            Ok(Huddle { talk, end, leaves, .. }) => {
                let talk = talk.into_iter().map(|line| (line, None));
                self.floor.begin(talk.chain([(end, Some(leaves))]), now);
                self.behind = Some(basis);
            }
        }
    }

    /// Drops the huddle that is being made or said.
    fn drop(&mut self) {
        self.wanted = None;
        self.floor.end();
        if let Some(calling) = &mut self.calling {
            calling.unwanted = true;
        }
    }

    fn removed(&mut self, removed: &Removed) {
        let is_gone = |from: &Origin| removed.covers(from);
        let basis = self.calling.as_ref().map(|calling| &calling.basis);
        let said = self.behind.as_ref().filter(|_| self.floor.busy());
        // Nobody can tell what in it came from the message.
        if [basis, said].into_iter().flatten().any(|basis| basis.has(is_gone)) {
            self.drop();
        }
    }

    fn ordered(&mut self, cmd: Cmd, re: u64, now: u64, out: &mut Out) {
        self.floor.host_spoke(now);
        match cmd.cmd.as_str() {
            "shush" => self.drop(),
            "forget" if self.known.forgets_now(&cmd.args) => self.drop(),
            "huddle" => self.begin(&Cause::Host(cmd.args.trim().into()), Asked { re: Some(re), by: cmd.to }, now, out),
            _ => {}
        }
    }
}

impl Node for HuddleNode {
    const WHO: &str = "huddle";
    const MAY: Grant = Grant {
        say: &[persona::OFFER_HUDDLE, claude::DONE],
        hear: &[
            digest::READY,
            vote::OPEN,
            vote::RESULT,
            job::SESSION_DONE,
            job::SESSION_FAILED,
            job::TASK_DONE,
            job::TASK_FAILED,
            twitch::REMOVED,
            host::CMD,
            host::NOW,
            persona::SPEAK,
            persona::DONE,
        ],
        // That the host talks is enough. What it was is for others.
        peek: &[host::HEARD, host::HEARING],
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = steady_ms();
        match sig.topic.as_str() {
            host::HEARD | host::HEARING => self.floor.host_spoke(now),
            host::CMD => {
                if let Some(cmd) = body::<Cmd>(sig) {
                    self.ordered(cmd, sig.n, now, out);
                }
            }
            host::NOW => {
                if let Some(on) = body::<Now>(sig) {
                    self.now = on.text;
                }
            }
            digest::READY => {
                if let Some(ready) = body::<Ready>(sig).filter(|ready| ready.noted || !ready.questions.is_empty()) {
                    self.happened(Cause::Recap(ready.questions), now);
                }
            }
            vote::OPEN => {
                if let Some(open) = body::<Open>(sig) {
                    self.floor.vote_opened(now, open.for_ms);
                }
            }
            vote::RESULT => self.happened(Cause::Vote, now),
            twitch::REMOVED => {
                if let Some(removed) = body::<Removed>(sig) {
                    self.removed(&removed);
                }
            }
            persona::SPEAK => {
                if let Some(speak) = body::<Speak>(sig)
                    && let Some((_, Some(leaves))) = self.floor.speaking(&speak.line_id, now)
                    && let Some(past) = self.known.past()
                {
                    // Only what viewers and the host heard is remembered.
                    past.add_from(leaves.from, &leaves.note, leaves.who);
                }
            }
            persona::DONE => {
                if let Some(done) = body::<Done>(sig) {
                    self.floor.finished(&done.line_id, done.outcome, now);
                }
            }
            _ => self.happened(Cause::Job, now),
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.watch.pass_on(out);
        self.receive(now, out);
        if let Some((cause, _)) = self.wanted.take_if(|(_, at)| now >= *at) {
            self.begin(&cause, Asked::default(), now, out);
        }
        if let Some((line_id, (Line { who, text, mood }, _))) = self.floor.next(now) {
            out.say(persona::OFFER_HUDDLE, json!(Offer { line_id, text, persona: Some(who), mood, about: None }));
        }
    }
}

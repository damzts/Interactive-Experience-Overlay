//! Answers the host, and a viewer who speaks to a persona by name, as the one who was named. One message goes to
//! the model, with the last few and without any name, and what comes back is offered as a reply.

use crate::{
    budget::Budget,
    caller::Caller,
    claude::{Ask, Tool, ask, mood, moods, on_now, quoted, speaking_as},
    known::Known,
    memory::{Exchange, Memory},
    recall::Recalled,
    watch::Watch,
};
use anthropic::Client;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{
    cast::{Cast, Persona},
    config::{Model, Responder},
    prompts::{self, fill, join},
    rest::Rests,
    system,
    text::{denied, shortened},
};
use pulse_wire::{
    Signal,
    claude::{self, Work},
    host::{self, Cmd, Command, Now},
    persona::{self, Mood, Offer, Speak},
    responder::{self, Asked, Unavailable},
    twitch::{self, Chat, Origin, Removed},
};
use serde::Deserialize;
use serde_json::json;
use std::{
    collections::{BTreeMap, HashMap},
    time::Duration,
};

const MESSAGE_CHARS: usize = 150;
const HOST_CHARS: usize = 300;
/// The mouth takes lines up to this long, name included.
const LINE_CHARS: usize = 300;

/// The rules for an answer of at most so many letters. The model is told a little less, because it does not count well
/// and what is longer is cut.
fn rules(to_viewer: bool, letters: usize) -> String {
    let told = &prompts::get().answer;
    let (rules, length, under) = match (to_viewer, letters) {
        (true, ..=150) => (&told.viewer, &told.one_sentence, letters * 4 / 5),
        (true, _) => (&told.viewer, &told.three_sentences, letters * 4 / 5),
        (false, ..=99) => (&told.host, &told.one_sentence, letters * 14 / 15),
        (false, ..=150) => (&told.host, &told.two_sentences, letters * 14 / 15),
        (false, _) => (&told.host, &told.four_sentences, letters * 14 / 15),
    };
    fill(rules, &[("length", &fill(length, &[("letters", &under.to_string())]))])
}

#[derive(Deserialize)]
struct Answer {
    reply: String,
    #[serde(default, deserialize_with = "mood")]
    mood: Mood,
}

/// How long a reply may take, or one that looks something up first. A later one would answer something that the stream has
/// moved on from. `examples/reply_times.rs` measures it.
fn limit(model: Model, lookup: bool) -> Duration {
    Duration::from_secs(system::get().claude.answer_seconds(model, lookup))
}

fn request<'a>(config: &Responder, system: &'a str, data: &'a str, tool: Option<&'a Tool>) -> Ask<'a> {
    let schema = json!({
        "type": "object",
        "properties": {"reply": {"type": "string"}, "mood": moods()},
        "required": ["reply", "mood"],
        "additionalProperties": false,
    });
    let (limit, tool) = (limit(config.model, false), tool.map(|tool| (tool, limit(config.model, true))));
    Ask { model: config.model, system, data, schema, max_tokens: system::get().claude.answer_tokens, limit, tool }
}

/// Who else is on stream, ahead of the rules. Nothing for somebody who is alone.
fn beside(cast: &Cast, me: &Persona) -> String {
    let others: Vec<&str> = cast.personas().iter().filter(|p| p.id != me.id).map(|p| p.name.trim()).collect();
    if others.is_empty() {
        return String::new();
    }
    fill(&prompts::get().answer.others, &[("others", &others.join(", "))])
}

/// The line that answers the message `re`.
fn line_id(re: u64) -> String {
    format!("reply-{re}")
}

/// Who may be answered now.
struct Rest {
    gap_ms: u64,
    viewer_gap_ms: u64,
    last: Option<u64>,
    viewers: HashMap<String, u64>,
}

impl Rest {
    /// Says yes at most once per gap, and marks the viewer as answered.
    fn admit(&mut self, viewer: &str, now: u64) -> bool {
        let gap = self.viewer_gap_ms;
        self.viewers.retain(|_, at| now.saturating_sub(*at) < gap);
        let soon = self.last.is_some_and(|at| now.saturating_sub(at) < self.gap_ms);
        if soon || self.viewers.contains_key(viewer) {
            return false;
        }
        self.last = Some(now);
        self.viewers.insert(viewer.into(), now);
        true
    }

    /// The viewer got no answer, and it was not their fault.
    fn give_back(&mut self, viewer: &str) {
        self.viewers.remove(viewer);
    }
}

struct Viewer {
    from: Origin,
    display: String,
}

/// Words that a persona should answer.
struct Said {
    /// The id of the one they are for, or nobody for the main persona.
    to: Option<String>,
    text: String,
    /// The signal they came in.
    re: u64,
    /// Nobody for the host, who needs no name in the answer.
    viewer: Option<Viewer>,
}

struct Calling {
    to: Said,
    /// The message was removed, so the answer is not said.
    removed: bool,
}

/// One answer at a time, and what viewers may follow of it.
type Lane = Caller<Result<Answer, String>, Calling>;

/// What one persona answers you, and a rule or a program.
struct Talk {
    lane: Lane,
    /// What the host said while the last answer was being made.
    waiting: Option<Said>,
    /// The same of a rule or a program. The host goes first.
    asked: Option<Said>,
}

pub struct ResponderNode {
    config: Responder,
    cast: Cast,
    /// `None` without an API key: nothing is ever sent.
    client: Option<Client>,
    budget: Budget,
    rest: Rest,
    /// Whether whoever was named has talked enough for now.
    rests: Rests,
    /// By the id of the persona, as each answers the host beside the others. The host never waits for a viewer's answer.
    talks: BTreeMap<String, Talk>,
    viewers: Lane,
    memory: Memory,
    known: Known,
    /// What the host says is on.
    now: String,
    /// Whether to say which viewer's question she is working on.
    desk: bool,
}

impl ResponderNode {
    pub fn new(config: Responder, cast: &Cast, client: Option<Client>, budget: Budget) -> Self {
        let rest = Rest {
            gap_ms: config.gap_seconds.saturating_mul(1_000),
            viewer_gap_ms: config.viewer_gap_seconds.saturating_mul(1_000),
            last: None,
            viewers: HashMap::new(),
        };
        let lane = |work| Caller::new(Watch::new(work, &cast.deny, true), &budget);
        Self {
            config,
            cast: cast.clone(),
            client,
            rest,
            rests: Rests::new(cast),
            talks: cast
                .personas()
                .iter()
                .map(|one| (one.id.clone(), Talk { lane: lane(Work::Answer), waiting: None, asked: None }))
                .collect(),
            viewers: lane(Work::Reply),
            budget,
            memory: Memory::default(),
            known: Known::default(),
            now: String::new(),
            desk: false,
        }
    }

    /// Whether viewers may follow the calls: what the model is thinking about, and what it used.
    pub fn watched(mut self, on: bool) -> Self {
        self.talks.values_mut().for_each(|talk| talk.lane.watch.on = on);
        self.viewers.watch.on = on;
        self
    }

    /// Whether a viewer's question gets a window, which also shows what the model is thinking about.
    pub fn at_desk(mut self, on: bool) -> Self {
        self.desk = on;
        self.viewers.watch.on |= on;
        self
    }

    pub fn knowing(mut self, known: Known) -> Self {
        self.known = known;
        self
    }

    fn unavailable(why: String, re: u64, out: &mut Out) {
        tracing::warn!(%why, "no reply");
        out.answer(re, responder::UNAVAILABLE, json!(Unavailable { why, lasts: false }));
    }

    /// As [`Self::unavailable`], when the next one would fail too.
    fn broken(why: String, re: u64, out: &mut Out) {
        tracing::warn!(%why, "no reply");
        out.answer(re, responder::UNAVAILABLE, json!(Unavailable { why, lasts: true }));
    }

    /// A viewer who gets no answer. Only the log says so, because a raid could bring hundreds.
    fn ignored(why: &str, re: u64) {
        tracing::info!(message = re, why, "a viewer got no answer");
    }

    fn consider(&mut self, chat: &Chat, re: u64, now: u64, out: &mut Out) {
        if self.client.is_none() || chat.text.starts_with('!') {
            return;
        }
        let words = chat.words();
        let Some(to) = self.cast.named_in(&words).map(|persona| persona.id.clone()) else { return };
        if !self.rests.over(Some(&to), now) {
            return Self::ignored("whoever was named rests, see `rest_seconds`", re);
        }
        if self.viewers.is_busy() {
            return Self::ignored("she was thinking about another viewer's answer", re);
        }
        let text = match shortened(&words, &self.cast.deny, MESSAGE_CHARS) {
            Ok(text) => text,
            Err(why) => return Self::ignored(why, re),
        };
        if !self.rest.admit(&chat.user_id, now) {
            Self::ignored("it came too soon after another answer", re);
        } else {
            let viewer = Some(Viewer { from: chat.origin(), display: chat.display.clone() });
            self.call(Said { to: Some(to), text, re, viewer }, out);
        }
    }

    /// The host is never made to wait out the gap between calls, only the cap. `is_host` is false for a rule or a program.
    fn hear_host(&mut self, said: &str, to: Option<String>, (re, is_host): (u64, bool), out: &mut Out) {
        let text = match shortened(said, &self.cast.deny, HOST_CHARS) {
            Ok(text) => text,
            Err(why) => return Self::unavailable(why.into(), re, out),
        };
        if self.client.is_none() {
            return Self::broken("no API key under [claude]".into(), re, out);
        }
        let id = self.cast.get(to.as_deref()).id.clone();
        let said = Said { to, text, re, viewer: None };
        let Some(talk) = self.talks.get_mut(&id) else { return };
        if !talk.lane.is_busy() {
            self.call(said, out);
        } else if is_host {
            talk.waiting = Some(said);
        } else if let Some(old) = talk.asked.replace(said) {
            Self::unavailable("a newer one of a rule or a program took its place".into(), old.re, out);
        }
    }

    fn call(&mut self, to: Said, out: &mut Out) {
        let Some(client) = self.client.clone() else { return };
        let me = self.cast.get(to.to.as_deref());
        let rules = rules(to.viewer.is_some(), me.answer_letters);
        let (known, of_known) = self.known.told();
        let Recalled { block: recalled, rules: of_recalled, tool } = self.known.recall(&to.text);
        let (mut tool, may_look) = tool.unzip();
        let mut system = speaking_as(
            me,
            &join([&beside(&self.cast, me), &rules, &prompts::get().answer.private_life, &of_known, of_recalled]),
        );
        let memory = self.memory.block(to.viewer.as_ref().map(|v| v.from.user_id.as_str()), &me.name, steady_ms());
        let data = format!("{}{known}{recalled}{memory}<chat>{}</chat>", on_now(&self.now), quoted(to.text.as_str()));
        let mut worst = request(&self.config, &system, &data, None).worst_case();
        if let Some(may_look) = may_look {
            let looking = join([&system, may_look]);
            let both = request(&self.config, &looking, &data, tool.as_ref()).worst_case();
            // It may take a second call. With too little left for that and an answer at its side, she answers
            // from what she has.
            if self.budget.has_room(both + worst) {
                (system, worst) = (looking, both);
            } else {
                tool = None;
            }
        }
        let host = self.talks.get_mut(&me.id).map(|talk| &mut talk.lane).filter(|_| to.viewer.is_none());
        let lane = host.unwrap_or(&mut self.viewers);
        let set_aside = match lane.reserve(worst) {
            Ok(set_aside) => set_aside,
            Err(why) => return Self::broken(why.into(), to.re, out),
        };
        let (persona, thinks) = (me.id.clone(), line_id(to.re));
        out.answer(to.re, responder::THINKING, json!(responder::Thinking { line_id: thinks, persona }));
        if let Some(Viewer { from, display }) =
            to.viewer.as_ref().filter(|v| self.desk && !denied(&v.display, &self.cast.deny))
        {
            let (viewer, text, about) = (display.clone(), to.text.clone(), from.clone());
            out.answer(to.re, responder::ASKED, json!(Asked { line_id: line_id(to.re), viewer, text, about }));
        }
        let config = self.config.clone();
        lane.start(set_aside, Calling { to, removed: false }, out, |teller| async move {
            ask(&client, request(&config, &system, &data, tool.as_ref()), &teller).await
        });
    }

    /// Takes in the answers that are ready.
    fn collect(&mut self, out: &mut Out) {
        let lanes = self.talks.values_mut().map(|talk| &mut talk.lane).chain([&mut self.viewers]);
        let ready: Vec<_> = lanes.filter_map(|lane| lane.came(out)).collect();
        for (answer, calling) in ready {
            self.take_in(answer, calling, out);
        }
    }

    fn take_in(
        &mut self,
        answer: Result<Result<Answer, String>, &'static str>,
        Calling { to, removed }: Calling,
        out: &mut Out,
    ) {
        match answer.unwrap_or_else(|why| Err(why.into())) {
            _ if removed => Self::ignored("the message was removed", to.re),
            Ok(answer) => self.offer(&answer, to, out),
            Err(why) => {
                if let Some(viewer) = &to.viewer {
                    self.rest.give_back(&viewer.from.user_id);
                }
                Self::broken(why, to.re, out);
            }
        }
    }

    /// Offers what came back, if it is fit to say.
    fn offer(&mut self, answer: &Answer, to: Said, out: &mut Out) {
        let most = self.cast.get(to.to.as_deref()).answer_letters;
        let fit = shortened(&answer.reply, &self.cast.deny, most).and_then(|reply| {
            let line = match &to.viewer {
                Some(Viewer { display, .. }) => shortened(&format!("{display}, {reply}"), &self.cast.deny, LINE_CHARS)?,
                None => reply.clone(),
            };
            Ok((reply, line))
        });
        let (reply, text) = match fit {
            Ok(fit) => fit,
            Err(why) => return Self::unavailable(format!("the answer was not said: {why}"), to.re, out),
        };
        let line_id = line_id(to.re);
        let about = to.viewer.map(|v| v.from);
        let me = self.cast.get(to.to.as_deref());
        let said = Exchange { viewer: about.clone(), said: to.text, by: me.name.clone(), answer: reply };
        self.memory.offered(&line_id, said);
        let offer = Offer { line_id, text, persona: Some(me.id.clone()), mood: answer.mood, about };
        out.answer(to.re, persona::OFFER_REPLY, json!(offer));
    }
}

impl Node for ResponderNode {
    const WHO: &str = "responder";
    const MAY: Grant = Grant {
        say: &[
            persona::OFFER_REPLY,
            responder::THINKING,
            responder::ASKED,
            responder::UNAVAILABLE,
            claude::START,
            claude::THINKING,
            claude::DONE,
        ],
        hear: &[twitch::CHAT, twitch::REMOVED, host::DO_TALK, host::DO_FORGET, host::NOW, persona::SPEAK],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(Cmd { cmd, args, to }) = Cmd::of(sig) {
            match cmd {
                Command::Talk => self.hear_host(&args, to, (sig.n, sig.from == host::GATE), out),
                Command::Forget if self.known.remembers() && self.known.forgets_now(&args) => {
                    self.memory = Memory::default();
                }
                _ => {}
            }
        } else if sig.topic == twitch::REMOVED {
            if let Some(removed) = sig.read::<Removed>() {
                self.memory.forget(&removed);
                if let Some(Calling { to: Said { viewer: Some(viewer), re, .. }, removed: gone }) =
                    self.viewers.about_mut()
                    && removed.covers(&viewer.from)
                {
                    // Whoever shows that she works on it may have heard of the removal before that.
                    if !*gone {
                        let why = "it was removed".into();
                        out.answer(*re, responder::UNAVAILABLE, json!(Unavailable { why, lasts: false }));
                    }
                    *gone = true;
                    self.viewers.watch.hush(out);
                }
            }
        } else if sig.topic == host::NOW {
            if let Some(now) = sig.read::<Now>() {
                self.now = now.text;
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = sig.read::<Speak>() {
                self.rests.spoke(&speak, steady_ms());
                self.memory.spoken(&speak.line_id, steady_ms());
            }
        } else if let Some(chat) = sig.read::<Chat>() {
            self.consider(&chat, sig.n, steady_ms(), out);
        }
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        self.collect(out);
        let free = self.talks.values_mut().filter(|talk| !talk.lane.is_busy());
        let next: Vec<Said> = free.filter_map(|talk| talk.waiting.take().or_else(|| talk.asked.take())).collect();
        for said in next {
            self.call(said, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_are_spaced_and_one_viewer_cannot_hold_the_floor() {
        let mut rest = Rest { gap_ms: 30_000, viewer_gap_ms: 120_000, last: None, viewers: HashMap::new() };
        assert!(rest.admit("1", 0));
        assert!(!rest.admit("2", 29_999));
        assert!(rest.admit("2", 30_000));
        assert!(!rest.admit("1", 90_000));
        assert!(rest.admit("1", 120_000));
    }
}

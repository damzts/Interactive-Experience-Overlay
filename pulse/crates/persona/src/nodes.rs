//! The three nodes: each parses what it hears, asks its pure half, and says the result.

use crate::{
    chat_reader::ChatReader,
    host_gate,
    idle::Idle,
    mouth::{Act, HOST, Line, Mouth},
    phrasebook::Phrasebook,
    presenter,
};
use pulse_link::{Node, Out, now_ms};
use pulse_wire::{
    Signal, host,
    persona::{self, Done, Kind, Mood, Offer, Speak},
    twitch,
};
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};

fn body<T: serde::de::DeserializeOwned>(sig: &Signal) -> Option<T> {
    serde_json::from_value::<T>(Value::clone(&sig.body)).ok()
}

pub struct HostGate {
    host_id: Option<String>,
}

impl HostGate {
    pub fn new(host_id: Option<String>) -> Self {
        Self { host_id }
    }
}

impl Node for HostGate {
    fn who(&self) -> &'static str {
        "host-gate"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[twitch::CHAT]
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(cmd) = body(sig).and_then(|chat| host_gate::command(&chat, self.host_id.as_deref())) {
            out.say(host::CMD, json!(cmd));
        }
    }
}

pub struct MouthNode {
    mouth: Mouth,
}

impl MouthNode {
    pub fn new(persona: &str, deny: &[String]) -> Self {
        Self { mouth: Mouth::new(persona, deny) }
    }
}

fn say(acts: Vec<Act>, out: &mut Out) {
    for act in acts {
        match act {
            Act::Speak(speak) => out.say(persona::SPEAK, json!(speak)),
            Act::Done { done, spoke: Some(n) } => out.answer(n, persona::DONE, json!(done)),
            Act::Done { done, spoke: None } => out.say(persona::DONE, json!(done)),
        }
    }
}

impl Node for MouthNode {
    fn who(&self) -> &'static str {
        "mouth"
    }

    fn hears(&self) -> &'static [&'static str] {
        &["persona.offer.*", host::CMD, persona::SPEAK]
    }

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(kind) = Kind::from_offer_topic(&sig.topic) {
            if let Some(Offer { line_id, text, mood }) = body(sig) {
                let line = Line { id: line_id, text, kind, mood, source: sig.from.clone() };
                say(self.mouth.offer(line, now_ms()), out);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = body::<Speak>(sig) {
                self.mouth.committed(&speak.line_id, sig.n);
            }
        } else if let Some(cmd) = body::<host::Cmd>(sig) {
            match cmd.cmd.as_str() {
                "say" => {
                    let id = format!("say-{}", sig.n);
                    let line =
                        Line { id, text: cmd.args, kind: Kind::Attention, mood: Mood::Neutral, source: HOST.into() };
                    say(self.mouth.offer(line, now_ms()), out);
                }
                "shush" => say(self.mouth.shush(), out),
                _ => {}
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        say(self.mouth.tick(now), out);
    }
}

#[derive(Default)]
pub struct Presenter {
    showing: Option<String>,
    pictures: HashMap<Mood, String>,
}

impl Presenter {
    pub fn new(pictures: HashMap<Mood, String>) -> Self {
        Self { showing: None, pictures }
    }
}

impl Node for Presenter {
    fn who(&self) -> &'static str {
        "presenter"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[persona::SPEAK, persona::DONE]
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == persona::SPEAK {
            if let Some(speak) = body::<Speak>(sig) {
                for (topic, put) in presenter::show(&speak, &self.pictures) {
                    out.say(topic, put);
                }
                self.showing = Some(speak.line_id);
            }
        } else if let Some(done) = body::<Done>(sig) {
            for (topic, remove) in presenter::hide(&done, self.showing.as_deref()) {
                out.say(topic, remove);
            }
        }
    }
}

pub struct ChatReaderNode {
    reader: ChatReader,
    host_id: Option<String>,
    unasked: u64,
}

impl ChatReaderNode {
    pub fn new(every: u64, deny: &[String], host_id: Option<String>) -> Self {
        Self { reader: ChatReader::new(every, deny), host_id, unasked: 0 }
    }
}

fn offer(topic: &str, id: String, text: String, mood: Mood, out: &mut Out) {
    out.say(topic, json!(Offer { line_id: id, text, mood }));
}

impl Node for ChatReaderNode {
    fn who(&self) -> &'static str {
        "chat-reader"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[twitch::CHAT, host::CMD, persona::SPEAK, persona::DONE]
    }

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = now_ms();
        if sig.topic == twitch::CHAT {
            // The host's own chatter is not something to read back.
            if let Some(chat) = body::<twitch::Chat>(sig).filter(|c| !host_gate::is_host(c, self.host_id.as_deref())) {
                self.reader.hear(&chat, now);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = body::<Speak>(sig) {
                self.reader.speaking(&speak.line_id, now, speak.est_ms);
            }
        } else if sig.topic == persona::DONE {
            if let Some(done) = body::<Done>(sig) {
                self.reader.finished(&done.line_id, now);
            }
        } else if body::<host::Cmd>(sig).is_some_and(|c| c.cmd == "read")
            && let Some(text) = self.reader.read(now)
        {
            offer(persona::OFFER_READ, format!("read-{}", sig.n), text, Mood::Neutral, out);
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(text) = self.reader.due(now) {
            self.unasked += 1;
            offer(persona::OFFER_READ, format!("read-auto-{}", self.unasked), text, Mood::Neutral, out);
        }
    }
}

/// Offers a phrase when the persona has been quiet for a while.
pub struct IdleNode {
    idle: Idle,
    book: Phrasebook,
    said: u64,
}

impl IdleNode {
    pub fn new(gap_ms: u64, book: Phrasebook) -> Self {
        Self { idle: Idle::new(gap_ms), book, said: 0 }
    }
}

impl Node for IdleNode {
    fn who(&self) -> &'static str {
        "idle"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[persona::SPEAK, persona::DONE]
    }

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        if let Some(speak) = body::<Speak>(sig).filter(|_| sig.topic == persona::SPEAK) {
            self.idle.speaking(now_ms(), speak.est_ms);
        } else if body::<Done>(sig).is_some_and(|d| d.why.as_deref() == Some("shush")) {
            self.idle.cut(now_ms());
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if self.idle.due(now)
            && let Some(phrase) = self.book.pick(now)
        {
            self.said += 1;
            let id = format!("idle-{}", self.said);
            offer(persona::OFFER_THOUGHT, id, phrase.text, phrase.mood, out);
        }
    }
}

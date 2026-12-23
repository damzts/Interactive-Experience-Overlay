//! The nodes: each parses what it hears, asks its pure half, and says the result.

use crate::{
    chat_reader::ChatReader,
    host_gate::{self, Meant, Names, meant_for},
    idle::Idle,
    mouth::{Act, Line, Mouth},
    phrasebook::Phrasebook,
    presenter::{self, Pictures},
    thanks::Thanks,
    voice::{Clip, Synth},
};
use pulse_core::{
    cast::{Cast, Who},
    config::Events,
};
use pulse_link::{Grant, Node, Out, program::Answers, steady_ms};
use pulse_wire::{
    Signal, cue, host, part,
    persona::{self, Done, Kind, Mood, Offer, Outcome, Speak},
    responder, stage, twitch,
    world::{self, Ask, By},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, VecDeque},
    sync::{
        Arc,
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::Duration,
};

pub(crate) fn body<T: serde::de::DeserializeOwned>(sig: &Signal) -> Option<T> {
    serde_json::from_value::<T>(Value::clone(&sig.body)).ok()
}

pub struct HostGate {
    host_id: Option<String>,
    cast: Cast,
    /// Whether a line from an open mic must name somebody. If not, the main persona gets it.
    needs_name: bool,
    names: Names,
}

impl HostGate {
    pub fn new(host_id: Option<String>, cast: Cast, needs_name: bool) -> Self {
        Self { host_id, cast, needs_name, names: Names::default() }
    }

    /// What the host can name besides the personas.
    pub fn knowing(self, names: Names) -> Self {
        Self { names, ..self }
    }
}

impl Node for HostGate {
    const WHO: &str = "host-gate";
    const MAY: Grant = Grant { say: &[host::CMD, world::ASK], hear: &[twitch::CHAT, host::HEARD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let cmd = if sig.topic == host::HEARD {
            let heard = body::<host::Heard>(sig);
            heard.and_then(|h| host_gate::asked_in(&h, h.held || !self.needs_name, &self.cast, &self.names))
        } else {
            let typed = body(sig).and_then(|chat| host_gate::command(&chat, self.host_id.as_deref()));
            // `!talk Kaz, hi` is for Kaz, as it would be aloud.
            typed.map(|cmd| match meant_for(&cmd.args, true, &self.cast) {
                Some(Meant { to, text }) if cmd.cmd == "talk" => host::Cmd { args: text, to, ..cmd },
                _ => cmd,
            })
        };
        let Some(cmd) = cmd else { return };
        out.say(host::CMD, json!(cmd));
        if cmd.cmd == "effect" {
            match host_gate::effect(&cmd.args, &self.names.effects) {
                Some(effect) => out.say(world::ASK, json!(Ask { effect: effect.name.clone(), by: By::Host })),
                None => {
                    let names: Vec<_> = self.names.effects.iter().map(|effect| effect.name.as_str()).collect();
                    tracing::warn!("you cannot bring such an effect. Those you can: {}", names.join(", "));
                }
            }
        }
    }
}

/// How many commands of the host the mouth remembers, to know the lines that answer them.
const COMMANDS: usize = 64;

pub struct MouthNode {
    mouth: Mouth,
    /// The `n` of the last commands.
    commands: VecDeque<u64>,
    /// The end of a line that the mouth before this one left open, and the `n` of its `speak`.
    left: Option<(Done, u64)>,
}

impl MouthNode {
    /// `main` is the id of the persona who says what names nobody.
    pub fn new(main: &str, deny: &[String]) -> Self {
        Self { mouth: Mouth::new(main, deny), commands: VecDeque::new(), left: None }
    }

    /// Takes over from a mouth that stopped. A line that has no `done` in the log gets one, because
    /// the voice, the caption and the sources wait for it.
    pub fn after<'a>(mut self, log: impl Iterator<Item = &'a Signal>) -> Self {
        for sig in log {
            if sig.topic == host::CMD {
                self.commanded(sig.n);
            } else if sig.topic == persona::SPEAK {
                self.left = body::<Speak>(sig).map(|Speak { persona, line_id, .. }| {
                    let why = Some("restart".into());
                    (Done { persona, line_id, outcome: Outcome::Dropped, why }, sig.n)
                });
            } else if sig.topic == persona::DONE {
                self.left.take_if(|(open, _)| sig.body["line_id"] == open.line_id.as_str());
            }
        }
        self
    }

    fn commanded(&mut self, n: u64) {
        self.commands.push_back(n);
        if self.commands.len() > COMMANDS {
            self.commands.pop_front();
        }
    }
}

fn say(acts: Vec<Act>, out: &mut Out) {
    for act in acts {
        match act {
            Act::Speak(speak) => out.say(persona::SPEAK, json!(speak)),
            Act::Done { done, spoke } => {
                if let Some(why) = &done.why {
                    tracing::info!(line = %done.line_id, %why, "a line was dropped");
                }
                match spoke {
                    Some(n) => out.answer(n, persona::DONE, json!(done)),
                    None => out.say(persona::DONE, json!(done)),
                }
            }
        }
    }
}

impl Node for MouthNode {
    const WHO: &str = "mouth";
    const MAY: Grant = Grant {
        say: &[persona::SPEAK, persona::DONE],
        hear: &["persona.offer.*", host::CMD, persona::SPEAK, cue::AUDIO, twitch::REMOVED],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(kind) = Kind::from_offer_topic(&sig.topic) {
            if let Some(Offer { line_id, text, persona, mood, about }) = body(sig) {
                let asked = sig.re.is_some_and(|re| self.commands.contains(&re));
                let line = Line { id: line_id, text, kind, mood, source: sig.from.clone(), asked, persona, about };
                say(self.mouth.offer(line, steady_ms()), out);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = body::<Speak>(sig) {
                self.mouth.committed(&speak.line_id, sig.n);
            }
        } else if sig.topic == cue::AUDIO {
            if let Some(audio) = body::<cue::Audio>(sig) {
                self.mouth.voiced(&audio.line_id, steady_ms(), audio.duration_ms);
            }
        } else if sig.topic == twitch::REMOVED {
            if let Some(removed) = body(sig) {
                say(self.mouth.forget(&removed), out);
            }
        } else if let Some(cmd) = body::<host::Cmd>(sig) {
            self.commanded(sig.n);
            match cmd.cmd.as_str() {
                "say" => {
                    let id = format!("say-{}", sig.n);
                    let line = Line {
                        id,
                        text: cmd.args,
                        kind: Kind::Attention,
                        mood: Mood::Neutral,
                        source: sig.from.clone(),
                        asked: true,
                        persona: cmd.to,
                        about: None,
                    };
                    say(self.mouth.offer(line, steady_ms()), out);
                }
                "shush" => say(self.mouth.shush(), out),
                _ => {}
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some((done, speak)) = self.left.take() {
            out.answer(speak, persona::DONE, json!(done));
        }
        say(self.mouth.tick(now), out);
    }
}

/// The longest an answer may be made, and then wait for the mouth.
const THINKS_MS: u64 = 60_000;

/// Somebody who works on an answer.
struct Thought {
    line_id: String,
    persona: String,
    /// What it answers.
    re: Option<u64>,
    until: u64,
}

#[derive(Default)]
pub struct Presenter {
    thoughts: Vec<Thought>,
    /// The line on screen, and whose it is.
    showing: Option<(String, String)>,
    /// When the hub takes the current line down.
    until: u64,
    pictures: Pictures,
}

impl Presenter {
    pub fn new(pictures: Pictures) -> Self {
        Self { pictures, ..Self::default() }
    }

    fn speaks(&self, persona: &str, now: u64) -> bool {
        now < self.until && self.showing.as_ref().is_some_and(|(_, showing)| showing == persona)
    }

    /// Takes away the thoughts that are over, and whoever looked in only for them.
    fn over(&mut self, which: impl Fn(&Thought) -> bool, now: u64, out: &mut Out) {
        let ended: Vec<Thought> = self.thoughts.extract_if(.., |thought| which(thought)).collect();
        for Thought { persona, .. } in ended {
            if !self.speaks(&persona, now) && !self.thoughts.iter().any(|thought| thought.persona == persona) {
                let (topic, body) = presenter::look_away(&persona);
                out.say(topic, body);
            }
        }
    }

    /// Lets somebody look in who works on something and does not talk meanwhile.
    fn look_in(&self, persona: &str, now: u64, out: &mut Out) {
        let until =
            self.thoughts.iter().filter(|thought| thought.persona == persona).map(|thought| thought.until).max();
        if let Some(until) = until.filter(|until| now < *until && !self.speaks(persona, now)) {
            let (topic, body) = presenter::look_in(persona, &self.pictures, until - now);
            out.say(topic, body);
        }
    }
}

impl Node for Presenter {
    const WHO: &str = "presenter";
    const MAY: Grant = Grant {
        say: &[stage::PUT, stage::REMOVE],
        hear: &[responder::THINKING, responder::UNAVAILABLE, persona::SPEAK, persona::DONE, cue::AUDIO],
        ..Grant::NONE
    };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = steady_ms();
        if sig.topic == responder::THINKING {
            if let Some(responder::Thinking { line_id, persona }) = body(sig) {
                self.thoughts.retain(|thought| now < thought.until);
                let thought = Thought { line_id, persona: persona.clone(), re: sig.re, until: now + THINKS_MS };
                self.thoughts.push(thought);
                self.look_in(&persona, now, out);
            }
        } else if sig.topic == responder::UNAVAILABLE {
            self.over(|thought| thought.re == sig.re, now, out);
        } else if sig.topic == cue::AUDIO {
            // A clip that arrives after the line left the screen changes nothing.
            if let Some(audio) = body::<cue::Audio>(sig)
                && let Some((_, persona)) = self.showing.as_ref().filter(|(line_id, _)| *line_id == audio.line_id)
                && steady_ms() < self.until
            {
                self.until = steady_ms() + audio.duration_ms + 300;
                for (topic, put) in presenter::extend(persona, audio.duration_ms + 300) {
                    out.say(topic, put);
                }
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = body::<Speak>(sig) {
                self.thoughts.retain(|thought| thought.line_id != speak.line_id);
                for (topic, put) in presenter::show(&speak, &self.pictures) {
                    out.say(topic, put);
                }
                self.until = steady_ms() + speak.est_ms;
                self.showing = Some((speak.line_id, speak.persona));
            }
        } else if let Some(done) = body::<Done>(sig) {
            for (topic, remove) in presenter::hide(&done, self.showing.as_ref().map(|(line_id, _)| line_id.as_str())) {
                out.say(topic, remove);
            }
            self.showing.take_if(|(line_id, _)| *line_id == done.line_id);
            // It may have been dropped while it waited.
            self.over(|thought| thought.line_id == done.line_id, now, out);
            self.look_in(&done.persona, now, out);
        }
    }
}

pub struct ChatReaderNode {
    reader: ChatReader,
    host_id: Option<String>,
}

impl ChatReaderNode {
    pub fn new(every: u64, gap_ms: u64, viewer_gap_ms: u64, cast: &Cast, host_id: Option<String>) -> Self {
        Self { reader: ChatReader::new(every, gap_ms, viewer_gap_ms, cast), host_id }
    }

    pub fn by(mut self, who: Who) -> Self {
        self.reader.who = who;
        self
    }
}

impl Node for ChatReaderNode {
    const WHO: &str = "chat-reader";
    const MAY: Grant = Grant {
        say: &[persona::OFFER_READ],
        hear: &[twitch::CHAT, twitch::REMOVED, host::CMD, persona::SPEAK, persona::DONE],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = steady_ms();
        if sig.topic == twitch::CHAT {
            // The host's own chatter is not something to read back.
            if let Some(chat) = body::<twitch::Chat>(sig).filter(|c| !host_gate::is_host(c, self.host_id.as_deref())) {
                self.reader.hear(&chat, now);
            }
        } else if sig.topic == twitch::REMOVED {
            if let Some(removed) = body(sig) {
                self.reader.forget(&removed);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = body::<Speak>(sig) {
                self.reader.speaking(&speak.line_id, now, speak.est_ms);
            }
        } else if sig.topic == persona::DONE {
            if let Some(done) = body::<Done>(sig) {
                self.reader.finished(&done, now);
            }
        } else if let Some(cmd) = body::<host::Cmd>(sig).filter(|c| c.cmd == "read")
            && let Some(offer) = self.reader.read(cmd.to, now)
        {
            out.say(persona::OFFER_READ, json!(offer));
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(offer) = self.reader.due(now) {
            out.say(persona::OFFER_READ, json!(offer));
        }
    }
}

/// Offers a line of the phrasebook when it has been quiet for a while.
pub struct IdleNode {
    idle: Idle,
    book: Phrasebook,
    who: Who,
    said: u64,
    /// The last line that brings an effect, until it is said.
    brings: Option<(String, String)>,
}

impl IdleNode {
    pub fn new(gap_ms: u64, book: Phrasebook) -> Self {
        Self { idle: Idle::new(gap_ms), book, who: Who::default(), said: 0, brings: None }
    }

    pub fn by(mut self, who: Who) -> Self {
        self.who = who;
        self
    }
}

impl Node for IdleNode {
    const WHO: &str = "idle";
    const MAY: Grant =
        Grant { say: &[persona::OFFER_THOUGHT, world::ASK], hear: &[persona::SPEAK, persona::DONE], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if let Some(speak) = body::<Speak>(sig).filter(|_| sig.topic == persona::SPEAK) {
            if let Some((_, effect)) = self.brings.take_if(|(line_id, _)| *line_id == speak.line_id) {
                out.say(world::ASK, json!(Ask { effect, by: By::Persona }));
            }
            self.idle.speaking(steady_ms(), speak.est_ms);
        } else if body::<Done>(sig).is_some_and(|d| d.why.as_deref() == Some("shush")) {
            self.idle.cut(steady_ms());
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if self.idle.due(now)
            && let Some((persona, said)) = self.who.turn_with(|id| self.book.quiet(id, now))
        {
            self.said += 1;
            let line_id = format!("idle-{}", self.said);
            self.brings = said.effect.map(|effect| (line_id.clone(), effect));
            let offer = Offer { line_id, text: said.text, persona, mood: said.mood, about: None };
            out.say(persona::OFFER_THOUGHT, json!(offer));
        }
    }
}

/// Thanks people for subs, gifts, raids and follows. As `attention`, because the gaps of the other
/// kinds are shared with chat, and a line that meets one is lost.
pub struct ThanksNode {
    thanks: Thanks,
}

impl ThanksNode {
    pub fn new(events: Events, book: Phrasebook, deny: &[String]) -> Self {
        Self { thanks: Thanks::new(events, book, deny) }
    }
}

impl Node for ThanksNode {
    const WHO: &str = "thanks";
    const MAY: Grant = Grant { say: &[persona::OFFER_ATTENTION], hear: &[twitch::EVENT, persona::DONE], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        if sig.topic == twitch::EVENT {
            if let Some(event) = body(sig) {
                self.thanks.hear(&event, steady_ms());
            }
        } else if let Some(done) = body::<Done>(sig) {
            self.thanks.finished(&done.line_id);
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(offer) = self.thanks.due(now) {
            out.say(persona::OFFER_ATTENTION, json!(offer));
        }
    }
}

/// Speaks each line aloud. The program runs on its own thread, so a slow voice never
/// holds up the bus, and the caption is already on screen while it works.
pub struct VoiceNode {
    /// The id of the main persona, whose voice the ones without their own have.
    main: String,
    /// By the id of each persona that has its own.
    voices: HashMap<String, Synth>,
    making: Vec<Making>,
    /// Why the last line had no sound.
    down: Option<String>,
}

/// A line whose clip is being made.
struct Making {
    line_id: String,
    /// The `n` of its `speak`.
    speak: u64,
    said_at: u64,
    /// How the line ended. It may do so before its clip is there.
    ended: Option<Outcome>,
    answers: Arc<Answers>,
    ready: Receiver<Result<Clip, String>>,
}

impl VoiceNode {
    /// The servers that the voices ask are not its own, so they stay up when it does not.
    pub fn new(main: &str, voices: HashMap<String, Synth>) -> Self {
        Self { main: main.into(), voices, making: vec![], down: None }
    }
}

impl Node for VoiceNode {
    const WHO: &str = "voice";
    const MAY: Grant =
        Grant { say: &[cue::AUDIO, cue::STOP, part::STATUS], hear: &[persona::SPEAK, persona::DONE], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(30))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == persona::SPEAK {
            if let Some(speak) = body::<Speak>(sig)
                && let Some(synth) = self.voices.get(&speak.persona).or(self.voices.get(&self.main)).cloned()
            {
                let (send, ready) = channel();
                let answers = synth.answers.clone();
                std::thread::spawn(move || send.send(synth.clip(&speak.text)));
                let (line_id, speak, said_at) = (speak.line_id, sig.n, steady_ms());
                self.making.push(Making { line_id, speak, said_at, ended: None, answers, ready });
            }
        } else if let Some(done) = body::<Done>(sig) {
            // A line is over long before its program gives up on a server that hangs. So what comes of the
            // clip still counts, but it is too late to play.
            for made in self.making.iter_mut().filter(|made| made.line_id == done.line_id) {
                made.ended = Some(done.outcome);
            }
            if done.outcome == Outcome::Dropped {
                out.say(cue::STOP, json!(cue::Stop { line_id: done.line_id }));
            }
        }
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        let was = self.down.clone();
        self.making.retain(|Making { line_id, speak, said_at, ended, answers, ready }| match ready.try_recv() {
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => false,
            Ok(Err(_)) if *ended == Some(Outcome::Dropped) => false,
            Ok(Err(why)) => {
                answers.no_clip(*said_at);
                tracing::warn!(%why, "a line was not voiced");
                self.down = Some(why);
                false
            }
            Ok(Ok(Clip { file, ms: duration_ms, made })) => {
                if made {
                    answers.clip();
                }
                self.down = None;
                if ended.is_none() {
                    let audio = cue::Audio { line_id: line_id.clone(), url: format!("/cue/{file}"), duration_ms };
                    out.answer(*speak, cue::AUDIO, json!(audio));
                }
                false
            }
        });
        if self.down != was {
            out.say(part::STATUS, json!(part::Status { down: self.down.clone() }));
        }
    }
}

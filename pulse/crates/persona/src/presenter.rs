//! Who is on stage: whoever talks, with a caption, and before that whoever thinks about an answer.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal, cue,
    persona::{self, Done, Mood, Outcome, Speak},
    responder,
    stage::{self, CaptionProps, SpeakerProps},
};
use serde_json::{Value, json};
use std::collections::HashMap;

const CAPTION: &str = "caption";
const SPEAKER: &str = "speaker";

/// Each persona has a prop of its own, so that one can fade while the next one talks.
fn speaker_id(persona: &str) -> String {
    format!("{SPEAKER}-{persona}")
}

/// The pictures of each persona, by its id.
pub type Pictures = HashMap<String, HashMap<Mood, String>>;

/// The picture of a persona, or none for the page to draw its own.
fn speaker(persona: &str, mood: Mood, talking: bool, pictures: &Pictures) -> Value {
    let own = pictures.get(persona);
    let picture = own.and_then(|own| own.get(&mood).or_else(|| own.get(&Mood::Neutral)));
    let src = picture.map(|file| format!("/media/{file}"));
    let mut speaker = json!(SpeakerProps { mood, talking, src });
    if picture.is_none() {
        // The one of the line before may still be up, and a prop keeps what is not set again.
        speaker["src"] = Value::Null;
    }
    speaker
}

fn put_speaker(persona: &str, props: Value, ttl_ms: u64) -> (&'static str, Value) {
    (stage::PUT, json!({"id": speaker_id(persona), "kind": SPEAKER, "props": props, "ttl_ms": ttl_ms}))
}

fn look_in(persona: &str, pictures: &Pictures, ttl_ms: u64) -> (&'static str, Value) {
    put_speaker(persona, speaker(persona, Mood::Neutral, false, pictures), ttl_ms)
}

/// Returns the `stage.*` signals for a line. The hub's timer takes them down, so a
/// crashed persona leaves nothing stuck.
fn show(line: &Speak, pictures: &Pictures) -> [(&'static str, Value); 2] {
    let caption = CaptionProps::Persona { text: line.text.clone(), tone: line.kind };
    let caption = json!({"id": CAPTION, "kind": CAPTION, "props": caption, "ttl_ms": line.est_ms});
    let speaker = speaker(&line.persona, line.mood, true, pictures);
    [put_speaker(&line.persona, speaker, line.est_ms), (stage::PUT, caption)]
}

/// Takes the line down early, only if it was cut and is the one on screen.
fn hide(done: &Done, showing: Option<&str>) -> Vec<(&'static str, Value)> {
    if done.outcome != Outcome::Dropped || showing != Some(done.line_id.as_str()) {
        return vec![];
    }
    [CAPTION.into(), speaker_id(&done.persona)].map(|id| (stage::REMOVE, json!({"id": id}))).into()
}

fn look_away(persona: &str) -> (&'static str, Value) {
    (stage::REMOVE, json!({"id": speaker_id(persona)}))
}

/// A voiced line stays up as long as it is heard. Only the deadline changes.
fn extend(persona: &str, ms: u64) -> [(&'static str, Value); 2] {
    [(speaker_id(persona), SPEAKER), (CAPTION.into(), CAPTION)]
        .map(|(id, kind)| (stage::PUT, json!({"id": id, "kind": kind, "ttl_ms": ms})))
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
                let (topic, body) = look_away(&persona);
                out.say(topic, body);
            }
        }
    }

    /// Lets somebody look in who works on something and does not talk meanwhile.
    fn look_in(&self, persona: &str, now: u64, out: &mut Out) {
        let until =
            self.thoughts.iter().filter(|thought| thought.persona == persona).map(|thought| thought.until).max();
        if let Some(until) = until.filter(|until| now < *until && !self.speaks(persona, now)) {
            let (topic, body) = look_in(persona, &self.pictures, until - now);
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
            if let Some(responder::Thinking { line_id, persona }) = sig.read() {
                self.thoughts.retain(|thought| now < thought.until);
                let thought = Thought { line_id, persona: persona.clone(), re: sig.re, until: now + THINKS_MS };
                self.thoughts.push(thought);
                self.look_in(&persona, now, out);
            }
        } else if sig.topic == responder::UNAVAILABLE {
            self.over(|thought| thought.re == sig.re, now, out);
        } else if sig.topic == cue::AUDIO {
            // A clip that arrives after the line left the screen changes nothing.
            if let Some(audio) = sig.read::<cue::Audio>()
                && let Some((_, persona)) = self.showing.as_ref().filter(|(line_id, _)| *line_id == audio.line_id)
                && steady_ms() < self.until
            {
                self.until = steady_ms() + audio.duration_ms + 300;
                for (topic, put) in extend(persona, audio.duration_ms + 300) {
                    out.say(topic, put);
                }
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = sig.read::<Speak>() {
                self.thoughts.retain(|thought| thought.line_id != speak.line_id);
                for (topic, put) in show(&speak, &self.pictures) {
                    out.say(topic, put);
                }
                self.until = steady_ms() + speak.est_ms;
                self.showing = Some((speak.line_id, speak.persona));
            }
        } else if let Some(done) = sig.read::<Done>() {
            for (topic, remove) in hide(&done, self.showing.as_ref().map(|(line_id, _)| line_id.as_str())) {
                out.say(topic, remove);
            }
            self.showing.take_if(|(line_id, _)| *line_id == done.line_id);
            // It may have been dropped while it waited.
            self.over(|thought| thought.line_id == done.line_id, now, out);
            self.look_in(&done.persona, now, out);
        }
    }
}

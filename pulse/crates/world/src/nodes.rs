use crate::{
    ambiance::Ambiance,
    lens::{LIFE_MS, Lens},
};
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal,
    persona::{self, Done, Speak},
    stage::{self, Area, MoteProps},
    twitch,
    vote::{self, Choice, Outcome},
};
use serde_json::{Value, json};
use std::time::Duration;

fn mote(id: String, props: &MoteProps, ttl_ms: u64, out: &mut Out) {
    out.say(stage::PUT, json!({"id": id, "kind": "mote", "area": Area::World, "props": props, "ttl_ms": ttl_ms}));
}

pub struct AmbianceNode(Ambiance);

impl AmbianceNode {
    pub fn new(seed: u64) -> Self {
        Self(Ambiance::new(seed))
    }
}

impl Node for AmbianceNode {
    const WHO: &str = "ambiance";
    const MAY: Grant =
        Grant { say: &[stage::PUT], hear: &[persona::SPEAK, persona::DONE, vote::RESULT], peek: &[twitch::CHAT] };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        if sig.topic == twitch::CHAT {
            self.0.chat(steady_ms());
        } else if sig.topic == vote::RESULT {
            if let Ok(Outcome { won: Choice::Weather(weather), .. }) = serde_json::from_value(Value::clone(&sig.body)) {
                self.0.hold(weather, steady_ms());
            }
        } else if let Ok(speak) = serde_json::from_value::<Speak>(Value::clone(&sig.body))
            && sig.topic == persona::SPEAK
        {
            self.0.speaking(steady_ms(), speak.est_ms);
        } else if serde_json::from_value::<Done>(Value::clone(&sig.body)).is_ok() {
            self.0.quiet(steady_ms());
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(spawn) = self.0.tick(now) {
            mote(format!("amb-{}", spawn.slot), &spawn.props, spawn.ttl_ms, out);
        }
    }
}

#[derive(Default)]
pub struct LensNode(Lens);

impl Node for LensNode {
    const WHO: &str = "lens";
    const MAY: Grant = Grant { say: &[stage::PUT], peek: &[twitch::CHAT], ..Grant::NONE };

    fn on_signal(&mut self, _sig: &Signal, out: &mut Out) {
        if let Some((slot, props)) = self.0.seen(steady_ms()) {
            mote(format!("lens-{slot}"), &props, LIFE_MS, out);
        }
    }
}

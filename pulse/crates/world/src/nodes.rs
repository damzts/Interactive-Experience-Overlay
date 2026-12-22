use crate::{
    ambiance::Ambiance,
    lens::{LIFE_MS, Lens},
};
use pulse_link::{Node, Out, now_ms};
use pulse_wire::{
    Signal,
    persona::{self, Done, Speak},
    stage::{self, MoteProps},
    twitch,
};
use serde_json::{Value, json};
use std::time::Duration;

fn mote(id: String, props: &MoteProps, ttl_ms: u64, out: &mut Out) {
    // Below the default layer, so a mote never draws over anything being read.
    out.say(stage::PUT, json!({"id": id, "kind": "mote", "props": props, "z": -1, "ttl_ms": ttl_ms}));
}

pub struct AmbianceNode(Ambiance);

impl AmbianceNode {
    pub fn new(seed: u64) -> Self {
        Self(Ambiance::new(seed))
    }
}

impl Node for AmbianceNode {
    fn who(&self) -> &'static str {
        "ambiance"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[twitch::CHAT, persona::SPEAK, persona::DONE]
    }

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(100))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        if sig.topic == twitch::CHAT {
            self.0.chat(now_ms());
        } else if let Ok(speak) = serde_json::from_value::<Speak>(Value::clone(&sig.body))
            && sig.topic == persona::SPEAK
        {
            self.0.speaking(now_ms(), speak.est_ms);
        } else if serde_json::from_value::<Done>(Value::clone(&sig.body)).is_ok() {
            self.0.quiet(now_ms());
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
    fn who(&self) -> &'static str {
        "lens"
    }

    fn hears(&self) -> &'static [&'static str] {
        &[twitch::CHAT]
    }

    fn on_signal(&mut self, _sig: &Signal, out: &mut Out) {
        if let Some((slot, props)) = self.0.seen(now_ms()) {
            mote(format!("lens-{slot}"), &props, LIFE_MS, out);
        }
    }
}

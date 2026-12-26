//! Lets viewers bring an effect that the owner opened to them. All that leaves here is a name from the
//! list, and `world-keeper` decides whether it happens.

use crate::host_gate::wish;
use pulse_link::{Grant, Node, Out};
use pulse_settings::effects::Effect;
use pulse_wire::{
    Signal, twitch,
    world::{self, Ask, By},
};
use serde_json::json;

pub struct ViewerGate {
    host_id: Option<String>,
    effects: Vec<Effect>,
}

impl ViewerGate {
    /// `effects` are those open to viewers.
    pub fn new(host_id: Option<String>, effects: Vec<Effect>) -> Self {
        Self { host_id, effects }
    }
}

impl Node for ViewerGate {
    const WHO: &str = "viewer-gate";
    const MAY: Grant = Grant { say: &[world::ASK], hear: &[twitch::CHAT], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let Some(chat) = sig.read() else { return };
        if let Some(effect) = wish(&chat, self.host_id.as_deref(), &self.effects) {
            out.say(world::ASK, json!(Ask { effect: effect.name.clone(), by: By::Viewer, size: None }));
        }
    }
}

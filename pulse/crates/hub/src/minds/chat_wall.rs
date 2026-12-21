//! The simplest useful mind: float each Twitch chat message across the stage
//! for a few seconds. Also the reference for writing your own.

use crate::mind::{Mind, Out};
use pulse_wire::{Signal, stage, twitch};
use serde_json::json;

const LANES: u64 = 8;

#[derive(Default)]
pub struct ChatWall {
    lane: u64,
}

impl Mind for ChatWall {
    fn who(&self) -> &'static str {
        "chat-wall"
    }
    fn hears(&self) -> &'static [&'static str] {
        &[twitch::CHAT]
    }
    fn says(&self) -> &'static [&'static str] {
        &[stage::PUT]
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let Ok(chat) = serde_json::from_value::<twitch::Chat>(sig.body.clone()) else { return };
        self.lane = (self.lane + 1) % LANES;
        out.say(
            stage::PUT,
            json!({
                "id": format!("chat-{}", sig.n),
                "kind": "text",
                "props": {
                    "text": format!("{}: {}", chat.name, chat.text),
                    "color": chat.color.unwrap_or_else(|| "#ffffff".into()),
                    "x": 4,
                    "y": 8 + self.lane * 10,
                },
                "ttl_ms": 8000,
            }),
        );
    }
}

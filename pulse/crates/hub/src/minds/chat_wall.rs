//! The simplest useful node: float recent Twitch chat across the stage for a few
//! seconds. Also the reference for writing your own.

use pulse_link::{Grant, Node, Out};
use pulse_wire::{Signal, host, stage, twitch};
use serde_json::json;

/// Messages on screen at once. A newer one takes over the oldest lane.
const LANES: u64 = 8;
/// Longer messages are cut so they stay on screen.
const MAX_SHOWN: usize = 80;
const SHOWN_MS: u64 = 8_000;

#[derive(Default)]
pub struct ChatWall {
    said: u64,
}

impl Node for ChatWall {
    const WHO: &str = "chat-wall";
    const MAY: Grant = Grant { say: &[stage::PUT, stage::CLEAR], hear: &[twitch::CHAT, host::CMD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        // `!clear` from the host, typed or spoken. It removes only what the wall put up.
        if sig.topic == host::CMD {
            if sig.body["cmd"] == "clear" {
                out.say(stage::CLEAR, json!({}));
            }
            return;
        }
        let Ok(chat) = serde_json::from_value::<twitch::Chat>(sig.body.clone()) else { return };
        let lane = self.said % LANES;
        self.said += 1;
        let mut text = format!("{}: {}", chat.display, chat.text);
        if let Some((cut, _)) = text.char_indices().nth(MAX_SHOWN) {
            text.truncate(cut);
            text.push('…');
        }
        out.say(
            stage::PUT,
            json!({
                "id": format!("chat-{lane}"),
                "kind": "text",
                "props": {
                    "text": text,
                    "color": chat.color.unwrap_or_else(|| "#ffffff".into()),
                    "x": 4,
                    "y": 8 + lane * 10,
                },
                "ttl_ms": SHOWN_MS,
            }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn hear(wall: &mut ChatWall, text: &str) -> Value {
        let body = json!({"id":"m","room":"r","login":"v","user_id":"1","display":"V","text":text});
        let sig = Signal {
            n: 1,
            at: 0,
            topic: twitch::CHAT.into(),
            from: "twitch".into(),
            re: None,
            root: 1,
            depth: 0,
            body,
        };
        let mut out = Out::new(Some(1));
        wall.on_signal(&sig, &mut out);
        out.drain().remove(0).1
    }

    #[test]
    fn a_busy_chat_never_holds_more_than_its_lanes() {
        let mut wall = ChatWall::default();
        let ids: std::collections::BTreeSet<String> =
            (0..50).map(|_| hear(&mut wall, "hi")["id"].as_str().unwrap().into()).collect();
        assert_eq!(ids.len(), LANES as usize);
    }

    #[test]
    fn the_host_can_wipe_the_wall() {
        let mut out = Out::new(Some(1));
        let body = json!({"cmd":"clear","args":""});
        let sig = Signal {
            n: 1,
            at: 0,
            topic: host::CMD.into(),
            from: "host-gate".into(),
            re: None,
            root: 1,
            depth: 0,
            body,
        };
        ChatWall::default().on_signal(&sig, &mut out);
        assert_eq!(out.drain()[0].0, stage::CLEAR);
    }

    #[test]
    fn a_long_message_is_cut_on_a_character() {
        let put = hear(&mut ChatWall::default(), &"é".repeat(500));
        let shown = put["props"]["text"].as_str().unwrap();
        assert_eq!((shown.chars().count(), shown.ends_with('…')), (MAX_SHOWN + 1, true));
    }
}

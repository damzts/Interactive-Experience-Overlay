//! The simplest useful node: show recent Twitch chat for a few seconds. Also the reference for writing your own.

use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal, host,
    stage::{self, Area},
    twitch,
};
use serde_json::json;

/// Messages on screen at once. A newer one takes the oldest down.
const LINES: u64 = 8;
/// Longer messages are cut so they stay on screen.
const MAX_SHOWN: usize = 80;
const SHOWN_MS: u64 = 8_000;

#[derive(Default)]
pub struct ChatWall {
    said: u64,
}

impl Node for ChatWall {
    const WHO: &str = "chat-wall";
    const MAY: Grant =
        Grant { say: &[stage::PUT, stage::REMOVE, stage::CLEAR], hear: &[twitch::CHAT, host::CMD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        // `!clear` from the host, typed or spoken. It removes only what the wall put up.
        if sig.topic == host::CMD {
            if sig.body["cmd"] == "clear" {
                out.say(stage::CLEAR, json!({}));
            }
            return;
        }
        let Ok(chat) = serde_json::from_value::<twitch::Chat>(sig.body.clone()) else { return };
        let mut text = format!("{}: {}", chat.display, chat.text);
        if let Some((cut, _)) = text.char_indices().nth(MAX_SHOWN) {
            text.truncate(cut);
            text.push('…');
        }
        out.say(
            stage::PUT,
            json!({
                "id": format!("chat-{}", self.said),
                "kind": "text",
                "area": Area::Chat,
                "props": {
                    "text": text,
                    "color": chat.color.unwrap_or_else(|| "#ffffff".into()),
                },
                "ttl_ms": SHOWN_MS,
            }),
        );
        // A new id for each message, because a reused one would keep its old place in the column.
        if let Some(oldest) = self.said.checked_sub(LINES) {
            out.say(stage::REMOVE, json!({"id": format!("chat-{oldest}")}));
        }
        self.said += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    fn hear(wall: &mut ChatWall, text: &str) -> Vec<(String, Value)> {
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
        out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect()
    }

    #[test]
    fn a_busy_chat_never_holds_more_than_its_lines_and_drops_the_oldest() {
        let (mut wall, mut up) = (ChatWall::default(), vec![]);
        for _ in 0..50 {
            for (topic, body) in hear(&mut wall, "hi") {
                let id = body["id"].as_str().unwrap().to_string();
                if topic == stage::PUT { up.push(id) } else { assert_eq!(up.remove(0), id) }
            }
            assert!(up.len() <= LINES as usize);
        }
        assert_eq!((up[0].as_str(), up.len()), ("chat-42", LINES as usize));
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
        let (_, put) = hear(&mut ChatWall::default(), &"é".repeat(500)).remove(0);
        let shown = put["props"]["text"].as_str().unwrap();
        assert_eq!((shown.chars().count(), shown.ends_with('…')), (MAX_SHOWN + 1, true));
    }
}

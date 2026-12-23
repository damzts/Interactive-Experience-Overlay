//! What is on, as the host tells it: `!now Elden Ring`. The agents hear it, so that she can
//! talk about it without being told twice.

use crate::{chat_reader::clean, nodes::body};
use pulse_core::{Language, cast::Cast};
use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Now},
    persona::{self, Offer},
};
use serde_json::json;

const MAX_CHARS: usize = 100;

pub struct NowNode {
    cast: Cast,
}

impl NowNode {
    pub fn new(cast: &Cast) -> Self {
        Self { cast: cast.clone() }
    }
}

impl Node for NowNode {
    const WHO: &str = "now";
    const MAY: Grant = Grant { say: &[host::NOW, persona::OFFER_ATTENTION], hear: &[host::CMD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let Some(cmd) = body::<Cmd>(sig).filter(|c| c.cmd == "now") else { return };
        let told = if cmd.args.is_empty() { Some(String::new()) } else { clean(&cmd.args, &self.cast.deny, MAX_CHARS) };
        let on = told.as_ref().map(|on| on.trim_end_matches('.'));
        let text = match (self.cast.get(cmd.to.as_deref()).language(), on) {
            (Language::English, None) => "I can't use that one, so nothing changed.".into(),
            (Language::English, Some("")) => "Okay, nothing is on now.".into(),
            (Language::English, Some(on)) => format!("Got it, now it's {on}."),
            (Language::Spanish, None) => "No puedo decir eso, así que nada cambia.".into(),
            (Language::Spanish, Some("")) => "Vale, ahora no hay nada.".into(),
            (Language::Spanish, Some(on)) => format!("Entendido, ahora toca {on}."),
        };
        if let Some(text) = told {
            out.say(host::NOW, json!(Now { text }));
        }
        let line_id = format!("now-{}", sig.n);
        out.say(
            persona::OFFER_ATTENTION,
            json!(Offer { line_id, text, mood: Default::default(), about: None, persona: cmd.to }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrasebook::tests::cast;

    #[test]
    fn whoever_is_told_answers_in_their_own_language() {
        let mut node = NowNode::new(&cast(&[("kaz", &[]), ("ene", &["Spanish"])]));
        let mut answer = |args: &str, to: &str| {
            let (topic, body) = (host::CMD.into(), json!({"cmd": "now", "args": args, "to": to}));
            let mut out = Out::new(None);
            let sig = Signal { n: 1, at: 0, topic, from: "x".into(), re: None, root: 1, depth: 0, body };
            node.on_signal(&sig, &mut out);
            out.drain().pop().unwrap().1["text"].clone()
        };
        assert_eq!(answer("Elden Ring.", "kaz"), "Got it, now it's Elden Ring.");
        assert_eq!(answer("Elden Ring.", "ene"), "Entendido, ahora toca Elden Ring.");
        assert_eq!(answer("", "ene"), "Vale, ahora no hay nada.");
        assert_eq!(answer("https://x.example", "ene"), "No puedo decir eso, así que nada cambia.");
    }
}

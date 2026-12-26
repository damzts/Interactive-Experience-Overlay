//! Keeps what is on, as the host tells it: `!now Elden Ring`. The agents hear it, so that she can
//! talk about it without being told twice, and it is a fact on stage for as long as it is true.

use pulse_link::{Grant, Node, Out};
use pulse_settings::{Language, cast::Cast, text::clean};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Now},
    persona::{self, Offer},
    stage::{self, NowProps},
};
use serde_json::json;

const MAX_CHARS: usize = 100;
const ID: &str = "now";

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
    const MAY: Grant = Grant {
        say: &[host::NOW, persona::OFFER_ATTENTION, stage::PUT, stage::REMOVE],
        hear: &[host::DO_NOW],
        ..Grant::NONE
    };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let Some(cmd) = Cmd::of(sig) else { return };
        let told = if cmd.args.is_empty() { Some(String::new()) } else { clean(&cmd.args, &self.cast.deny, MAX_CHARS) };
        let on = told.as_ref().map(|on| on.trim_end_matches('.'));
        let text = match (self.cast.main().language(), on) {
            (Language::English, None) => "I can't use that one, so nothing changed.".into(),
            (Language::English, Some("")) => "Okay, nothing is on now.".into(),
            (Language::English, Some(on)) => format!("Got it, now it's {on}."),
            (Language::Spanish, None) => "No puedo decir eso, así que nada cambia.".into(),
            (Language::Spanish, Some("")) => "Vale, ahora no hay nada.".into(),
            (Language::Spanish, Some(on)) => format!("Entendido, ahora toca {on}."),
        };
        match on {
            None => {}
            Some("") => out.say(stage::REMOVE, json!({ "id": ID })),
            Some(on) => {
                let props = NowProps { text: on.into(), since: sig.at };
                out.say(stage::PUT, json!({"id": ID, "kind": "now", "props": props}));
            }
        }
        if let Some(text) = told {
            out.say(host::NOW, json!(Now { text }));
        }
        if sig.from != host::GATE {
            return;
        }
        let line_id = format!("now-{}", sig.n);
        out.say(
            persona::OFFER_ATTENTION,
            json!(Offer { line_id, text, mood: Default::default(), about: None, persona: None }),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrasebook::tests::cast;

    #[test]
    fn the_main_one_answers_in_its_own_language() {
        let (kaz, ene) = (("kaz", &[][..]), ("ene", &["Spanish"][..]));
        let answer = |args: &str, main: &str| {
            let mut node = NowNode::new(&cast(&if main == "kaz" { [kaz, ene] } else { [ene, kaz] }));
            let (topic, body) = (host::DO_NOW.into(), json!({"args": args}));
            let mut out = Out::new(None);
            let sig = Signal { n: 1, at: 0, topic, from: host::GATE.into(), re: None, root: 1, depth: 0, body };
            node.on_signal(&sig, &mut out);
            out.drain().pop().unwrap().1["text"].clone()
        };
        assert_eq!(answer("Elden Ring.", "kaz"), "Got it, now it's Elden Ring.");
        assert_eq!(answer("Elden Ring.", "ene"), "Entendido, ahora toca Elden Ring.");
        assert_eq!(answer("", "ene"), "Vale, ahora no hay nada.");
        assert_eq!(answer("https://x.example", "ene"), "No puedo decir eso, así que nada cambia.");
    }

    #[test]
    fn a_rule_that_says_what_is_on_gets_no_answer() {
        let (topic, body, mut out) = (host::DO_NOW.into(), json!({"args": "Elden Ring"}), Out::new(None));
        let sig = Signal { n: 1, at: 0, topic, from: "rules".into(), re: None, root: 1, depth: 0, body };
        NowNode::new(&cast(&[("ene", &[])])).on_signal(&sig, &mut out);
        assert_eq!(out.drain().iter().map(|(topic, ..)| topic.as_str()).collect::<Vec<_>>(), [stage::PUT, host::NOW]);
    }

    #[test]
    fn what_is_on_is_on_stage_until_the_host_says_that_nothing_is() {
        let mut node = NowNode::new(&cast(&[("ene", &[])]));
        let mut staged = |args: &str, at: u64| {
            let (topic, body) = (host::DO_NOW.into(), json!({"args": args}));
            let mut out = Out::new(None);
            node.on_signal(
                &Signal { n: 1, at, topic, from: host::GATE.into(), re: None, root: 1, depth: 0, body },
                &mut out,
            );
            out.drain()
                .into_iter()
                .find(|(topic, ..)| topic.starts_with("stage."))
                .map(|(topic, body, _)| (topic, body))
        };
        let put = |text: &str, since: u64| {
            Some((stage::PUT.to_string(), json!({"id": "now", "kind": "now", "props": {"text": text, "since": since}})))
        };
        assert_eq!(staged("Elden Ring.", 1_000), put("Elden Ring", 1_000));
        assert_eq!(staged("https://x.example", 2_000), None, "unfit text changes nothing");
        assert_eq!(staged("Hollow Knight", 3_000), put("Hollow Knight", 3_000));
        assert_eq!(staged("", 4_000), Some((stage::REMOVE.to_string(), json!({"id": "now"}))));
    }
}

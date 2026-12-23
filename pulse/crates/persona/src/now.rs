//! What is on, as the host tells it: `!now Elden Ring`. The agents hear it, so that she can
//! talk about it without being told twice.

use crate::{chat_reader::clean, nodes::body};
use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Now},
    persona::{self, Offer},
};
use serde_json::json;

const MAX_CHARS: usize = 100;

pub struct NowNode {
    deny: Vec<String>,
}

impl NowNode {
    pub fn new(deny: &[String]) -> Self {
        Self { deny: deny.to_vec() }
    }
}

impl Node for NowNode {
    const WHO: &str = "now";
    const MAY: Grant = Grant { say: &[host::NOW, persona::OFFER_ATTENTION], hear: &[host::CMD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let Some(cmd) = body::<Cmd>(sig).filter(|c| c.cmd == "now") else { return };
        let told = if cmd.args.is_empty() { Some(String::new()) } else { clean(&cmd.args, &self.deny, MAX_CHARS) };
        let text = match &told {
            None => "I can't use that one, so nothing changed.".into(),
            Some(on) if on.is_empty() => "Okay, nothing is on now.".into(),
            Some(on) => format!("Got it, now it's {}.", on.trim_end_matches('.')),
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

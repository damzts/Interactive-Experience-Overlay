//! Shows viewers what Claude does for the stream: a card for each call that thinks, and a
//! quiet one that adds up what was used. Speaking and drawing answers stays with others.

use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal,
    claude::{self, Done, Start, Thinking, Work},
    stage::{self, Area, CardProps, CardTone},
};
use serde_json::{Value, json};

/// Renewed by each title, so a card whose end was lost leaves by itself.
const THINKING_MS: u64 = 120_000;
/// Under a session or a task, which stays longer.
const THINKING_Z: i32 = 1;
/// Under everything else on the board.
const USAGE_Z: i32 = 2;

/// What was used since the hub started.
#[derive(Debug, Default)]
struct Usage {
    calls: u64,
    tokens: u64,
    thinking: u64,
    usd: f64,
}

impl Usage {
    fn add(&mut self, done: &Done) {
        self.calls += 1;
        self.tokens = self.tokens.saturating_add(done.input_tokens).saturating_add(done.output_tokens);
        self.thinking = self.thinking.saturating_add(done.thinking_tokens);
        self.usd += done.usd.max(0.0);
    }

    fn line(&self) -> String {
        let mut line = format!("{} call{}", self.calls, if self.calls == 1 { "" } else { "s" });
        line += &format!(" · {} tokens", short(self.tokens));
        if self.thinking > 0 {
            line += &format!(" ({} thinking)", short(self.thinking));
        }
        if let Some(money) = money(self.usd) {
            line += &format!(" · {money}");
        }
        line
    }
}

/// `950`, `12.4k`, `1.2M`. Cut and never rounded up, so there is no `1000k`.
fn short(n: u64) -> String {
    let (unit, letter) = match n {
        0..1_000 => return n.to_string(),
        1_000..1_000_000 => (1_000, 'k'),
        _ => (1_000_000, 'M'),
    };
    match n % unit * 10 / unit {
        0 => format!("{}{letter}", n / unit),
        tenth => format!("{}.{tenth}{letter}", n / unit),
    }
}

/// Nothing for nothing, because `$0.00` would say that a call was free.
fn money(usd: f64) -> Option<String> {
    match usd {
        _ if usd <= 0.0 => None,
        _ if usd < 0.01 => Some("under $0.01".into()),
        _ => Some(format!("about ${usd:.2}")),
    }
}

/// The card of a kind of work: its id, and its title and note for viewers.
fn thinker(work: Work) -> Option<(&'static str, &'static str, &'static str)> {
    match work {
        Work::Reply => Some(("thinking-reply", "reply", "Claude is answering")),
        Work::Answer => Some(("thinking-answer", "reply", "Claude is answering")),
        Work::Digest => Some(("thinking-digest", "recap", "Claude sums up chat")),
        // A session has a card of its own, and a scene comes as a surprise.
        Work::Session | Work::Banter => None,
    }
}

#[derive(Default)]
pub struct Backstage {
    used: Usage,
    /// A viewer's question has a window, so it needs no card as well.
    desk: bool,
}

impl Backstage {
    pub fn beside_desk(mut self, on: bool) -> Self {
        self.desk = on;
        self
    }

    fn think(&self, work: Work, text: &str, out: &mut Out) {
        if self.desk && work == Work::Reply {
            return;
        }
        let Some((id, title, note)) = thinker(work) else { return };
        let props = CardProps { title: title.into(), text: text.into(), note: note.into(), ..CardProps::default() };
        out.say(stage::PUT, card(id, props, THINKING_Z, Some(THINKING_MS)));
    }

    fn done(&mut self, done: &Done, out: &mut Out) {
        if let Some((id, ..)) = thinker(done.work) {
            out.say(stage::REMOVE, json!({"id": id}));
        }
        self.used.add(done);
        let props = CardProps {
            title: "Claude so far".into(),
            text: self.used.line(),
            tone: CardTone::Done,
            ..CardProps::default()
        };
        out.say(stage::PUT, card("usage", props, USAGE_Z, None));
    }
}

fn card(id: &str, props: CardProps, z: i32, ttl_ms: Option<u64>) -> Value {
    json!({"id": id, "kind": "card", "area": Area::Board, "props": props, "z": z, "ttl_ms": ttl_ms})
}

impl Node for Backstage {
    const WHO: &str = "backstage";
    const MAY: Grant = Grant {
        say: &[stage::PUT, stage::REMOVE],
        hear: &[claude::START, claude::THINKING, claude::DONE],
        ..Grant::NONE
    };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let body = sig.body.clone();
        match sig.topic.as_str() {
            claude::START => {
                let Ok(Start { work }) = serde_json::from_value(body) else { return };
                self.think(work, "thinking", out);
            }
            claude::THINKING => {
                let Ok(Thinking { work, title }) = serde_json::from_value(body) else { return };
                self.think(work, &title, out);
            }
            claude::DONE => {
                let Ok(done) = serde_json::from_value(body) else { return };
                self.done(&done, out);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hear(node: &mut Backstage, topic: &str, body: Value) -> Vec<(String, Value)> {
        let (topic, from) = (topic.into(), "responder".into());
        let sig = Signal { n: 1, at: 0, topic, from, re: None, root: 1, depth: 0, body };
        let mut out = Out::new(Some(1));
        node.on_signal(&sig, &mut out);
        out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect()
    }

    fn done(work: &str, tokens: [u64; 3], usd: f64) -> Value {
        let [input, output, thinking] = tokens;
        json!({"work": work, "model": "m", "input_tokens": input, "output_tokens": output,
            "thinking_tokens": thinking, "usd": usd})
    }

    /// The usage line after one more end.
    fn line(node: &mut Backstage, body: Value) -> String {
        let (topic, put) = hear(node, claude::DONE, body).pop().unwrap();
        assert_eq!((topic.as_str(), &put["id"]), (stage::PUT, &json!("usage")));
        put["props"]["text"].as_str().unwrap().into()
    }

    #[test]
    fn a_call_has_a_card_from_its_start_to_its_end() {
        let mut node = Backstage::default();
        let up = hear(&mut node, claude::START, json!({"work": "reply"}));
        assert_eq!(up.len(), 1);
        let (topic, put) = &up[0];
        assert_eq!((topic.as_str(), &put["id"]), (stage::PUT, &json!("thinking-reply")));
        assert_eq!((&put["kind"], &put["area"], &put["ttl_ms"]), (&json!("card"), &json!("board"), &json!(120_000)));
        assert_eq!(put["props"]["text"], "thinking");

        let (_, put) = hear(&mut node, claude::THINKING, json!({"work": "reply", "title": "Weighing it"})).remove(0);
        assert_eq!((&put["id"], &put["ttl_ms"]), (&json!("thinking-reply"), &json!(120_000)), "the time is renewed");
        assert_eq!((&put["props"]["text"], &put["props"]["title"]), (&json!("Weighing it"), &json!("reply")));

        let end = hear(&mut node, claude::DONE, done("reply", [1, 1, 0], 0.0));
        assert_eq!(end[0], (stage::REMOVE.into(), json!({"id": "thinking-reply"})));
    }

    #[test]
    fn two_kinds_at_once_have_a_card_each() {
        let mut node = Backstage::default();
        let ids =
            ["reply", "digest"].map(|work| hear(&mut node, claude::START, json!({"work": work}))[0].1["id"].clone());
        assert_eq!(ids, ["thinking-reply", "thinking-digest"]);
        let end = hear(&mut node, claude::DONE, done("digest", [1, 1, 0], 0.0));
        let removed: Vec<_> = end.iter().filter(|(topic, _)| topic == stage::REMOVE).map(|(_, b)| &b["id"]).collect();
        assert_eq!(removed, ["thinking-digest"]);
    }

    #[test]
    fn beside_a_desk_a_viewers_question_has_no_card_and_still_counts() {
        let mut node = Backstage::default().beside_desk(true);
        assert!(hear(&mut node, claude::START, json!({"work": "reply"})).is_empty());
        assert!(hear(&mut node, claude::THINKING, json!({"work": "reply", "title": "x"})).is_empty());
        assert_eq!(hear(&mut node, claude::START, json!({"work": "answer"})).len(), 1, "the host's has no window");
        assert_eq!(line(&mut node, done("reply", [1, 1, 0], 0.0)), "1 call · 2 tokens");
    }

    #[test]
    fn a_session_has_no_thinking_card_but_counts() {
        let mut node = Backstage::default();
        assert!(hear(&mut node, claude::START, json!({"work": "session"})).is_empty());
        assert!(hear(&mut node, claude::THINKING, json!({"work": "session", "title": "x"})).is_empty());
        let end = hear(&mut node, claude::DONE, done("session", [1, 1, 0], 1.0));
        assert_eq!((end.len(), &end[0].1["id"]), (1, &json!("usage")));
    }

    #[test]
    fn usage_adds_up_and_stays_under_the_other_cards() {
        let mut node = Backstage::default();
        assert_eq!(line(&mut node, done("reply", [400, 100, 0], 0.004)), "1 call · 500 tokens · under $0.01");
        assert_eq!(
            line(&mut node, done("digest", [11_000, 900, 640], 0.022)),
            "2 calls · 12.4k tokens (640 thinking) · about $0.03"
        );
        assert_eq!(
            line(&mut node, done("session", [1_200_000, 0, 2_000], 2.5)),
            "3 calls · 1.2M tokens (2.6k thinking) · about $2.53"
        );
        let (_, usage) = hear(&mut node, claude::DONE, done("session", [0; 3], 0.0)).remove(0);
        let (_, thinking) = hear(&mut node, claude::START, json!({"work": "reply"})).remove(0);
        assert!(usage["z"].as_i64() > thinking["z"].as_i64());
        assert_eq!(usage["ttl_ms"], Value::Null, "it has no deadline");
    }

    #[test]
    fn numbers_are_short_and_money_is_never_shown_as_free() {
        let shown = [0, 999, 1_000, 12_449, 999_999, 1_000_000, 1_250_000].map(short);
        assert_eq!(shown, ["0", "999", "1k", "12.4k", "999.9k", "1M", "1.2M"]);
        let shown = [0.0, 0.0001, 0.0099, 0.01, 0.034, 12.0].map(|usd| money(usd).unwrap_or_default());
        assert_eq!(shown, ["", "under $0.01", "under $0.01", "about $0.01", "about $0.03", "about $12.00"]);
    }

    #[test]
    fn a_malformed_body_changes_nothing() {
        let mut node = Backstage::default();
        for topic in [claude::START, claude::THINKING, claude::DONE] {
            for body in [Value::Null, json!({}), json!({"work": "nap"}), json!({"work": 3, "title": []})] {
                assert!(hear(&mut node, topic, body.clone()).is_empty(), "{topic} {body}");
            }
        }
        assert!(hear(&mut node, claude::DONE, json!({"work": "reply", "usd": 1.0})).is_empty());
        assert!(line(&mut node, done("reply", [1, 1, 0], -5.0)).starts_with("1 call · 2 tokens"));
    }
}

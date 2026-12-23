//! Shows viewers what Claude does for the stream: a light for as long as it works, a card for each
//! call that thinks, and a meter that adds up what was used. Speaking and drawing answers stays
//! with others.

use pulse_core::Language;
use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal,
    claude::{self, Done, Start, Thinking, Work},
    stage::{self, Area, CardProps, CardTone, LampProps, MeterProps},
};
use serde_json::json;

/// Renewed by each title, so a card or a light whose end was lost leaves by itself.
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

    fn line(&self, language: Language) -> String {
        let (one, more, thinking) = match language {
            Language::English => ("call", "calls", "thinking"),
            Language::Spanish => ("llamada", "llamadas", "pensando"),
        };
        let mut line = format!("{} {}", self.calls, if self.calls == 1 { one } else { more });
        line += &format!(" · {} tokens", short(self.tokens));
        if self.thinking > 0 {
            line += &format!(" ({} {thinking})", short(self.thinking));
        }
        if let Some(money) = money(language, self.usd) {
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
fn money(language: Language, usd: f64) -> Option<String> {
    let (under, about) = match language {
        Language::English => ("under", "about"),
        Language::Spanish => ("menos de", "unos"),
    };
    match usd {
        _ if usd <= 0.0 => None,
        _ if usd < 0.01 => Some(format!("{under} $0.01")),
        _ => Some(format!("{about} ${usd:.2}")),
    }
}

/// The same in a few letters, for the dial.
fn cost(usd: f64) -> String {
    match usd {
        _ if usd <= 0.0 => String::new(),
        _ if usd < 0.01 => "<$0.01".into(),
        _ => format!("~${usd:.2}"),
    }
}

/// The light of a kind of work. Each has its own, so that one goes out while another is on.
fn lamp(work: Work) -> String {
    format!("lamp-{}", json!(work).as_str().unwrap_or_default())
}

/// The card of a kind of work: its id, and its title and note for viewers.
fn thinker(language: Language, work: Work) -> Option<(&'static str, &'static str, &'static str)> {
    let (reply, answering, recap, sums_up) = match language {
        Language::English => ("reply", "Claude is answering", "recap", "Claude sums up chat"),
        Language::Spanish => ("respuesta", "Claude está respondiendo", "resumen", "Claude resume el chat"),
    };
    match work {
        Work::Reply => Some(("thinking-reply", reply, answering)),
        Work::Answer => Some(("thinking-answer", reply, answering)),
        Work::Digest => Some(("thinking-digest", recap, sums_up)),
        // A session has a card of its own, and a huddle comes as a surprise.
        Work::Session | Work::Huddle => None,
    }
}

#[derive(Default)]
pub struct Backstage {
    used: Usage,
    language: Language,
    /// A viewer's question has a window, so it needs no card as well.
    desk: bool,
}

impl Backstage {
    /// `language` is that of the main persona.
    pub fn new(language: Language) -> Self {
        Self { language, ..Self::default() }
    }

    pub fn beside_desk(mut self, on: bool) -> Self {
        self.desk = on;
        self
    }

    fn think(&self, work: Work, text: &str, out: &mut Out) {
        let light = LampProps { on: "lamp".into() };
        out.say(
            stage::PUT,
            json!({"id": lamp(work), "kind": "lamp", "area": Area::Sky, "props": light, "z": 1, "ttl_ms": THINKING_MS}),
        );
        if self.desk && work == Work::Reply {
            return;
        }
        let Some((id, title, note)) = thinker(self.language, work) else { return };
        let props = CardProps { title: title.into(), text: text.into(), note: note.into(), ..CardProps::default() };
        out.say(
            stage::PUT,
            json!({"id": id, "kind": "card", "area": Area::Board, "props": props, "z": THINKING_Z, "ttl_ms": THINKING_MS}),
        );
    }

    fn done(&mut self, done: &Done, out: &mut Out) {
        out.say(stage::REMOVE, json!({"id": lamp(done.work)}));
        if let Some((id, ..)) = thinker(self.language, done.work) {
            out.say(stage::REMOVE, json!({"id": id}));
        }
        self.used.add(done);
        let title = match self.language {
            Language::English => "Claude so far",
            Language::Spanish => "Claude hasta ahora",
        };
        let card = CardProps {
            title: title.into(),
            text: self.used.line(self.language),
            tone: CardTone::Done,
            ..CardProps::default()
        };
        let (cost, tokens) = (cost(self.used.usd), format!("{} tokens", short(self.used.tokens)));
        let props = MeterProps { on: "dial".into(), usd: self.used.usd, cost, tokens, card };
        out.say(
            stage::PUT,
            json!({"id": "usage", "kind": "meter", "area": Area::Board, "props": props, "z": USAGE_Z, "ttl_ms": null}),
        );
    }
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
                let text = match self.language {
                    Language::English => "thinking",
                    Language::Spanish => "pensando",
                };
                self.think(work, text, out);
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
    use serde_json::Value;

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

    /// The kinds of what was put on the stage.
    fn shown(said: Vec<(String, Value)>) -> Vec<String> {
        said.iter().filter_map(|(_, body)| Some(body["kind"].as_str()?.to_string())).collect()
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
        assert_eq!(up.len(), 2);
        assert_eq!((&up[0].1["id"], &up[0].1["ttl_ms"]), (&json!("lamp-reply"), &json!(120_000)));
        let (topic, put) = &up[1];
        assert_eq!((topic.as_str(), &put["id"]), (stage::PUT, &json!("thinking-reply")));
        assert_eq!((&put["kind"], &put["area"], &put["ttl_ms"]), (&json!("card"), &json!("board"), &json!(120_000)));
        assert_eq!(put["props"]["text"], "thinking");

        let (_, put) = hear(&mut node, claude::THINKING, json!({"work": "reply", "title": "Weighing it"})).remove(1);
        assert_eq!((&put["id"], &put["ttl_ms"]), (&json!("thinking-reply"), &json!(120_000)), "the time is renewed");
        assert_eq!((&put["props"]["text"], &put["props"]["title"]), (&json!("Weighing it"), &json!("reply")));

        let end = hear(&mut node, claude::DONE, done("reply", [1, 1, 0], 0.0));
        assert_eq!(end[0], (stage::REMOVE.into(), json!({"id": "lamp-reply"})));
        assert_eq!(end[1], (stage::REMOVE.into(), json!({"id": "thinking-reply"})));
    }

    #[test]
    fn its_cards_are_in_the_language_of_the_main_persona() {
        let mut node = Backstage::new(Language::Spanish);
        let (_, put) = hear(&mut node, claude::START, json!({"work": "reply"})).remove(1);
        let CardProps { title, text, note, .. } = serde_json::from_value(put["props"].clone()).unwrap();
        assert_eq!([title, text, note], ["respuesta", "pensando", "Claude está respondiendo"]);
        assert_eq!(line(&mut node, done("reply", [1, 1, 0], 0.004)), "1 llamada · 2 tokens · menos de $0.01");
        let usage = "2 llamadas · 4 tokens (1 pensando) · unos $1.00";
        assert_eq!(line(&mut node, done("reply", [1, 1, 1], 1.0)), usage);
    }

    #[test]
    fn two_kinds_at_once_have_a_card_each() {
        let mut node = Backstage::default();
        let ids =
            ["reply", "digest"].map(|work| hear(&mut node, claude::START, json!({"work": work}))[1].1["id"].clone());
        assert_eq!(ids, ["thinking-reply", "thinking-digest"]);
        let end = hear(&mut node, claude::DONE, done("digest", [1, 1, 0], 0.0));
        let removed: Vec<_> = end.iter().filter(|(topic, _)| topic == stage::REMOVE).map(|(_, b)| &b["id"]).collect();
        assert_eq!(removed, ["lamp-digest", "thinking-digest"], "and the light of the other stays");
    }

    #[test]
    fn beside_a_desk_a_viewers_question_has_no_card_and_still_counts() {
        let mut node = Backstage::default().beside_desk(true);
        assert_eq!(shown(hear(&mut node, claude::START, json!({"work": "reply"}))), ["lamp"]);
        assert_eq!(shown(hear(&mut node, claude::THINKING, json!({"work": "reply", "title": "x"}))), ["lamp"]);
        let answer = shown(hear(&mut node, claude::START, json!({"work": "answer"})));
        assert_eq!(answer, ["lamp", "card"], "the host's has no window");
        assert_eq!(line(&mut node, done("reply", [1, 1, 0], 0.0)), "1 call · 2 tokens");
    }

    #[test]
    fn a_session_has_no_thinking_card_but_counts() {
        let mut node = Backstage::default();
        assert_eq!(shown(hear(&mut node, claude::START, json!({"work": "session"}))), ["lamp"]);
        assert_eq!(shown(hear(&mut node, claude::THINKING, json!({"work": "session", "title": "x"}))), ["lamp"]);
        let end = hear(&mut node, claude::DONE, done("session", [1, 1, 0], 1.0));
        assert_eq!(shown(end), ["meter"]);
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
        let (_, usage) = hear(&mut node, claude::DONE, done("session", [0; 3], 0.0)).remove(1);
        let dial = ["on", "cost", "tokens"].map(|key| usage["props"][key].clone());
        assert_eq!(dial, ["dial", "~$2.53", "1.2M tokens"]);
        let (_, thinking) = hear(&mut node, claude::START, json!({"work": "reply"})).remove(1);
        assert!(usage["z"].as_i64() > thinking["z"].as_i64());
        assert_eq!(usage["ttl_ms"], Value::Null, "it has no deadline");
    }

    #[test]
    fn numbers_are_short_and_money_is_never_shown_as_free() {
        let shown = [0, 999, 1_000, 12_449, 999_999, 1_000_000, 1_250_000].map(short);
        assert_eq!(shown, ["0", "999", "1k", "12.4k", "999.9k", "1M", "1.2M"]);
        let shown =
            [0.0, 0.0001, 0.0099, 0.01, 0.034, 12.0].map(|usd| money(Language::English, usd).unwrap_or_default());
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

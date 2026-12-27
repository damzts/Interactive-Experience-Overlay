//! Tells viewers what Claude does for the stream: that it works and on what, and what was used so far. Speaking and drawing answers stays
//! with others.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::Language;
use pulse_wire::{
    Signal,
    claude::{self, Done, Start, Thinking, Work},
    stage::{self, UsageProps, WorkProps},
};
use serde_json::json;
use std::collections::HashMap;

/// Renewed by each title, so that work whose end was lost leaves by itself.
const THINKING_MS: u64 = 120_000;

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

    fn calls(&self, language: Language) -> String {
        let (one, more) = match language {
            Language::English => ("call", "calls"),
            Language::Spanish => ("llamada", "llamadas"),
        };
        format!("{} {} · {} tokens", self.calls, if self.calls == 1 { one } else { more }, short(self.tokens))
    }

    /// What the call that ended last cost. The first one is all there is, so nothing more is told of it.
    fn last(&self, language: Language, usd: f64) -> String {
        let last = match language {
            Language::English => "the last one",
            Language::Spanish => "la última",
        };
        match cost(usd) {
            money if self.calls > 1 && !money.is_empty() => format!("{last} {money}"),
            _ => String::new(),
        }
    }

    fn line(&self, language: Language) -> String {
        let thinking = match language {
            Language::English => "thinking",
            Language::Spanish => "pensando",
        };
        let mut line = self.calls(language);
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

/// The same in a few letters.
fn cost(usd: f64) -> String {
    match usd {
        _ if usd <= 0.0 => String::new(),
        _ if usd < 0.01 => "<$0.01".into(),
        _ => format!("~${usd:.2}"),
    }
}

/// Each kind of work has its own, so that one ends while another goes on.
fn id(work: Work) -> String {
    format!("work-{}", json!(work).as_str().unwrap_or_default())
}

/// What viewers learn of a kind of work: its title and its note.
fn thinker(language: Language, work: Work) -> Option<(&'static str, &'static str)> {
    let (reply, answering, recap, sums_up) = match language {
        Language::English => ("reply", "Claude is answering", "recap", "Claude sums up chat"),
        Language::Spanish => ("respuesta", "Claude está respondiendo", "resumen", "Claude resume el chat"),
    };
    match work {
        Work::Reply | Work::Answer => Some((reply, answering)),
        Work::Digest => Some((recap, sums_up)),
        // It tells of itself.
        Work::Session => None,
    }
}

#[derive(Default)]
pub struct Backstage {
    used: Usage,
    language: Language,
    /// `desk` shows a viewer's question, so nothing more is told of it here.
    desk: bool,
    /// When each call that runs began, because several personas may answer at once.
    running: HashMap<Work, Vec<u64>>,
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
        let told = thinker(self.language, work).filter(|_| !(self.desk && work == Work::Reply));
        let [title, text, note] = told.map_or([""; 3], |(title, note)| [title, text, note]).map(String::from);
        let props = WorkProps { work, title, text, note };
        out.say(stage::PUT, json!({"id": id(work), "kind": "work", "props": props, "ttl_ms": THINKING_MS}));
    }

    /// Whether no other call of this kind goes on. One whose end was lost counts no longer than it is shown.
    fn is_last(&mut self, work: Work, now: u64) -> bool {
        let running = self.running.entry(work).or_default();
        running.retain(|began| now.saturating_sub(*began) < THINKING_MS);
        if !running.is_empty() {
            running.remove(0);
        }
        running.is_empty()
    }

    fn done(&mut self, done: &Done, out: &mut Out) {
        if self.is_last(done.work, steady_ms()) {
            out.say(stage::REMOVE, json!({"id": id(done.work)}));
        }
        self.used.add(done);
        let title = match self.language {
            Language::English => "Claude so far",
            Language::Spanish => "Claude hasta ahora",
        };
        let (cost, tokens) = (cost(self.used.usd), format!("{} tokens", short(self.used.tokens)));
        let (calls, last) = (self.used.calls(self.language), self.used.last(self.language, done.usd));
        let text = self.used.line(self.language);
        let (usd, count) = (self.used.usd, self.used.calls);
        let props = UsageProps { usd, cost, tokens, title: title.into(), count, calls, last, text };
        out.say(stage::PUT, json!({"id": "usage", "kind": "usage", "props": props, "ttl_ms": null}));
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
        match sig.topic.as_str() {
            claude::START => {
                let Some(Start { work }) = sig.read() else { return };
                self.running.entry(work).or_default().push(steady_ms());
                let text = match self.language {
                    Language::English => "thinking",
                    Language::Spanish => "pensando",
                };
                self.think(work, text, out);
            }
            claude::THINKING => {
                let Some(Thinking { work, title }) = sig.read() else { return };
                self.think(work, &title, out);
            }
            claude::DONE => {
                let Some(done) = sig.read() else { return };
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

    /// What viewers learn of one kind of work after this.
    fn told(node: &mut Backstage, topic: &str, body: Value) -> [String; 3] {
        let [(topic, put)] = <[_; 1]>::try_from(hear(node, topic, body)).unwrap();
        assert_eq!((topic.as_str(), &put["kind"], &put["ttl_ms"]), (stage::PUT, &json!("work"), &json!(120_000)));
        let WorkProps { title, text, note, .. } = serde_json::from_value(put["props"].clone()).unwrap();
        [title, text, note]
    }

    /// The usage line after one more end.
    fn line(node: &mut Backstage, body: Value) -> String {
        let (topic, put) = hear(node, claude::DONE, body).pop().unwrap();
        assert_eq!((topic.as_str(), &put["id"]), (stage::PUT, &json!("usage")));
        put["props"]["text"].as_str().unwrap().into()
    }

    #[test]
    fn a_call_is_told_from_its_start_to_its_end() {
        let mut node = Backstage::default();
        assert_eq!(hear(&mut Backstage::default(), claude::START, json!({"work": "reply"}))[0].1["id"], "work-reply");
        let note = "Claude is answering";
        assert_eq!(told(&mut node, claude::START, json!({"work": "reply"})), ["reply", "thinking", note]);
        let title = json!({"work": "reply", "title": "Weighing it"});
        assert_eq!(told(&mut node, claude::THINKING, title), ["reply", "Weighing it", note]);
        let end = hear(&mut node, claude::DONE, done("reply", [1, 1, 0], 0.0));
        assert_eq!(end[0], (stage::REMOVE.into(), json!({"id": "work-reply"})));
    }

    #[test]
    fn its_words_are_in_the_language_of_the_main_persona() {
        let mut node = Backstage::new(Language::Spanish);
        let words = told(&mut node, claude::START, json!({"work": "reply"}));
        assert_eq!(words, ["respuesta", "pensando", "Claude está respondiendo"]);
        assert_eq!(line(&mut node, done("reply", [1, 1, 0], 0.004)), "1 llamada · 2 tokens · menos de $0.01");
        let usage = "2 llamadas · 4 tokens (1 pensando) · unos $1.00";
        assert_eq!(line(&mut node, done("reply", [1, 1, 1], 1.0)), usage);
    }

    #[test]
    fn two_kinds_at_once_are_told_apart() {
        let mut node = Backstage::default();
        let ids =
            ["reply", "digest"].map(|work| hear(&mut node, claude::START, json!({"work": work}))[0].1["id"].clone());
        assert_eq!(ids, ["work-reply", "work-digest"]);
        let end = hear(&mut node, claude::DONE, done("digest", [1, 1, 0], 0.0));
        let removed: Vec<_> = end.iter().filter(|(topic, _)| topic == stage::REMOVE).map(|(_, b)| &b["id"]).collect();
        assert_eq!(removed, ["work-digest"], "and the other goes on");
    }

    #[test]
    fn of_two_answers_at_once_the_first_end_does_not_take_away_the_other() {
        let mut node = Backstage::default();
        for _ in 0..2 {
            hear(&mut node, claude::START, json!({"work": "answer"}));
        }
        let mut ends = || {
            let said = hear(&mut node, claude::DONE, done("answer", [1, 1, 0], 0.0));
            said.iter().any(|(topic, _)| topic == stage::REMOVE)
        };
        assert_eq!([ends(), ends()], [false, true]);
        node.running.insert(Work::Answer, vec![0, 1]);
        assert!(node.is_last(Work::Answer, THINKING_MS + 1), "those whose end was lost");
    }

    #[test]
    fn beside_a_desk_a_viewers_question_is_only_work_and_still_counts() {
        let mut node = Backstage::default().beside_desk(true);
        assert_eq!(told(&mut node, claude::START, json!({"work": "reply"})), [""; 3]);
        assert_eq!(told(&mut node, claude::THINKING, json!({"work": "reply", "title": "x"})), [""; 3]);
        let answer = told(&mut node, claude::START, json!({"work": "answer"}));
        assert_eq!(answer[1], "thinking", "the host's is not on the desk");
        assert_eq!(line(&mut node, done("reply", [1, 1, 0], 0.0)), "1 call · 2 tokens");
    }

    #[test]
    fn a_session_is_only_work_and_counts() {
        let mut node = Backstage::default();
        assert_eq!(told(&mut node, claude::START, json!({"work": "session"})), [""; 3]);
        assert_eq!(told(&mut node, claude::THINKING, json!({"work": "session", "title": "x"})), [""; 3]);
        assert_eq!(line(&mut node, done("session", [1, 1, 0], 0.0)), "1 call · 2 tokens");
    }

    #[test]
    fn usage_adds_up_and_has_no_end() {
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
        let mut short = |usd: f64| {
            let (_, usage) = hear(&mut node, claude::DONE, done("session", [0; 3], usd)).remove(1);
            (["cost", "tokens", "calls", "last"].map(|key| usage["props"][key].clone()), usage)
        };
        assert_eq!(short(0.02).0, ["~$2.55", "1.2M tokens", "4 calls · 1.2M tokens", "the last one ~$0.02"]);
        let (told, usage) = short(0.0);
        assert_eq!(usage["props"]["count"], 5);
        assert_eq!(told, ["~$2.55", "1.2M tokens", "5 calls · 1.2M tokens", ""], "a free one is not told");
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

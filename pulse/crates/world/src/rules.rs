//! Says something or uses a command when it hears something, as each `[[when]]` of `pulse.toml` tells it. It may hear and say
//! only what those name.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::config::When;
use pulse_wire::{
    Signal,
    host::{self, Cmd},
    topic, vote,
};
use serde_json::{Map, Value, json};
use std::convert::Infallible;

/// What a rule does.
#[derive(Debug, Clone)]
pub enum Does {
    Say { topic: String, body: Map<String, Value> },
    Command(Cmd),
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub when: When,
    pub does: Vec<Does>,
}

pub struct RulesNode {
    /// Each with the time from which it may speak again.
    rules: Vec<(Rule, u64)>,
    /// The topics that say what they mean only from the right node.
    reserved: &'static [&'static str],
    /// The programs of the owner.
    programs: Vec<String>,
}

/// `a.b` is `b` of `a`.
fn at<'a>(body: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('.').try_fold(body, |found, name| match found {
        Value::Array(all) => all.get(name.parse::<usize>().ok()?),
        found => found.get(name),
    })
}

/// How a value stands in a text. A list or a table does not fit there.
fn word(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Bool(is) => is.to_string(),
        Value::Number(n) if n.is_f64() => n.as_f64().map(|n| n.to_string()).unwrap_or_default(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

/// `text` with the value of each `{name}` in it.
fn filled<E>(text: &str, mut value: impl FnMut(&str) -> Result<String, E>) -> Result<String, E> {
    let (mut made, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('{') {
        made.push_str(before);
        match after.split_once('}') {
            Some((name, after)) if !name.is_empty() && !name.contains('{') => {
                made.push_str(&value(name)?);
                rest = after;
            }
            _ => {
                made.push('{');
                rest = after;
            }
        }
    }
    Ok(made + rest)
}

/// Whether two values are the same. A file may say 5 where a program says 5.0.
fn same(a: &Value, b: &Value) -> bool {
    a == b || a.as_f64().zip(b.as_f64()).is_some_and(|(a, b)| a == b)
}

/// `part` with the values of `body` in it, by the same rules as in `world/drawn.js`: a text that is only `{name}` is that value,
/// and what is not there is null, which
/// takes the value of before off the stage.
fn fill(part: &Value, body: &Value) -> Value {
    match part {
        Value::String(text) => {
            let name = text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}'));
            if let Some(name) = name.filter(|name| !name.is_empty() && !name.contains(['{', '}'])) {
                return at(body, name).cloned().unwrap_or_default();
            }
            let made = filled(text, |name| Ok::<_, Infallible>(at(body, name).map(word).unwrap_or_default()));
            Value::String(made.unwrap_or_else(|never| match never {}))
        }
        Value::Array(all) => all.iter().map(|one| fill(one, body)).collect(),
        Value::Object(all) => Value::Object(all.iter().map(|(name, one)| (name.clone(), fill(one, body))).collect()),
        other => other.clone(),
    }
}

/// What goes with a command. A number may come from anywhere, but a text could be the words of a viewer.
fn args(line: &str, body: &Value, trusted: bool) -> Result<String, String> {
    filled(line, |name| match at(body, name) {
        Some(value @ (Value::Number(_) | Value::Bool(_))) => Ok(word(value)),
        Some(Value::String(text)) if trusted => Ok(text.clone()),
        Some(Value::String(_)) => Err(format!(
            "`{{{name}}}` is a text that may be from a viewer. Use a number, or a text of your own program"
        )),
        _ => Err(format!("what it heard has no number or text `{name}`")),
    })
}

impl RulesNode {
    pub fn new(rules: Vec<Rule>, reserved: &'static [&'static str], programs: Vec<String>) -> Self {
        Self { rules: rules.into_iter().map(|rule| (rule, 0)).collect(), reserved, programs }
    }

    /// Whether a text in this may go in a command: the owner wrote it, or a program that the owner let in. What Twitch says has
    /// words of viewers in it.
    fn trusts(&self, sig: &Signal) -> bool {
        let is = |topic: &str| sig.topic == topic;
        let typed = sig.from == host::GATE && sig.topic.starts_with("do.");
        let program = self.programs.contains(&sig.from) && !self.reserved.contains(&sig.topic.as_str());
        typed || program || is(host::NOW) || is(vote::RESULT)
    }

    fn hear(&mut self, sig: &Signal, now: u64, out: &mut Out) {
        let trusted = self.trusts(sig);
        for (Rule { when, does }, next) in &mut self.rules {
            let above = |(name, than)| at(&sig.body, name).and_then(Value::as_f64).is_some_and(|value| value > than);
            let is = |(name, wanted): (&String, _)| at(&sig.body, name).is_some_and(|value| same(value, wanted));
            let holds = when.above().is_none_or(above) && when.is.iter().all(is);
            if now < *next || !topic::matches(&when.hear, &sig.topic) || !holds {
                continue;
            }
            *next = now.saturating_add(when.rest_seconds.saturating_mul(1_000));
            for one in does {
                match one {
                    Does::Say { topic, body } => out.say(topic, fill(&Value::Object(body.clone()), &sig.body)),
                    Does::Command(cmd) => match args(&cmd.args, &sig.body, trusted) {
                        Ok(args) => out.say(&cmd.topic(), json!(Cmd { args, ..cmd.clone() }.order())),
                        Err(why) => {
                            tracing::warn!("a rule did not use !{}, because {why}", cmd.cmd.word());
                        }
                    },
                }
            }
        }
    }
}

impl Node for RulesNode {
    const WHO: &str = "rules";
    /// Its pass is made from the rules.
    const MAY: Grant = Grant::NONE;

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        self.hear(sig, steady_ms(), out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn node(rules: Value) -> RulesNode {
        let rules = serde_json::from_value::<Vec<When>>(rules).unwrap().into_iter().map(|when| {
            let said = when.say.iter().map(|topic| Does::Say { topic: topic.clone(), body: when.body.clone() });
            Rule { does: said.chain(when.commands().map(Does::Command)).collect(), when }
        });
        RulesNode::new(rules.collect(), &["twitch.event"], vec!["lamp".into(), "x".into()])
    }

    fn hears(node: &mut RulesNode, topic: &str, body: Value, now: u64) -> Vec<(String, Value, Option<u64>)> {
        let mut out = Out::new(Some(7));
        let (topic, from) = (topic.into(), "x".into());
        node.hear(&Signal { n: 7, at: 0, topic, from, re: None, root: 7, depth: 0, body }, now, &mut out);
        out.drain()
    }

    #[test]
    fn it_speaks_above_a_value_then_rests_and_names_the_cause() {
        let mut node = node(json!([{ "hear": "room.*", "above": { "now.celsius": 25 }, "rest_seconds": 60,
            "say": "room.hot", "body": { "celsius": "{now.celsius}" } }]));
        let heat = |celsius: Value| json!({ "now": { "celsius": celsius } });
        for quiet in [heat(json!(25)), heat(json!("hot")), json!(null)] {
            assert!(hears(&mut node, "room.heat", quiet, 0).is_empty());
        }
        assert!(hears(&mut node, "door.heat", heat(json!(30)), 0).is_empty(), "another topic");
        let said = hears(&mut node, "room.heat", heat(json!(26.5)), 1_000);
        assert_eq!(said, [("room.hot".into(), json!({"celsius": 26.5}), Some(7))]);
        assert!(hears(&mut node, "room.heat", heat(json!(30)), 60_999).is_empty(), "it rests");
        assert_eq!(hears(&mut node, "room.heat", heat(json!(30)), 61_000).len(), 1);
    }

    #[test]
    fn it_speaks_only_if_each_value_is_the_one_that_it_waits_for() {
        let mut node = node(json!([{ "hear": "twitch.event", "is": { "what": "raid", "viewers": 5 }, "say": "a.b" }]));
        for other in [json!({"what": "sub"}), json!({"what": "raid", "viewers": 6}), json!({"viewers": 5})] {
            assert!(hears(&mut node, "twitch.event", other, 0).is_empty());
        }
        assert_eq!(hears(&mut node, "twitch.event", json!({"what": "raid", "viewers": 5.0}), 0).len(), 1);
    }

    #[test]
    fn a_command_takes_numbers_from_anybody_and_texts_only_from_the_owner() {
        let mut node = node(json!([
            { "hear": "**", "do": ["!say {n} came", "!clear"] },
            { "hear": "**", "do": "!say hi {who.name}" },
        ]));
        let mut does = |topic: &str, from: &str| {
            let (body, mut out) = (json!({"n": 7, "who": {"name": "Vee"}}), Out::new(Some(7)));
            let (topic, from) = (topic.into(), from.into());
            node.hear(&Signal { n: 7, at: 0, topic, from, re: None, root: 7, depth: 0, body }, 0, &mut out);
            out.drain().into_iter().map(|(topic, body, _)| format!("{topic} {}", body["args"])).collect::<Vec<_>>()
        };
        let (number, clear, text) = ("do.say \"7 came\"", "do.clear \"\"", "do.say \"hi Vee\"");
        for (topic, from) in [("lamp.on", "lamp"), ("do.brb", host::GATE), (vote::RESULT, "vote")] {
            assert_eq!(does(topic, from), [number, clear, text], "{topic} {from}");
        }
        for (topic, from) in [("twitch.event", "twitch"), ("twitch.event", "lamp"), ("lamp.on", "vote")] {
            assert_eq!(does(topic, from), [number, clear], "{topic} {from}");
        }
        assert!(hears(&mut node, "lamp.on", json!({}), 0).iter().all(|(topic, ..)| topic == host::DO_CLEAR), "a gap");
    }

    #[test]
    fn a_body_takes_values_like_a_table_of_the_page() {
        let heard = json!({"n": 3, "f": 4.0, "who": "Vee", "list": ["a", "b"], "odd": "{n}"});
        for (part, made) in [
            (json!("{n}"), json!(3)),
            (json!("{list}"), json!(["a", "b"])),
            (json!("{who} has {n} of {f}{gone}, {list.1}{list}"), json!("Vee has 3 of 4, b")),
            (json!("{odd} {{ {} {n"), json!("{n} {{ {} {n")),
            (json!({"a": ["{n}", 1, "{gone}"], "b": "{gone}"}), json!({"a": [3, 1, null], "b": null})),
        ] {
            assert_eq!(fill(&part, &heard), made);
        }
    }
}

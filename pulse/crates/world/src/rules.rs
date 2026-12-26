//! Says something when it hears something, as each `[[when]]` of `pulse.toml` tells it. It may hear and say only what those name.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::config::When;
use pulse_wire::{Signal, topic};
use serde_json::Value;

pub struct RulesNode {
    /// Each with the time from which it may speak again.
    rules: Vec<(When, u64)>,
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

/// `part` with the values of `body` in it, by the same rules as in `world/drawn.js`: a text that is only `{name}` is that value,
/// and what is not there is left out.
fn fill(part: &Value, body: &Value) -> Option<Value> {
    Some(match part {
        Value::String(text) => {
            let name = text.strip_prefix('{').and_then(|rest| rest.strip_suffix('}'));
            if let Some(name) = name.filter(|name| !name.is_empty() && !name.contains(['{', '}'])) {
                return at(body, name).cloned();
            }
            let (mut made, mut rest) = (String::new(), text.as_str());
            while let Some((before, after)) = rest.split_once('{') {
                made.push_str(before);
                match after.split_once('}') {
                    Some((name, after)) if !name.is_empty() && !name.contains('{') => {
                        made.push_str(&at(body, name).map(word).unwrap_or_default());
                        rest = after;
                    }
                    _ => {
                        made.push('{');
                        rest = after;
                    }
                }
            }
            Value::String(made + rest)
        }
        Value::Array(all) => all.iter().map(|one| fill(one, body).unwrap_or_default()).collect(),
        Value::Object(all) => {
            Value::Object(all.iter().filter_map(|(name, one)| Some((name.clone(), fill(one, body)?))).collect())
        }
        other => other.clone(),
    })
}

impl RulesNode {
    pub fn new(rules: &[When]) -> Self {
        Self { rules: rules.iter().map(|rule| (rule.clone(), 0)).collect() }
    }

    fn hear(&mut self, sig: &Signal, now: u64, out: &mut Out) {
        for (rule, next) in &mut self.rules {
            let holds = |(name, than)| at(&sig.body, name).and_then(Value::as_f64).is_some_and(|value| value > than);
            if now < *next || !topic::matches(&rule.hear, &sig.topic) || !rule.above().is_none_or(holds) {
                continue;
            }
            *next = now.saturating_add(rule.rest_seconds.saturating_mul(1_000));
            out.say(&rule.say, fill(&Value::Object(rule.body.clone()), &sig.body).unwrap_or_default());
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
        RulesNode::new(&serde_json::from_value::<Vec<When>>(rules).unwrap())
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
    fn a_body_takes_values_like_a_table_of_the_page() {
        let heard = json!({"n": 3, "f": 4.0, "who": "Vee", "list": ["a", "b"], "odd": "{n}"});
        for (part, made) in [
            (json!("{n}"), json!(3)),
            (json!("{list}"), json!(["a", "b"])),
            (json!("{who} has {n} of {f}{gone}, {list.1}{list}"), json!("Vee has 3 of 4, b")),
            (json!("{odd} {{ {} {n"), json!("{n} {{ {} {n")),
            (json!({"a": ["{n}", 1, "{gone}"], "b": "{gone}"}), json!({"a": [3, 1, null]})),
        ] {
            assert_eq!(fill(&part, &heard), Some(made));
        }
        assert_eq!(fill(&json!("{gone}"), &heard), None);
    }
}

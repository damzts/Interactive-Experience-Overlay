//! Says something or uses a command when it hears something, as each `[[when]]` of `pulse.toml` tells it. It may hear and say
//! only what those name.

use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::config::When;
use pulse_wire::{
    Signal,
    host::{self, Cmd},
    stage::{self, Clear, Prop, Put, Remove},
    topic, vote,
};
use serde_json::{Map, Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    convert::Infallible,
    time::Duration,
};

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

/// A rule as it stands.
struct Stands {
    rule: Rule,
    /// From when it may act again. Unset for one that acts by itself and has not begun.
    next: Option<u64>,
    /// Since when all of its `if` holds.
    since: Option<u64>,
}

impl Stands {
    fn new(rule: Rule) -> Self {
        let next = rule.when.hear.is_some().then_some(0);
        Self { rule, next, since: None }
    }

    /// Whether it may act, as far as time and the stage go.
    fn is_ready(&self, now: u64) -> bool {
        let long_enough = |since| now.saturating_sub(since) >= self.rule.when.for_seconds.saturating_mul(1_000);
        let holds = self.rule.when.facts.is_empty() || self.since.is_some_and(long_enough);
        holds && self.next.is_some_and(|next| now >= next)
    }

    fn rest(&mut self, now: u64) {
        self.next = Some(now.saturating_add(self.rule.when.rest_seconds.saturating_mul(1_000)));
    }
}

/// How long the rules wait before they tell of a fact that nobody has put on stage.
const ABSENT_MS: u64 = 60_000;

pub struct RulesNode {
    rules: Vec<Stands>,
    /// The values on stage that a rule looks at, by the id of the fact and the name. No other is kept, as chat is there too.
    facts: BTreeMap<(String, String), Value>,
    /// When to tell of what is not there. Unset until the first tick, and after it was told.
    tells_at: Option<u64>,
    has_told: bool,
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

/// A topic and its body, or why a command is not used.
type Made = Result<(String, Value), String>;

/// What comes of a rule, with the values of `body` in it.
fn made(does: &[Does], body: &Value, trusted: bool) -> impl Iterator<Item = Made> {
    does.iter().map(move |one| match one {
        Does::Say { topic, body: said } => Ok((topic.clone(), fill(&Value::Object(said.clone()), body))),
        Does::Command(cmd) => match args(&cmd.args, body, trusted) {
            Ok(args) => Ok((cmd.topic(), json!(Cmd { args, ..cmd.clone() }.order()))),
            Err(why) => Err(format!("!{}, because {why}", cmd.cmd.word())),
        },
    })
}

fn act(does: &[Does], body: &Value, trusted: bool, out: &mut Out) {
    for one in made(does, body, trusted) {
        match one {
            Ok((topic, body)) => out.say(&topic, body),
            Err(why) => tracing::warn!("a rule did not use {why}"),
        }
    }
}

/// Why a rule that hears a signal does not act on what is in it.
enum Unfit<'a> {
    Is { name: &'a str, wanted: &'a Value, found: Option<&'a Value> },
    Above { name: &'a str, than: f64, found: Option<&'a Value> },
}

impl std::fmt::Display for Unfit<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let there = |found: &Option<&Value>| found.map_or("not there".into(), |value| format!("{value}"));
        match self {
            Self::Is { name, wanted, found } => write!(f, "`{name}` is {} and must be {wanted}", there(found)),
            Self::Above { name, than, found } => write!(f, "`{name}` is {} and must be above {than}", there(found)),
        }
    }
}

impl Rule {
    fn hears(&self, sig: &Signal) -> bool {
        self.when.hear.as_ref().is_some_and(|hear| topic::matches(hear, &sig.topic))
    }

    fn unfit<'a>(&'a self, body: &'a Value) -> Option<Unfit<'a>> {
        let above = self.when.above().map(|(name, than)| (name, than, at(body, name)));
        if let Some((name, than, found)) = above
            && !found.and_then(Value::as_f64).is_some_and(|value| value > than)
        {
            return Some(Unfit::Above { name, than, found });
        }
        let is = |(name, wanted): (&'a String, &'a Value)| {
            let found = at(body, name);
            (!found.is_some_and(|value| same(value, wanted))).then_some(Unfit::Is { name, wanted, found })
        };
        self.when.is.iter().find_map(is)
    }
}

/// What one rule makes of a signal, for `pulse --try`.
pub struct Tried {
    /// Its place in the list of rules.
    pub rule: usize,
    /// What it does, one after the other, or why it does nothing.
    pub does: Result<Vec<Made>, String>,
}

impl RulesNode {
    pub fn new(rules: Vec<Rule>, reserved: &'static [&'static str], programs: Vec<String>) -> Self {
        let rules = rules.into_iter().map(Stands::new).collect();
        Self { rules, facts: BTreeMap::new(), tells_at: None, has_told: false, reserved, programs }
    }

    fn wanted(&self) -> impl Iterator<Item = (&String, &String)> {
        let facts = self.rules.iter().flat_map(|one| &one.rule.when.facts);
        facts.flat_map(|(id, values)| values.keys().map(move |name| (id, name)))
    }

    /// What is on stage has changed.
    fn put(&mut self, id: &str, props: &Map<String, Value>) {
        for (name, value) in props {
            if !self.wanted().any(|(wanted, of)| wanted == id && of == name) {
                continue;
            }
            let at = (id.to_string(), name.clone());
            if value.is_null() {
                self.facts.remove(&at)
            } else {
                self.facts.insert(at, value.clone())
            };
        }
    }

    fn stage(&mut self, sig: &Signal, now: u64) {
        match sig.topic.as_str() {
            stage::PUT => {
                if let Some(put) = sig.read::<Put>() {
                    self.put(&put.id, &put.props);
                }
            }
            stage::REMOVE => {
                if let Some(gone) = sig.read::<Remove>() {
                    self.facts.retain(|(id, _), _| *id != gone.id);
                }
            }
            stage::CLEAR => {
                if let Some(gone) = sig.read::<Clear>() {
                    self.facts.retain(|(id, _), _| !gone.ids.contains(id));
                }
            }
            _ => return,
        }
        self.look(now);
    }

    /// Notes for each rule since when its `if` holds.
    fn look(&mut self, now: u64) {
        let facts = &self.facts;
        let enough = |id: &String, name: &String, wanted: &Value| {
            let value = facts.get(&(id.clone(), name.clone()));
            value.is_some_and(|value| match (value.as_f64(), wanted.as_f64()) {
                (Some(value), Some(least)) => value >= least,
                _ => value == wanted,
            })
        };
        for one in &mut self.rules {
            let holds = one.rule.when.facts.iter().all(|(id, all)| all.iter().all(|(name, is)| enough(id, name, is)));
            one.since = if holds { one.since.or(Some(now)) } else { None };
        }
    }

    /// The rules that act by themselves.
    fn by_itself(&mut self, now: u64, out: &mut Out) {
        for one in self.rules.iter_mut().filter(|one| one.rule.when.hear.is_none()) {
            if one.next.is_none() {
                one.rest(now);
            }
            if !one.is_ready(now) {
                continue;
            }
            one.rest(now);
            one.since = one.since.map(|_| now);
            // `{chat.viewers}` is what it looked at.
            let mut body = Map::new();
            for (id, all) in &one.rule.when.facts {
                let values = all
                    .keys()
                    .filter_map(|name| Some((name.clone(), self.facts.get(&(id.clone(), name.clone()))?.clone())));
                body.insert(id.clone(), Value::Object(values.collect()));
            }
            act(&one.rule.does, &Value::Object(body), false, out);
        }
    }

    /// Whether a text in this may go in a command: the owner wrote it, or a program that the owner let in. What Twitch says has
    /// words of viewers in it.
    fn trusts(&self, sig: &Signal) -> bool {
        let is = |topic: &str| sig.topic == topic;
        let typed = sig.from == host::GATE && sig.topic.starts_with("do.");
        let program = self.programs.contains(&sig.from) && !self.reserved.contains(&sig.topic.as_str());
        typed || program || is(host::NOW) || is(vote::RESULT)
    }

    /// What each rule that hears this makes of it, if it has rested and its `if` holds. Nothing is said.
    pub fn tries(&self, sig: &Signal) -> Vec<Tried> {
        let trusted = self.trusts(sig);
        let hearing = self.rules.iter().enumerate().filter(|(_, one)| one.rule.hears(sig));
        let tried = hearing.map(|(rule, Stands { rule: one, .. })| {
            let does = match one.unfit(&sig.body) {
                Some(unfit) => Err(unfit.to_string()),
                None => Ok(made(&one.does, &sig.body, trusted).collect()),
            };
            Tried { rule, does }
        });
        tried.collect()
    }

    fn hear(&mut self, sig: &Signal, now: u64, out: &mut Out) {
        let trusted = self.trusts(sig);
        for one in &mut self.rules {
            if !one.rule.hears(sig) || one.rule.unfit(&sig.body).is_some() || !one.is_ready(now) {
                continue;
            }
            one.rest(now);
            act(&one.rule.does, &sig.body, trusted, out);
        }
    }
}

impl Node for RulesNode {
    const WHO: &str = "rules";
    /// Its pass is made from the rules.
    const MAY: Grant = Grant::NONE;

    /// Only for rules that act by themselves or look at the stage.
    fn tick_every(&self) -> Option<Duration> {
        let looks = |one: &Stands| one.rule.when.hear.is_none() || one.rule.when.looks_at_the_stage();
        self.rules.iter().any(looks).then_some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = steady_ms();
        self.stage(sig, now);
        self.hear(sig, now, out);
    }

    fn on_stage(&mut self, props: Vec<Prop>, _out: &mut Out) {
        self.facts.clear();
        for prop in &props {
            self.put(&prop.id, &prop.props);
        }
        self.look(steady_ms());
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.by_itself(now, out);
        if !self.has_told && now >= *self.tells_at.get_or_insert(now.saturating_add(ABSENT_MS)) {
            self.has_told = true;
            let absent =
                self.wanted().filter(|(id, name)| !self.facts.contains_key(&(id.to_string(), name.to_string())));
            let absent: BTreeSet<_> = absent.map(|(id, name)| format!("{id}.{name}")).collect();
            if !absent.is_empty() {
                let absent = absent.into_iter().collect::<Vec<_>>().join(", ");
                tracing::info!("a [[when]] looks at {absent}, which nobody has put on stage yet");
            }
        }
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
    fn a_try_says_what_a_rule_does_or_why_not_and_does_nothing() {
        let node = node(json!([
            { "hear": "twitch.event", "is": { "kind": "raid" }, "do": ["!say {viewers} came", "!say hi {from.display}"] },
            { "hear": "twitch.event", "above": { "viewers": 50 }, "say": "a.b" },
            { "hear": "other.topic", "do": "!clear" },
        ]));
        let body = json!({"kind": "raid", "viewers": 40, "from": {"display": "Vee"}});
        let (topic, from) = ("twitch.event".to_string(), "twitch".to_string());
        let sig = Signal { n: 1, at: 0, topic, from, re: None, root: 1, depth: 0, body };
        let mut tried = node.tries(&sig).into_iter();
        let first = tried.next().unwrap().does.unwrap();
        assert_eq!(first[0], Ok(("do.say".into(), json!({"args": "40 came"}))));
        assert!(first[1].as_ref().unwrap_err().contains("from a viewer"));
        let second = tried.next().unwrap();
        assert_eq!((second.rule, second.does.unwrap_err().as_str()), (1, "`viewers` is 40 and must be above 50"));
        assert!(tried.next().is_none());
        let none = Signal { body: json!({"viewers": 60}), ..sig };
        assert_eq!(node.tries(&none)[0].does.as_ref().unwrap_err(), "`kind` is not there and must be \"raid\"");
    }

    fn puts(node: &mut RulesNode, id: &str, props: Value, now: u64) {
        let body = json!({"id": id, "kind": id, "props": props});
        let (topic, from) = (stage::PUT.into(), "x".into());
        node.stage(&Signal { n: 1, at: 0, topic, from, re: None, root: 1, depth: 0, body }, now);
    }

    /// The times in seconds at which it acts by itself, up to `to`.
    fn acts(node: &mut RulesNode, from: u64, to: u64) -> Vec<u64> {
        let acts = |at: &u64| {
            let mut out = Out::new(None);
            node.by_itself(at * 1_000, &mut out);
            !out.drain().is_empty()
        };
        (from..=to).filter(acts).collect()
    }

    #[test]
    fn it_acts_by_itself_once_all_that_it_looks_at_has_held_for_long_enough() {
        let mut node = node(
            json!([{ "if": { "voice": { "quiet": true }, "chat": { "viewers": 2 } }, "for_seconds": 9, "do": "!clear" }]),
        );
        puts(&mut node, "voice", json!({"quiet": true}), 0);
        assert!(acts(&mut node, 0, 20).is_empty(), "nobody has said how many are there");
        puts(&mut node, "chat", json!({"viewers": 5}), 20_000);
        assert_eq!(acts(&mut node, 20, 39), [29, 38], "again after as long");
        puts(&mut node, "voice", json!({"quiet": false}), 40_000);
        puts(&mut node, "voice", json!({"quiet": true}), 41_000);
        puts(&mut node, "chat", json!({"viewers": 4}), 45_000);
        assert_eq!(acts(&mut node, 41, 52), [50], "it begins again after a break, and not when a number changes");
        puts(&mut node, "chat", json!({"viewers": 1}), 53_000);
        assert!(acts(&mut node, 53, 80).is_empty());
        puts(&mut node, "chat", json!({"viewers": 2}), 80_000);
        puts(&mut node, "voice", json!({"quiet": null}), 81_000);
        assert!(acts(&mut node, 81, 99).is_empty(), "it was taken away");
    }

    #[test]
    fn it_rests_first_and_then_waits_for_the_stage() {
        let rule =
            json!([{ "if": { "chat": { "viewers": 2 } }, "rest_seconds": 10, "do": "!say {chat.viewers} here" }]);
        let mut node = node(rule);
        puts(&mut node, "chat", json!({"viewers": 2}), 0);
        assert_eq!(acts(&mut node, 5, 26), [15, 25]);
        puts(&mut node, "chat", json!({"viewers": 0}), 27_000);
        assert!(acts(&mut node, 27, 50).is_empty());
        puts(&mut node, "chat", json!({"viewers": 3}), 51_000);
        let mut out = Out::new(None);
        node.by_itself(51_000, &mut out);
        assert_eq!(out.drain()[0].1, json!({"args": "3 here"}), "at once, as it has rested");
    }

    #[test]
    fn what_it_hears_counts_only_while_the_stage_is_so() {
        let mut node = node(json!([{ "hear": "a.b", "if": { "vote": { "state": "open" } }, "say": "c.d" }]));
        assert!(hears(&mut node, "a.b", json!({}), 0).is_empty());
        let prop = json!([{"id": "vote", "kind": "vote", "props": {"state": "open", "text": "x"}, "owner": "vote"}]);
        node.on_stage(serde_json::from_value(prop).unwrap(), &mut Out::new(None));
        assert_eq!(node.facts.len(), 1, "it keeps only what a rule looks at");
        assert_eq!(hears(&mut node, "a.b", json!({}), steady_ms()).len(), 1);
        let gone = Signal {
            topic: stage::CLEAR.into(),
            body: json!({"ids": ["vote"]}),
            n: 1,
            at: 0,
            from: "x".into(),
            re: None,
            root: 1,
            depth: 0,
        };
        node.on_signal(&gone, &mut Out::new(None));
        assert!(hears(&mut node, "a.b", json!({}), steady_ms()).is_empty());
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

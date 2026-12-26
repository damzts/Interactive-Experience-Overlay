//! `pulse --try`: what the rules of the owner make of something that is said, without a hub. It uses the code of the rules
//! themselves, starts nothing and says nothing.

use super::{
    Setup,
    check::{everybody, is_done},
    start::ready,
};
use pulse_hub::Pass;
use pulse_link::Node;
use pulse_settings::config::{RESERVED, When};
use pulse_wire::{Signal, host::Cmd, topic, world};
use pulse_world::RulesNode;
use serde_json::{Map, Value, json};

/// One rule may bring another. The hub ends a chain too, but a much longer one would not fit on the screen.
const MOST_STEPS: u8 = 5;

/// What the owner wants to try.
#[derive(Debug, PartialEq)]
pub struct Said {
    topic: String,
    body: Value,
}

/// `40` and `true` are what they look like, and all else is a text.
fn value(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|_| text.into())
}

/// Puts `value` at `a.b`, or gives it back if something else is there.
fn put(body: &mut Map<String, Value>, path: &str, value: Value) -> Result<(), Value> {
    match path.split_once('.') {
        None if body.contains_key(path) => Err(value),
        None => {
            body.insert(path.into(), value);
            Ok(())
        }
        Some((name, rest)) => match body.entry(name).or_insert_with(|| json!({})) {
            Value::Object(inner) => put(inner, rest, value),
            _ => Err(value),
        },
    }
}

impl Said {
    /// `values` are like `kind=raid` or `from.display=Vee`.
    pub fn read(said: String, values: impl Iterator<Item = String>) -> Result<Self, String> {
        if !topic::valid(&said) {
            return Err(format!("{said:?} is no topic to try. Write a whole one, like twitch.event"));
        }
        let mut body = Map::new();
        for one in values {
            let named = one.split_once('=').filter(|(name, _)| name.split('.').all(|part| !part.is_empty()));
            let (name, text) = named.ok_or(format!("{one:?} is no value to try. Write it like viewers=40"))?;
            put(&mut body, name, value(text)).map_err(|_| format!("{name:?} is there twice"))?;
        }
        // A command that is typed always has it.
        if said.starts_with("do.") {
            body.entry("args").or_insert_with(|| "".into());
        }
        Ok(Self { topic: said, body: body.into() })
    }
}

/// The rule as the owner would look for it.
fn named(at: usize, when: &When) -> String {
    let does = when.does.0.first().or(when.say.as_ref()).cloned().unwrap_or_default();
    format!("rule {}, {does:?}", at + 1)
}

/// What a rule looks at besides what is said, which only a hub that runs knows.
fn also(when: &When) -> Option<String> {
    let facts = when.facts.iter().flat_map(|(id, all)| {
        all.iter().map(move |(name, is)| match is.is_number() {
            true => format!("{id}.{name} is {is} or more"),
            false => format!("{id}.{name} is {is}"),
        })
    });
    let mut facts = facts.collect::<Vec<_>>().join(" and ");
    if when.for_seconds > 0 {
        facts += &format!(" for {} seconds", when.for_seconds);
    }
    (!facts.is_empty()).then_some(facts)
}

/// A signal as the owner would write it, and whether anybody would do it.
fn act(said: &str, body: &Value, does: impl Fn(&Cmd) -> bool) -> String {
    let text = |name: &str| body[name].as_str().unwrap_or_default();
    if said == world::ASK {
        return format!("brings the effect {}", text("effect"));
    }
    let Some(word) = said.strip_prefix("do.") else { return format!("says {said} {body}") };
    let line = format!("!{word} {}", text("args"));
    let lost = Cmd::typed(line.trim()).is_some_and(|cmd| !does(&cmd));
    format!("does {}{}", line.trim(), if lost { ", but nothing that is on hears it" } else { "" })
}

/// A line for each thing that comes of it.
pub fn tell(setup: &Setup, said: &Said) -> Vec<String> {
    let config = &setup.config;
    let mut lines = vec![];
    if config.when.is_empty() {
        return vec!["There is no [[when]] in the config, so there is nothing to try.".into()];
    }
    let cast = config.cast().ok().flatten();
    let programs = config.passes().all().iter().map(|pass| pass.who.clone()).collect();
    let rules = config.when.iter().map(|when| ready(when, config, cast.as_ref())).collect();
    let node = RulesNode::new(rules, &RESERVED, programs);
    let nodes = everybody(setup);

    let says = |node: &&Pass| node.who != RulesNode::WHO && topic::matches_any(&node.say, &said.topic);
    let from = nodes.iter().find(says).map(|node| node.who.clone());
    lines.push(match &from {
        Some(who) => format!("{} {}, as if `{who}` said it", said.topic, said.body),
        None => format!("{} {}, which nothing that is on says", said.topic, said.body),
    });
    let from = from.unwrap_or_default();
    let first =
        Signal { n: 1, at: 0, topic: said.topic.clone(), from, re: None, root: 1, depth: 0, body: said.body.clone() };
    if node.tries(&first).is_empty() {
        lines.push("  No rule hears that.".into());
    }
    follow(&node, &config.when, &nodes, &first, &mut lines);
    lines
}

/// What each rule that hears this does, and below that what other rules make of it.
fn follow(node: &RulesNode, rules: &[When], nodes: &[Pass], sig: &Signal, lines: &mut Vec<String>) {
    let pad = "    ".repeat(usize::from(sig.depth)) + "  ";
    for one in node.tries(sig) {
        let when = &rules[one.rule];
        let name = named(one.rule, when);
        let does = match one.does {
            Ok(does) => does,
            Err(why) => {
                lines.push(format!("{pad}{name}: does nothing, because {why}"));
                continue;
            }
        };
        let also = also(when).map_or(String::new(), |also| format!(", if {also}"));
        let rests = match when.rest_seconds {
            0 => String::new(),
            seconds => format!(", and then rests for {seconds} seconds"),
        };
        lines.push(format!("{pad}{name}: acts{also}{rests}"));
        for made in does {
            let (topic, body) = match made {
                Ok(made) => made,
                Err(why) => {
                    lines.push(format!("{pad}  does not use {why}"));
                    continue;
                }
            };
            let (from, depth) = (RulesNode::WHO.into(), sig.depth + 1);
            let made = Signal { n: 1, at: 0, topic, from, re: Some(1), root: 1, depth, body };
            let is_heard = !node.tries(&made).is_empty();
            let line = act(&made.topic, &made.body, |cmd| is_heard || is_done(cmd, nodes));
            lines.push(format!("{pad}  {line}"));
            if depth <= MOST_STEPS {
                follow(node, rules, nodes, &made, lines);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(line: &str) -> Result<Said, String> {
        let mut words = line.split(' ').map(String::from);
        Said::read(words.next().unwrap(), words)
    }

    #[test]
    fn values_are_read_as_they_look() {
        let raid = said("twitch.event kind=raid viewers=40 from.display=Vee from.new=true").unwrap();
        assert_eq!(raid.body, json!({"kind": "raid", "viewers": 40, "from": {"display": "Vee", "new": true}}));
        assert_eq!(said("do.brb").unwrap().body, json!({"args": ""}));
        for wrong in ["twitch.*", "a.b raid", "a.b =1", "a.b x=1 x=2", "a.b x=1 x.y=2"] {
            assert!(said(wrong).is_err(), "{wrong}");
        }
    }
}

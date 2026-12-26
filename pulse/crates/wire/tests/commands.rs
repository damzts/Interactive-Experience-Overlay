//! Fails when `host::Command` and the table of `docs/rules/commands.md` do not have the same commands.

use pulse_wire::{
    Signal,
    host::{Cmd, Command},
};
use schemars::schema_for;
use serde_json::Value;
use std::collections::BTreeSet;

const PAGE: &str = include_str!("../../../docs/rules/commands.md");

/// The words that the schema of the enum lists, so that a new one cannot be left out here.
fn words(schema: &Value) -> BTreeSet<String> {
    match schema {
        Value::Object(keys) => keys
            .iter()
            .flat_map(|(key, value)| match key.as_str() {
                "enum" => value.as_array().unwrap().iter().map(|word| word.as_str().unwrap().into()).collect(),
                "const" => BTreeSet::from([value.as_str().unwrap().into()]),
                _ => words(value),
            })
            .collect(),
        Value::Array(some) => some.iter().flat_map(words).collect(),
        _ => BTreeSet::new(),
    }
}

/// `say` for `!say <text>` in the first column.
fn typed(page: &str) -> BTreeSet<String> {
    let rows = page.lines().skip_while(|line| !line.starts_with("| Type |")).skip(2);
    rows.take_while(|line| line.starts_with('|'))
        .flat_map(|row| row.split('|').nth(1).unwrap().split('`'))
        .filter_map(|code| code.strip_prefix('!')?.split(' ').next().map(String::from))
        .collect()
}

#[test]
fn every_command_has_a_row_and_every_row_a_command() {
    let commands = words(&schema_for!(Command).to_value());
    assert_eq!(typed(PAGE), commands);
    for word in &commands {
        let command = Command::named(word);
        assert!(!matches!(command, Command::Other(_)), "{word}");
        assert_eq!(serde_json::to_value(command).unwrap(), *word);
    }
}

#[test]
fn a_row_that_is_wrong_or_missing_is_caught() {
    let commands = words(&schema_for!(Command).to_value());
    assert_ne!(typed(&PAGE.replace("| `!shush` |", "| `!shhh` |")), commands);
    let rows: Vec<&str> = PAGE.lines().filter(|line| !line.starts_with("| `!round")).collect();
    assert_ne!(typed(&rows.join("\n")), commands);
}

#[test]
fn every_command_has_its_topic_and_comes_back_from_it() {
    let sig = |topic: String, body: Value| Signal { topic, body, ..signal() };
    for word in words(&schema_for!(Command).to_value()) {
        let cmd = Cmd { cmd: Command::named(&word), args: "x".into(), to: None };
        assert_eq!(cmd.topic(), format!("do.{word}"));
        let body = serde_json::to_value(cmd.clone().order()).unwrap();
        assert_eq!(Cmd::of(&sig(cmd.topic(), body)), Some(cmd));
    }
    let bare = Cmd::of(&sig("do.lamp".into(), Value::Null)).unwrap();
    assert_eq!((bare.topic(), bare.args), ("do.lamp".into(), String::new()), "a word of the owner, without a body");
    assert_eq!(Cmd::of(&sig("twitch.chat".into(), Value::Null)), None);
}

fn signal() -> Signal {
    Signal { n: 1, at: 0, topic: String::new(), from: "x".into(), re: None, root: 1, depth: 0, body: Value::Null }
}

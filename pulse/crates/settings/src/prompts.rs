//! `prompts.toml`: what Claude is told. The file is the only home of these texts, and the program has a copy of it for
//! whoever has none. Which of them go into a request is decided where the request is made.

use crate::system::lay_over;
use pulse_core::secret::explain;
use serde::Deserialize;
use std::sync::OnceLock;
use toml::{Table, Value};

pub const FILE: &str = "prompts.toml";
const SHIPPED: &str = include_str!("../../../prompts.toml");

#[derive(Debug, Deserialize)]
pub struct Prompts {
    pub persona: Persona,
    pub answer: Answer,
    pub memory: Memory,
    pub recap: Recap,
    pub tidy: Tidy,
    pub jobs: Jobs,
    pub session: Session,
    pub task: Task,
}

#[derive(Debug, Deserialize)]
pub struct Persona {
    pub who: String,
    pub mood: String,
    pub now: String,
    pub languages: String,
}

#[derive(Debug, Deserialize)]
pub struct Answer {
    pub others: String,
    pub host: String,
    pub viewer: String,
    pub private_life: String,
    pub one_sentence: String,
    pub two_sentences: String,
    pub three_sentences: String,
    pub four_sentences: String,
}

#[derive(Debug, Deserialize)]
pub struct Memory {
    pub past: String,
    pub recalled: String,
    pub look_up: String,
    pub search: String,
}

#[derive(Debug, Deserialize)]
pub struct Recap {
    pub rules: String,
    pub notes: String,
}

#[derive(Debug, Deserialize)]
pub struct Tidy {
    pub rules: String,
}

#[derive(Debug, Deserialize)]
pub struct Jobs {
    pub known: String,
    pub pick: String,
    pub issue: String,
}

#[derive(Debug, Deserialize)]
pub struct Session {
    pub who: String,
    pub rules: String,
}

#[derive(Debug, Deserialize)]
pub struct Task {
    pub who: String,
    pub only_issue: String,
    pub only_pull_request: String,
    pub skill: String,
    pub named_skill: String,
}

impl Prompts {
    fn parse(text: &str) -> Result<Self, String> {
        let own: Table = toml::from_str(text).map_err(|e| explain(text, &e))?;
        let shipped: Table = toml::from_str(SHIPPED).expect("a test reads it");
        let mut all = shipped.clone();
        // A file from before an update lacks what is new, and gets it from the copy.
        lay_over(&mut all, own, "")?;
        for (table, texts) in &mut all {
            for (name, text) in texts.as_table_mut().into_iter().flatten() {
                let Value::String(text) = text else { return Err(format!("[{table}] `{name}` must be a text")) };
                let mut known = shipped[table][name].as_str().map(blanks).unwrap_or_default();
                // One that is there twice is told once.
                known.dedup();
                if let Some(other) = blanks(text).iter().find(|blank| !known.contains(blank)) {
                    let known: Vec<String> = known.iter().map(|blank| format!("{{{blank}}}")).collect();
                    let known = if known.is_empty() { "none".into() } else { known.join(", ") };
                    return Err(format!(
                        "[{table}] `{name}` has {{{other}}}, which Pulse cannot fill in. It has: {known}"
                    ));
                }
                *text = unwrapped(text);
            }
        }
        Value::Table(all).try_into().map_err(|e: toml::de::Error| e.message().to_string())
    }
}

/// Lines are broken to be read in an editor, so a break is a space. An empty line stays, and so does the break before an
/// item of a list.
fn unwrapped(text: &str) -> String {
    let mut whole = String::new();
    for line in text.trim().lines().map(str::trim) {
        if line.is_empty() || line.starts_with("- ") {
            whole.push('\n');
        } else if !whole.is_empty() && !whole.ends_with('\n') {
            whole.push(' ');
        }
        whole += line;
        if line.is_empty() {
            whole.push('\n');
        }
    }
    whole
}

/// The first word in braces of a text: what is before it, the word, and what is after it. Other braces are only braces.
fn blank(text: &str) -> Option<(&str, &str, &str)> {
    text.match_indices('{').find_map(|(at, _)| {
        let (name, rest) = text[at + 1..].split_once('}')?;
        let is_name = !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_');
        is_name.then_some((&text[..at], name, rest))
    })
}

fn blanks(mut text: &str) -> Vec<&str> {
    let mut names = vec![];
    while let Some((_, name, rest)) = blank(text) {
        names.push(name);
        text = rest;
    }
    names
}

/// Puts the values where their names are. What is in a value stays as it is, also if it looks like a name in braces.
pub fn fill(mut text: &str, values: &[(&str, &str)]) -> String {
    let mut whole = String::new();
    while let Some((before, name, rest)) = blank(text) {
        whole += before;
        match values.iter().find(|(of, _)| *of == name) {
            Some((_, value)) => whole += value,
            None => whole += &format!("{{{name}}}"),
        }
        text = rest;
    }
    whole + text
}

/// One text after the other, without those that are empty.
pub fn join<T: AsRef<str>>(texts: impl IntoIterator<Item = T>) -> String {
    let mut whole = String::new();
    for text in texts {
        let text = text.as_ref();
        if !whole.is_empty() && !text.is_empty() {
            whole.push(' ');
        }
        whole += text;
    }
    whole
}

static PROMPTS: OnceLock<Prompts> = OnceLock::new();

/// Takes the owner's file. Call it before anything looks at a text.
pub fn open(text: &str) -> Result<(), String> {
    let prompts = Prompts::parse(text).map_err(|why| format!("{FILE}: {why}"))?;
    PROMPTS.set(prompts).map_err(|_| format!("{FILE} was read too late, which is a mistake in Pulse"))
}

pub fn get() -> &'static Prompts {
    PROMPTS.get_or_init(|| Prompts::parse(SHIPPED).unwrap_or_else(|e| panic!("{FILE}: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_file_leaves_out_stays_and_an_empty_text_is_none() {
        let own = Prompts::parse("[answer]\nhost = '''\nBe bold.\nWrite {length}.\n'''\nprivate_life = ''").unwrap();
        assert_eq!((own.answer.host.as_str(), own.answer.private_life.as_str()), ("Be bold. Write {length}.", ""));
        assert_eq!(own.answer.viewer, Prompts::parse(SHIPPED).unwrap().answer.viewer);
        assert_eq!(join(["a", "", "b"]), "a b");
        assert_eq!(join(["", "b", ""]), "b");
    }

    #[test]
    fn a_line_break_is_a_space_but_paragraphs_and_lists_stay() {
        assert_eq!(
            unwrapped("\r\none\r\n  two\r\n\r\nthree\n- a\n- b\n  goes on\n"),
            "one two\n\nthree\n- a\n- b goes on"
        );
    }

    #[test]
    fn a_value_is_never_filled_in_again() {
        let values = [("name", "{character}"), ("character", "a tease")];
        assert_eq!(
            fill("{name} is {character}, {\"a\": {name}} {", &values),
            "{character} is a tease, {\"a\": {character}} {"
        );
    }

    #[test]
    fn a_text_that_cannot_work_is_named() {
        for (text, says) in [
            (
                "[answer]\nhost = 'Hi {nmae}'",
                "[answer] `host` has {nmae}, which Pulse cannot fill in. It has: {length}",
            ),
            ("[tidy]\nrules = '{name}'", "It has: {most}"),
            ("[memory]\npast = '{name}'", "It has: none"),
            ("[answer]\nhost = 3", "[answer] `host` must be a text"),
            ("[answer]\nhots = ''", "there is no `answer.hots`. There are: "),
            ("answer = ''", "write [answer]"),
            ("[answer]\nhost = ", "line 2"),
        ] {
            let why = Prompts::parse(text).unwrap_err();
            assert!(why.contains(says), "{text}: {why}");
        }
    }
}

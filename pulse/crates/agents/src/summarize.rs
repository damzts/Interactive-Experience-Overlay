//! The request and how its reply is read.

use crate::{
    claude::{Ask, ask, mood, moods, speaking_as, unhurried},
    watch::Teller,
};
use anthropic::Client;
use pulse_settings::{
    cast::Persona,
    config::Model,
    prompts::{self, fill, join},
    system,
    text::shortened,
};
use pulse_wire::persona::Mood;
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
struct Answer {
    summary: String,
    #[serde(default, deserialize_with = "mood")]
    mood: Mood,
    #[serde(default)]
    notes: Vec<Noted>,
}

/// Something worth remembering, and the numbers of what it was made from.
#[derive(Debug, Clone, Deserialize, PartialEq)]
pub struct Noted {
    pub text: String,
    #[serde(default)]
    pub from: Vec<Value>,
}

#[derive(Debug, PartialEq)]
pub struct Summary {
    pub summary: String,
    pub mood: Mood,
    /// For later streams. Not filtered yet, and mostly none.
    pub notes: Vec<Noted>,
}

/// `past` is whether the request has a block of what she remembers.
pub(crate) fn system(persona: &Persona, remember: bool, past: bool) -> String {
    let told = prompts::get();
    let only = |on: bool, text: &'static str| if on { text } else { "" };
    let limits = system::get();
    let recap = fill(&told.recap.rules, &[("letters", &(limits.chat.recap_letters - 10).to_string())]);
    let notes = fill(only(remember, &told.recap.notes), &[("most", &limits.memory.recap_notes.to_string())]);
    let rules = [recap.as_str(), &notes, only(past, &told.memory.past)];
    speaking_as(persona, &join(rules))
}

pub(crate) fn request<'a>(model: Model, remember: bool, system: &'a str, block: &'a str) -> Ask<'a> {
    let mut schema = json!({
        "type": "object",
        "properties": {
            "summary": {"type": "string"},
            "mood": moods(),
        },
        "required": ["summary", "mood"],
        "additionalProperties": false,
    });
    if remember {
        let note = json!({
            "type": "object",
            "properties": {"text": {"type": "string"}, "from": {"type": "array", "items": {"type": "integer"}}},
            "required": ["text", "from"],
            "additionalProperties": false,
        });
        schema["properties"]["notes"] = json!({"type": "array", "items": note});
        schema["required"] = json!(["summary", "mood", "notes"]);
    }
    Ask {
        model,
        system,
        data: block,
        schema,
        max_tokens: system::get().claude.recap_tokens,
        limit: unhurried(),
        tool: None,
    }
}

/// Source-side filter on the way out: what the model wrote is held to the same rules
/// as what a viewer wrote.
fn filtered(answer: Answer, deny: &[String]) -> Result<Summary, String> {
    let summary = shortened(&answer.summary, deny, system::get().chat.recap_letters)
        .map_err(|why| format!("the summary was not said: {why}"))?;
    Ok(Summary { summary, mood: answer.mood, notes: answer.notes })
}

/// The recap and what the call cost. A failed call may still have been billed.
pub(crate) async fn summarize(
    client: &Client,
    request: Ask<'_>,
    deny: &[String],
    teller: &Teller,
) -> (Result<Summary, String>, u64) {
    let (answer, cost) = ask::<Answer>(client, request, teller).await;
    (answer.and_then(|answer| filtered(answer, deny)), cost)
}

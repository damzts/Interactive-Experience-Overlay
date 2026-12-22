//! Keys and tokens, and errors about a file that holds some. The hub's window may be on
//! stream, so neither ever shows a value.

use serde::Deserialize;
use std::fmt;

/// A key or token. Printing it shows `***`; [`Secret::reveal`] is the only way to the value.
#[derive(Clone, Default, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    /// The value, or `None` while it is left empty.
    pub fn reveal(&self) -> Option<&str> {
        Some(self.0.as_str()).filter(|s| !s.is_empty())
    }
}

impl From<String> for Secret {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// What is wrong with a file and where. TOML's own text quotes the line, value included.
pub fn explain(text: &str, error: &toml::de::Error) -> String {
    let said = error.message();
    // These name the value first: `invalid type: string "...", expected a number`.
    let names_value = ["invalid type", "invalid value", "invalid length", "unknown variant"];
    let why = match said.rsplit_once(", expected ") {
        Some((_, expected)) if names_value.iter().any(|n| said.starts_with(n)) => format!("expected {expected}"),
        _ => said.into(),
    };
    match error.span() {
        Some(span) => format!("line {}: {why}", text[..span.start.min(text.len())].matches('\n').count() + 1),
        None => why,
    }
}

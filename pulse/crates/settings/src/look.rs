//! How a persona and its captions look on the page. No node is told, because a fact never says how it looks.

use crate::cast::Cast;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Look {
    /// Where it comes on, in turn. Without any it is always where `world.toml` puts it.
    pub comes_from: Vec<Side>,
    pub moves: Moves,
    /// Without one it is that of the theme for its place in the cast.
    pub color: Option<Color>,
    pub caption: Caption,
    pub words: Words,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    Right,
    Left,
    BottomRight,
    BottomLeft,
    TopRight,
    TopLeft,
}

/// What the picture does while it talks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Moves {
    Still,
    #[default]
    Bob,
    Sway,
    Bounce,
    Float,
    Shake,
    Glitch,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Caption {
    /// Each theme has one of its own.
    #[default]
    Theme,
    Plain,
    Bubble,
    Card,
    Neon,
    Tape,
    Glitch,
}

/// How the words come.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Words {
    Still,
    #[default]
    Rise,
    Pop,
    Drop,
    Type,
    Wave,
    Shake,
}

/// `#rrggbb`, and nothing else, because it goes into a style of the page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Color(String);

impl TryFrom<String> for Color {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let digits = text.strip_prefix('#').unwrap_or_default();
        let is_color = digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit());
        if is_color { Ok(Self(text)) } else { Err("a color is # and six digits, like \"#ff5a5a\"") }
    }
}

impl From<Color> for String {
    fn from(color: Color) -> Self {
        color.0
    }
}

/// The look of each persona by its id, as the page is told.
pub fn looks(cast: &Cast) -> BTreeMap<&str, &Look> {
    cast.personas().iter().map(|persona| (persona.id.as_str(), &persona.look)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_look_that_the_page_does_not_know_is_refused() {
        let read = |text: &str| toml::from_str::<Look>(text).map_err(|e| e.to_string());
        assert_eq!(read("").unwrap(), Look::default());
        for (text, says) in [
            ("comes_from = ['middle']", "`top-left`"),
            ("caption = 'cloud'", "`bubble`"),
            ("color = 'red'", "six digits"),
            ("color = '#12345é'", "six digits"),
            ("color = '#fff;}'", "six digits"),
            ("colour = '#ffffff'", "`color`"),
        ] {
            let why = read(text).unwrap_err();
            assert!(why.contains(says), "{text}: {why}");
        }
    }

    #[test]
    fn the_page_is_told_the_words_of_the_file() {
        let look: Look =
            toml::from_str("comes_from = ['top-left', 'right']\ncolor = '#ff5a5a'\nwords = 'wave'").unwrap();
        let told = json!({"comes_from": ["top-left", "right"], "moves": "bob", "color": "#ff5a5a", "caption": "theme",
            "words": "wave"});
        assert_eq!(json!(look), told);
    }
}

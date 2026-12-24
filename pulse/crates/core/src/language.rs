//! The languages that Pulse's own texts are written in.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    /// As the owner may write it in `languages`, in either language or as a code.
    pub fn named(name: &str) -> Option<Self> {
        let name = name.trim().to_lowercase();
        let is = |starts: &[&str]| starts.iter().any(|s| name.starts_with(s));
        match name.as_str() {
            "en" => Some(Self::English),
            "es" => Some(Self::Spanish),
            _ if is(&["english", "inglés", "ingles", "en-"]) => Some(Self::English),
            _ if is(&["spanish", "español", "espanol", "castellano", "es-"]) => Some(Self::Spanish),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::Spanish => "es",
        }
    }

    /// The first of these that there are texts in. English if there is none.
    pub fn first_of(names: &[String]) -> Self {
        names.iter().find_map(|name| Self::named(name)).unwrap_or_default()
    }
}

impl TryFrom<String> for Language {
    type Error = &'static str;

    fn try_from(name: String) -> Result<Self, Self::Error> {
        Self::named(&name).ok_or(
            "`language` is \"English\" or \"Spanish\". For a line in another one, leave it out and say in `who` whose it is",
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_language_with_texts_is_used() {
        let first = |names: &[&str]| Language::first_of(&names.iter().map(|n| n.to_string()).collect::<Vec<_>>());
        for spanish in
            [&["Spanish", "English"][..], &["Español"], &["Japanese", "spanish (Mexico)"], &["es-HN"], &["es"]]
        {
            assert_eq!(first(spanish), Language::Spanish, "{spanish:?}");
        }
        for english in [&[][..], &["English", "Spanish"], &["Japanese"], &["Estonian"]] {
            assert_eq!(first(english), Language::English, "{english:?}");
        }
    }
}

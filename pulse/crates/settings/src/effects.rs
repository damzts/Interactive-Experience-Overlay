//! What can happen in the world. `world/effects.toml` is the one list, so that a new effect needs no
//! change here.

use crate::{Language, own};
use pulse_wire::world::By;
use serde::Deserialize;
use std::{collections::BTreeSet, sync::LazyLock};

/// From this length on an effect is a long one, and only one of those is on at a time.
pub(crate) const LONG_SECONDS: u64 = 30;
/// A vote takes one digit.
const MOST_ANSWERS: usize = 9;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// Also of its file in `world/effects/`.
    pub name: String,
    english: Words,
    spanish: Words,
    pub seconds: u64,
    /// The least time from its end until it may come again.
    pub rest_seconds: u64,
    pub by: Vec<By>,
    /// Only the owner sets it.
    #[serde(skip)]
    pub least: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    /// What viewers see and hear.
    called: String,
    /// What the host can say to bring it.
    say: Vec<String>,
}

impl Effect {
    pub fn called(&self, language: Language) -> &str {
        match language {
            Language::English => &self.english.called,
            Language::Spanish => &self.spanish.called,
        }
    }

    /// Everything that the host can say for it, in both languages.
    pub fn phrases(&self) -> impl Iterator<Item = &str> {
        self.english.say.iter().chain(&self.spanish.say).map(String::as_str)
    }

    /// Whether an event of this size may bring it.
    pub fn is_for(&self, size: Option<u32>) -> bool {
        size.zip(self.least).is_none_or(|(size, least)| size >= least)
    }

    pub fn is_long(&self) -> bool {
        self.seconds >= LONG_SECONDS
    }

    fn check(&self) -> Result<(), String> {
        let named = !self.name.is_empty() && self.name.chars().all(|c| c.is_ascii_lowercase());
        let worded = [&self.english, &self.spanish].iter().all(|w| !w.called.is_empty());
        if !named || !worded || self.seconds < 1 {
            return Err(format!(
                "{:?} needs a `name` of small letters, `called` in both languages, and `seconds`",
                self.name
            ));
        }
        Ok(())
    }
}

/// Those that this trigger may bring, in the order of the list.
pub fn open_to(effects: &[Effect], by: By) -> Vec<Effect> {
    effects.iter().filter(|effect| effect.by.contains(&by)).cloned().collect()
}

pub(crate) fn parse(text: &str) -> Result<Vec<Effect>, String> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct List {
        effect: Vec<Effect>,
    }
    let effects = toml::from_str::<List>(text).map_err(|e| e.to_string())?.effect;
    effects.iter().try_for_each(Effect::check)?;
    if effects.iter().map(|effect| &effect.name).collect::<BTreeSet<_>>().len() < effects.len() {
        return Err("two effects have the same name".into());
    }
    fits_a_vote(&effects)?;
    Ok(effects)
}

pub(crate) fn fits_a_vote(effects: &[Effect]) -> Result<(), String> {
    if open_to(effects, By::Vote).len() > MOST_ANSWERS {
        return Err(format!("chat can vote on at most {MOST_ANSWERS} effects, with those of Pulse"));
    }
    Ok(())
}

/// Those that come with Pulse. The list is part of the program, like the page that draws them.
pub(crate) fn shipped() -> Vec<Effect> {
    parse(include_str!("../../../world/effects.toml")).unwrap_or_else(|e| panic!("world/effects.toml: {e}"))
}

/// Every effect there is, those of the owner last.
pub fn all() -> &'static [Effect] {
    static ALL: LazyLock<Vec<Effect>> = LazyLock::new(|| [shipped(), own::get().effects.clone()].concat());
    &ALL
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "[[effect]]\nname = 'snow'\nenglish = { called = 'snow', say = ['let it snow'] }\n\
                       spanish = { called = 'nieve', say = [] }\nseconds = 9\nrest_seconds = 0\nby = ['host']\n";

    #[test]
    fn an_entry_says_all_there_is_to_know_of_an_effect() {
        let snow = parse(ONE).unwrap().remove(0);
        assert_eq!((snow.called(Language::English), snow.called(Language::Spanish)), ("snow", "nieve"));
        assert_eq!(snow.phrases().collect::<Vec<_>>(), ["let it snow"]);
        assert!(!snow.is_long() && open_to(&[snow], By::Vote).is_empty());
    }

    #[test]
    fn a_list_that_cannot_work_says_why() {
        for (text, says) in [
            (ONE.repeat(2), "same name"),
            (ONE.replace("'snow'\nenglish", "'../snow'\nenglish"), "small letters"),
            (ONE.replace("'nieve'", "''"), "both languages"),
            (ONE.replace("['host']", "['cat']"), "`host`, `viewer`"),
            (ONE.replace("seconds = 9", "secs = 9"), "secs"),
            (
                ('a'..='j')
                    .map(|c| ONE.replace("name = 'snow'", &format!("name = '{c}'")).replace("host", "vote"))
                    .collect(),
                "at most 9",
            ),
        ] {
            let why = parse(&text).unwrap_err();
            assert!(why.contains(says), "{why}");
        }
    }

    #[test]
    fn the_list_of_the_page_is_read() {
        assert!(!all().is_empty());
        assert!(open_to(all(), By::Viewer).is_empty(), "only the owner opens one to viewers");
    }
}

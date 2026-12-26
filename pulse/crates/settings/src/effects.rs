//! What can happen in the world. `world/effects.toml` is the one list, so that a new effect needs no
//! change here.

use crate::{Language, own, words::fold};
use pulse_wire::world::By;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

/// From this length on an effect is a long one, and only one of those is on at a time.
pub(crate) const LONG_SECONDS: u64 = 30;
/// A vote takes one digit.
const MOST_ANSWERS: usize = 9;

/// How the pictures of an effect go over the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Moves {
    Falls,
    Rises,
    Crosses,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Effect {
    /// Also of its file in `world/effects/`, if it is not made of `pictures`.
    pub name: String,
    /// What viewers see and hear.
    english: String,
    spanish: String,
    pub seconds: u64,
    /// The least time from its end until it may come again.
    pub rest_seconds: u64,
    pub by: Vec<By>,
    /// Files of the owner in `media`, in place of a file that draws.
    #[serde(default)]
    pub pictures: Vec<String>,
    /// Only with `pictures`.
    pub moves: Option<Moves>,
    /// Only the owner sets it.
    #[serde(skip)]
    pub least: Option<u32>,
}

impl Effect {
    pub fn called(&self, language: Language) -> &str {
        match language {
            Language::English => &self.english,
            Language::Spanish => &self.spanish,
        }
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
        let worded = !self.english.is_empty() && !self.spanish.is_empty();
        if !named || !worded || self.seconds < 1 {
            return Err(format!(
                "{:?} needs a `name` of small letters, what it is called in `english` and `spanish`, and `seconds`",
                self.name
            ));
        }
        match (self.pictures.is_empty(), self.moves) {
            (false, None) => Err(format!("{:?} has `pictures`, so it needs `moves` too", self.name)),
            (true, Some(_)) => Err(format!("{:?} has `moves`, which is only for `pictures`", self.name)),
            _ => Ok(()),
        }
    }
}

/// What the page has to know to draw those that are made of pictures, by name.
pub fn drawn<'a>(effects: &'a [Effect]) -> BTreeMap<&'a str, impl Serialize + use<'a>> {
    #[derive(Serialize)]
    struct Drawn<'a> {
        pictures: &'a [String],
        moves: Moves,
        seconds: u64,
        long: bool,
    }
    let one = |effect: &'a Effect| {
        let drawn =
            Drawn { pictures: &effect.pictures, moves: effect.moves?, seconds: effect.seconds, long: effect.is_long() };
        Some((effect.name.as_str(), drawn))
    };
    effects.iter().filter_map(one).collect()
}

/// Those that this trigger may bring, in the order of the list.
pub fn open_to(effects: &[Effect], by: By) -> Vec<Effect> {
    effects.iter().filter(|effect| effect.by.contains(&by)).cloned().collect()
}

/// The one with this name, in any of the languages: `!effect rain`, `!effect lluvia`.
pub fn named<'a>(effects: &'a [Effect], name: &str) -> Option<&'a Effect> {
    let folded = |text: &str| text.split_whitespace().map(fold).collect::<Vec<_>>();
    let is = |effect: &&Effect| {
        [&effect.name, effect.called(Language::English), effect.called(Language::Spanish)]
            .iter()
            .any(|called| folded(called) == folded(name))
    };
    effects.iter().find(is)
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

    const ONE: &str = "[[effect]]\nname = 'snow'\nenglish = 'snow'\nspanish = 'nieve'\n\
                       seconds = 9\nrest_seconds = 0\nby = ['host']\n";

    #[test]
    fn an_entry_says_all_there_is_to_know_of_an_effect() {
        let snow = parse(ONE).unwrap().remove(0);
        assert_eq!((snow.called(Language::English), snow.called(Language::Spanish)), ("snow", "nieve"));
        assert!(!snow.is_long() && open_to(&[snow], By::Vote).is_empty());
    }

    #[test]
    fn an_effect_is_known_by_its_name_in_any_language() {
        for effect in all() {
            for name in [&effect.name, effect.called(Language::English), effect.called(Language::Spanish)] {
                assert_eq!(named(all(), &format!(" {name}.")), Some(effect));
            }
        }
        assert_eq!(named(all(), ""), None);
        assert_eq!(named(all(), "rain tomorrow"), None);
    }

    #[test]
    fn a_list_that_cannot_work_says_why() {
        for (text, says) in [
            (ONE.repeat(2), "same name"),
            (ONE.replace("'snow'\nenglish", "'../snow'\nenglish"), "small letters"),
            (ONE.replace("'nieve'", "''"), "`english` and `spanish`"),
            (ONE.replace("['host']", "['cat']"), "`host`, `viewer`"),
            (ONE.replace("seconds = 9", "secs = 9"), "secs"),
            (format!("{ONE}pictures = ['a.png']\n"), "needs `moves`"),
            (format!("{ONE}moves = 'falls'\n"), "only for `pictures`"),
            (format!("{ONE}pictures = ['a.png']\nmoves = 'hops'\n"), "`falls`, `rises`"),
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
    fn the_page_hears_only_of_effects_that_are_made_of_pictures() {
        let two = format!("{ONE}{}pictures = ['a/b.png']\nmoves = 'rises'\n", ONE.replace("snow", "hearts"));
        assert_eq!(
            serde_json::json!(drawn(&parse(&two).unwrap())),
            serde_json::json!({
                "hearts": { "pictures": ["a/b.png"], "moves": "rises", "seconds": 9, "long": false }
            })
        );
    }

    #[test]
    fn the_list_of_the_page_is_read() {
        assert!(!all().is_empty());
        assert!(open_to(all(), By::Viewer).is_empty(), "only the owner opens one to viewers");
    }
}

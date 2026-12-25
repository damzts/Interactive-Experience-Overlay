//! What the personas say without a model: the host's lines for when it is quiet and for what
//! happens on Twitch, and built-in ones for the events that the host wrote none for. Whoever
//! speaks picks among the lines that it may say. The pick is seeded, so a logged seed replays the
//! same choices.

use crate::{built_in::BUILT_IN, mouth::MAX_CHARS};
use pulse_link::rng::Rng;
use pulse_settings::{
    Given, Language,
    cast::{Cast, Persona, Who},
    effects,
};
use pulse_wire::{persona::Mood, twitch::Alert};
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap};

/// Twitch's own limit.
pub(crate) const NAME_CHARS: usize = 25;

/// What a line is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Event {
    Follow,
    /// A crowd of followers, who are a number and have no names.
    Follows,
    Sub,
    Resub,
    Gift,
    Gifts,
    Raid,
    /// What is added when more than one thing happened.
    Also,
}

impl From<Alert> for Event {
    fn from(alert: Alert) -> Self {
        match alert {
            Alert::Follow => Self::Follow,
            Alert::Sub => Self::Sub,
            Alert::Resub => Self::Resub,
            Alert::Gift => Self::Gift,
            Alert::Gifts => Self::Gifts,
            Alert::Raid => Self::Raid,
        }
    }
}

impl Event {
    /// What a line about it may leave a place for.
    fn places(self) -> &'static [&'static str] {
        match self {
            Self::Follow | Self::Sub => &["name"],
            Self::Follows => &["count"],
            Self::Resub => &["name", "months"],
            Self::Gift => &["name", "to"],
            Self::Gifts | Self::Raid => &["name", "count"],
            Self::Also => &["names"],
        }
    }

    fn mood(self) -> Mood {
        match self {
            Self::Gifts | Self::Raid => Mood::Excited,
            _ => Mood::Happy,
        }
    }
}

/// What goes in a place of a line. Nothing stands for somebody whose name is not said.
pub(crate) type Word = (&'static str, Option<String>);

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Phrase {
    text: String,
    /// Anybody may say it without one.
    language: Option<Language>,
    /// Everybody, if it is empty.
    #[serde(default)]
    who: Who,
    /// Without one it is for when it is quiet.
    event: Option<Event>,
    mood: Option<Mood>,
    /// What happens in the world when it is said, by its name in `world/effects.toml`.
    effect: Option<String>,
}

impl Phrase {
    fn is_for(&self, persona: &Persona) -> bool {
        let who = self.who.ids();
        self.language.is_none_or(|language| persona.speaks(language)) && (who.is_empty() || who.contains(&persona.id))
    }

    /// Refuses a line that could not be said, so a typo shows at the start and not on stream.
    fn check(&self) -> Result<(), String> {
        let (text, places) = (&self.text, self.event.map_or(&[][..], Event::places));
        let longest: Vec<_> = places.iter().map(|place| (*place, "x".repeat(NAME_CHARS))).collect();
        let Some(filled) = fill(text, &longest) else {
            let may: Vec<_> = places.iter().map(|place| format!("{{{place}}}")).collect();
            return Err(match self.event {
                Some(event) => format!("a line for {event:?} may only use {}: {text:?}", may.join(" and ")),
                None => format!("a line without `event` has no names or numbers to fill in: {text:?}"),
            });
        };
        if filled.chars().count() > MAX_CHARS {
            return Err(format!("this line is too long to say, with a long name in it if it has one: {text:?}"));
        }
        if let Some(effect) = &self.effect {
            let names: Vec<_> = effects::all().iter().map(|effect| effect.name.as_str()).collect();
            if !names.contains(&effect.as_str()) {
                return Err(format!("{effect:?} is no effect. There are: {}. The line is {text:?}", names.join(", ")));
            }
            if self.event.is_some() {
                return Err(format!(
                    "a line for an event has no `effect`, because [effects.{effect}] in world.toml says what an event \
                     brings: {text:?}"
                ));
            }
        }
        Ok(())
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    #[serde(default = "half_hour")]
    cooldown_minutes: u64,
    /// How often each mood comes up when it is quiet. Unlisted moods weigh 1, and 0 silences one.
    #[serde(default)]
    weights: HashMap<Mood, u32>,
    #[serde(default, rename = "line")]
    lines: Vec<Phrase>,
    /// Where the lines for events were before. It is read only to say what to change.
    events: Option<toml::Value>,
}

fn half_hour() -> u64 {
    30
}

/// The old table with the lines for events, as the lines to put in its place.
fn moved(events: &toml::Value) -> String {
    let (mut lines, mut more) = (String::new(), vec![]);
    for (event, texts) in events.as_table().into_iter().flatten() {
        match texts.as_array() {
            _ if event == "someone" => more.push("Leave out `someone`. It is built in.".into()),
            Some(texts) if texts.is_empty() && ["follows", "also"].contains(&event.as_str()) => {
                more.push(format!("Leave out `{event} = []`. It has built-in lines that cannot be turned off alone."));
            }
            Some(texts) if texts.is_empty() => {
                more.push(format!("For `{event} = []`, put `on = false` in a table [events.{event}] in pulse.toml."));
            }
            texts => texts.into_iter().flatten().for_each(|text| {
                lines += &format!("\n[[line]]\nevent = \"{event}\"\ntext = {text}\n");
            }),
        }
    }
    if !lines.is_empty() {
        more.insert(0, format!("Put these lines there. `language` and `who` in each are up to you:\n{lines}"));
    }
    format!("the table [events] is gone from this file, so delete it. {}", more.join("\n"))
}

/// Puts the words in their `{places}`, in one pass, so a name cannot bring a place of its own.
fn fill(line: &str, words: &[(&str, String)]) -> Option<String> {
    let mut parts = line.split('{');
    let mut out = parts.next()?.to_string();
    for part in parts {
        let (key, rest) = part.split_once('}')?;
        out += &words.iter().find(|(k, _)| *k == key)?.1;
        out += rest;
    }
    Some(out)
}

/// A line that is ready to be said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub text: String,
    pub mood: Mood,
    pub language: Language,
    /// What it brings when it is said.
    pub effect: Option<String>,
}

#[derive(Clone)]
pub struct Phrasebook {
    cast: Cast,
    lines: Vec<Phrase>,
    /// When each line was said last.
    said: Vec<Option<u64>>,
    weights: HashMap<Mood, u32>,
    cooldown_ms: u64,
    rng: Rng,
}

impl Phrasebook {
    /// The host's lines from `file`. A demo has only the built-in ones.
    pub fn open(given: Given, file: &str, cast: &Cast) -> Result<Self, String> {
        if given.demo {
            return Self::parse("", cast, given.seed);
        }
        let path = given.home.join(file);
        let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Self::parse(&text, cast, given.seed).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn parse(text: &str, cast: &Cast, seed: u64) -> Result<Self, String> {
        let file: File = toml::from_str(text).map_err(|e| e.to_string())?;
        if let Some(events) = &file.events {
            return Err(moved(events));
        }
        file.lines.iter().try_for_each(Phrase::check)?;
        let mut lines = file.lines;
        lines.extend(built_in(&lines, cast));
        Ok(Self {
            cast: cast.clone(),
            said: vec![None; lines.len()],
            lines,
            weights: file.weights,
            cooldown_ms: file.cooldown_minutes.saturating_mul(60_000),
            rng: Rng::new(seed),
        })
    }

    fn weight(&self, line: &Phrase) -> u64 {
        self.weights.get(&line.mood.unwrap_or_default()).copied().unwrap_or(1).into()
    }

    /// The places in `lines` of what this persona may say.
    fn of(&self, persona: &Persona, event: Option<Event>) -> Vec<usize> {
        let fits = |line: &Phrase| line.event == event && line.is_for(persona);
        (0..self.lines.len()).filter(|&i| fits(&self.lines[i])).collect()
    }

    /// Whether this persona ever has something to say when it is quiet.
    pub fn is_for(&self, persona: &Persona) -> bool {
        self.of(persona, None).into_iter().any(|i| self.weight(&self.lines[i]) > 0)
    }

    /// Whoever has lines here and is not on stream.
    pub fn absent(&self) -> BTreeSet<&str> {
        let here = |id: &str| self.cast.personas().iter().any(|persona| persona.id == id);
        self.lines.iter().flat_map(|line| line.who.ids()).map(String::as_str).filter(|id| !here(id)).collect()
    }

    /// A rested line of this persona for when it is quiet, picked by the weight of its mood.
    /// Nothing when all of them are still resting. Nobody named is the main persona.
    pub fn quiet(&mut self, persona: Option<&str>, now: u64) -> Option<Said> {
        let persona = self.cast.get(persona);
        let rested = |i: &usize| self.said[*i].is_none_or(|at| now.saturating_sub(at) >= self.cooldown_ms);
        let ready = self.of(persona, None).into_iter().filter(rested);
        let ready: Vec<(usize, u64)> = ready.map(|i| (i, self.weight(&self.lines[i]))).collect();
        let total: u64 = ready.iter().map(|(_, w)| w).sum();
        if total == 0 {
            return None;
        }
        let mut roll = self.rng.range(0, total);
        let (i, _) = ready.into_iter().find(|&(_, w)| roll.checked_sub(w).map(|rest| roll = rest).is_none())?;
        self.said[i] = Some(now);
        let Phrase { text, mood, language, effect, .. } = self.lines[i].clone();
        let language = language.unwrap_or(persona.language());
        Some(Said { text, mood: mood.unwrap_or_default(), language, effect })
    }

    /// A line of this persona about `event`, in `language` if one is given. There always is one,
    /// because the built-in lines fill every gap.
    pub(crate) fn about(
        &mut self,
        event: Event,
        words: &[Word],
        persona: Option<&str>,
        language: Option<Language>,
    ) -> Option<Said> {
        let persona = self.cast.get(persona);
        let mut lines = self.of(persona, Some(event));
        lines.retain(|&i| self.lines[i].language.is_none_or(|own| language.is_none_or(|wanted| own == wanted)));
        let line = &self.lines[*lines.get(self.rng.range(0, lines.len() as u64) as usize)?];
        let language = line.language.or(language).unwrap_or(persona.language());
        let someone = match language {
            Language::English => "someone",
            Language::Spanish => "alguien",
        };
        let word = |(place, word): &Word| (*place, word.clone().unwrap_or(someone.into()));
        let text = fill(&line.text, &words.iter().map(word).collect::<Vec<_>>())?;
        Some(Said { text, mood: line.mood.unwrap_or(event.mood()), language, effect: None })
    }
}

/// The built-in lines, each for those who have none of the host's for that event and language.
fn built_in(own: &[Phrase], cast: &Cast) -> Vec<Phrase> {
    let mut lines = vec![];
    for (event, language, texts) in BUILT_IN {
        let covers = |line: &Phrase| line.event == Some(event) && line.language.is_none_or(|own| own == language);
        let has_own = |persona: &Persona| own.iter().any(|line| covers(line) && line.is_for(persona));
        let without = cast.personas().iter().filter(|persona| persona.speaks(language) && !has_own(persona));
        let who: Vec<String> = without.map(|persona| persona.id.clone()).collect();
        // A line that names nobody would be for everybody.
        if !who.is_empty() {
            lines.extend(texts.map(|text| Phrase {
                text: text.into(),
                language: Some(language),
                who: who.clone().into(),
                event: Some(event),
                mood: None,
                effect: None,
            }));
        }
    }
    lines
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pulse_settings::cast::Shared;

    const BOOK: &str = "cooldown_minutes = 1\nweights = { happy = 9, sad = 0 }\n\
        line = [{ text = 'a' }, { text = 'b', mood = 'happy' }, { text = 'c', mood = 'sad' }]";

    /// Personas with their languages. The first is the main one.
    pub(crate) fn cast(of: &[(&str, &[&str])]) -> Cast {
        let personas = of.iter().map(|(id, languages)| Persona {
            languages: languages.iter().map(|l| l.to_string()).collect(),
            ..Persona::new(id, id, "a tease")
        });
        Cast::new(Shared { main: Some(of[0].0.into()), ..Shared::default() }, personas.collect()).unwrap()
    }

    /// Ene speaks Spanish and English, Kaz only Spanish, and Ana did not say.
    fn three() -> Cast {
        cast(&[("ene", &["Spanish", "English"]), ("kaz", &["Spanish"]), ("ana", &[])])
    }

    fn run(seed: u64, times: u64) -> Vec<String> {
        let mut book = Phrasebook::parse(BOOK, &three(), seed).unwrap();
        (0..times).map(|i| book.quiet(None, i * 60_000).unwrap().text).collect()
    }

    /// Everything that somebody can say about an event, or when it is quiet.
    fn all(book: &Phrasebook, id: &str, event: Option<Event>) -> Vec<String> {
        let lines = book.of(book.cast.get(Some(id)), event);
        lines.into_iter().map(|i| book.lines[i].text.clone()).collect()
    }

    #[test]
    fn the_same_seed_makes_the_same_choices() {
        assert_eq!(run(5, 50), run(5, 50));
        assert_ne!(run(5, 50), run(6, 50));
    }

    #[test]
    fn weights_bias_the_pick_and_zero_silences() {
        let said = run(1, 1000);
        let count = |t| said.iter().filter(|s| *s == t).count();
        assert!(count("b") > 800 && count("a") > 50, "a {} b {}", count("a"), count("b"));
        assert_eq!(count("c"), 0);
        let silent = Phrasebook::parse("weights = { sad = 0 }\nline = [{ text = 'c', mood = 'sad' }]", &three(), 1);
        assert!(!silent.unwrap().is_for(three().main()), "a line that is never picked is none");
    }

    #[test]
    fn a_line_may_bring_an_effect_of_the_list_and_no_other() {
        let book = |line: &str| Phrasebook::parse(&format!("[[line]]\ntext = 'a'\n{line}"), &three(), 1);
        let name = &effects::all()[0].name;
        let said = book(&format!("effect = '{name}'")).unwrap().quiet(None, 0).unwrap();
        assert_eq!(said.effect.as_ref(), Some(name));
        assert!(book("effect = 'meteor'").err().unwrap().contains(name), "it says which there are");
        assert!(book(&format!("effect = '{name}'\nevent = 'raid'")).err().unwrap().contains("[effects."));
    }

    #[test]
    fn a_line_rests_after_it_is_said() {
        let mut book = Phrasebook::parse(BOOK, &three(), 1).unwrap();
        let mut first = vec![book.quiet(None, 0).unwrap().text, book.quiet(Some("kaz"), 1).unwrap().text];
        first.sort();
        assert_eq!(first, ["a", "b"], "whoever says it");
        assert!(book.quiet(None, 2).is_none());
        assert!(book.quiet(None, 60_001).is_some());
    }

    #[test]
    fn a_line_is_said_only_in_a_language_that_somebody_speaks_and_only_by_whom_it_is_for() {
        let book = "line = [{ text = 'any' }, { text = 'en', language = 'English' }, { text = 'es', language = 'Español' },\n\
                    { text = 'his', who = ['kaz'] }, { text = 'her english', who = ['ana', 'kaz'], language = 'en' },\n\
                    { text = 'gone', who = ['bo'] }, { text = 'raid {name}', event = 'raid' }]";
        let book = Phrasebook::parse(book, &three(), 1).unwrap();
        assert_eq!(all(&book, "ene", None), ["any", "en", "es"]);
        assert_eq!(all(&book, "kaz", None), ["any", "es", "his"]);
        assert_eq!(all(&book, "ana", None), ["any", "en", "her english"], "without a language it is English");
        assert_eq!(book.absent().into_iter().collect::<Vec<_>>(), ["bo"]);
    }

    #[test]
    fn own_lines_replace_the_built_in_ones_only_for_the_languages_and_personas_they_cover() {
        let raid = |lines: &str| {
            let book = Phrasebook::parse(lines, &three(), 1).unwrap();
            ["ene", "kaz", "ana"].map(|id| {
                let all = all(&book, id, Some(Event::Raid));
                let own = all.iter().filter(|text| *text == "own").count();
                let spanish = all.iter().filter(|text| text.starts_with('¡')).count();
                [own, spanish, all.len() - own - spanish]
            })
        };
        assert_eq!(raid(""), [[0, 3, 3], [0, 3, 0], [0, 0, 3]]);
        assert_eq!(raid("line = [{ text = 'own', event = 'raid' }]"), [[1, 0, 0]; 3]);
        let spanish = "line = [{ text = 'own', event = 'raid', language = 'Spanish' }]";
        assert_eq!(raid(spanish), [[1, 0, 3], [1, 0, 0], [0, 0, 3]]);
        let his = "line = [{ text = 'own', event = 'raid', who = ['kaz'] }]";
        assert_eq!(raid(his), [[0, 3, 3], [1, 0, 0], [0, 0, 3]]);
        assert_eq!(raid("line = [{ text = 'own', event = 'sub' }]"), raid(""));
    }

    #[test]
    fn everybody_has_something_to_say_about_every_event_in_each_language() {
        let mut book = Phrasebook::parse("", &three(), 1).unwrap();
        for (event, language, texts) in BUILT_IN {
            for text in texts {
                let (text, who) = (text.into(), Who::default());
                let phrase =
                    Phrase { text, language: Some(language), who, event: Some(event), mood: None, effect: None };
                phrase.check().unwrap();
                assert!(event.places().iter().all(|place| phrase.text.contains(place)), "{phrase:?}");
            }
            let words: Vec<Word> = event.places().iter().map(|place| (*place, None)).collect();
            for id in ["ene", if language == Language::Spanish { "kaz" } else { "ana" }] {
                assert_eq!(book.about(event, &words, Some(id), Some(language)).unwrap().language, language);
            }
        }
    }

    #[test]
    fn a_name_that_is_not_said_is_somebody_in_the_language_of_the_line() {
        let lines =
            "line = [{ text = '{name}', event = 'sub' }, { text = '{name}!', event = 'gift', language = 'en' }]";
        let mut book = Phrasebook::parse(lines, &three(), 1).unwrap();
        let mut said = |event, id| book.about(event, &[("name", None), ("to", None)], Some(id), None).unwrap().text;
        assert_eq!([said(Event::Sub, "ene"), said(Event::Sub, "ana")], ["alguien", "someone"]);
        assert_eq!(said(Event::Gift, "ana"), "someone!");
    }

    #[test]
    fn a_line_that_could_not_be_said_is_refused() {
        let long = "a".repeat(180);
        for (line, why) in [
            ("text = 'Hi {nmae}', event = 'sub'", "may only use {name}"),
            ("text = 'Hi {name', event = 'sub'", "may only use {name}"),
            ("text = 'Hi {months}', event = 'gifts'", "may only use {name} and {count}"),
            ("text = 'Hi {name}'", "a line without `event`"),
            (&format!("text = '{long}{{name}}', event = 'sub'"), "too long"),
            ("text = 'Hi', event = 'bits'", "unknown variant `bits`"),
            ("text = 'Hi', language = 'Klingon'", "\"English\" or \"Spanish\""),
        ] {
            let said = Phrasebook::parse(&format!("line = [{{ {line} }}]"), &three(), 1).err().unwrap();
            assert!(said.contains(why), "{line}: {said}");
        }
    }

    #[test]
    fn an_older_file_is_refused_with_the_lines_to_put_in_it() {
        let old =
            "[[line]]\ntext = 'hm'\n[events]\nsub = ['Hi \"{name}\"!', '¡Hola, {name}!']\nraid = []\nsomeone = 'x'";
        let said = Phrasebook::parse(old, &three(), 1).err().unwrap();
        assert!(
            said.contains("`on = false` in a table [events.raid]") && said.contains("Leave out `someone`"),
            "{said}"
        );
        let from = said.find("[[line]]").unwrap();
        let new = &said[from..said.rfind("For `raid").unwrap()];
        let book = Phrasebook::parse(new, &three(), 1).unwrap();
        assert_eq!(all(&book, "kaz", Some(Event::Sub)), ["Hi \"{name}\"!", "¡Hola, {name}!"], "{new}");
    }

    #[test]
    fn the_phrasebook_of_pulse_has_lines_for_everybody_in_both_languages() {
        for languages in [["Spanish"], ["English"]] {
            let ours = ["ene", "shintaro", "konoha", "somebody"].map(|id| (id, &languages[..]));
            let cast = cast(&ours);
            let book = Phrasebook::parse(include_str!("../../../phrasebook.toml"), &cast, 1).unwrap();
            assert!(book.absent().is_empty());
            let general = all(&book, "somebody", None).len();
            assert!(general >= 6, "{languages:?}: {general}");
            for (id, _) in &ours[..3] {
                assert!(all(&book, id, None).len() >= general + 4, "{languages:?}: {id}");
            }
        }
    }
}

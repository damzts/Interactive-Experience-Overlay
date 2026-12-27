//! Who is on stream, what they share, which of them somebody called, and whose turn a job is.

use crate::{
    engine::{Device, SPEED, Speaks, Which},
    language::Language,
    look::Look,
};
use pulse_wire::persona::Mood;
use serde::{Deserialize, Deserializer, de::Error};
use std::collections::BTreeMap;

/// What speaks a persona's lines. `engine::fit_voices` fills in the programs of an `engine`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    /// One that comes with Pulse, in place of `command` and `server`.
    pub engine: Option<Speaks>,
    /// Where the engine runs.
    pub device: Option<Device>,
    /// Which voice of the engine.
    pub voice: Option<Which>,
    /// Semitones. This and the next three are for Supertonic.
    #[serde(default)]
    pub pitch: f64,
    #[serde(default = "speed")]
    pub speed: f64,
    /// More is cleaner and slower.
    pub steps: Option<u8>,
    /// Of the processor.
    pub threads: Option<u8>,
    /// From a person at 0 to a machine at 1.
    #[serde(default)]
    pub robot: f64,
    /// Program and arguments; `{out}` becomes the WAV file to write. The line is on stdin.
    #[serde(default)]
    pub command: Vec<String>,
    /// A program to keep running for `command` to ask. Its input closes when the hub ends.
    #[serde(default)]
    pub server: Vec<String>,
    /// From 0 to 1, where 1 is as loud as `command` made it.
    #[serde(default = "full")]
    pub volume: f64,
}

fn full() -> f64 {
    1.0
}

/// What the mouth, the caption and the name of a viewer leave room for.
const ANSWER_LETTERS: std::ops::RangeInclusive<usize> = 40..=250;
const MOST_REST_SECONDS: u64 = 3_600;

fn answer_letters() -> usize {
    150
}

fn speed() -> f64 {
    SPEED
}

/// Files inside `media`. In the settings one file stands for a list of one.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "OneOrMore")]
pub struct Files(pub Vec<String>);

#[derive(Deserialize)]
#[serde(untagged, expecting = "expected a file, or a list of files")]
enum OneOrMore {
    One(String),
    More(Vec<String>),
}

impl From<OneOrMore> for Files {
    fn from(files: OneOrMore) -> Self {
        Self(match files {
            OneOrMore::One(file) => vec![file],
            OneOrMore::More(files) => files,
        })
    }
}

/// The pictures for each mood, and for the time in which it works on an answer.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Avatar {
    pub neutral: Files,
    pub happy: Files,
    pub sad: Files,
    pub excited: Files,
    pub thinking: Files,
}

impl Avatar {
    /// Each file, with the name of what it is for.
    pub fn all(&self) -> impl Iterator<Item = (&'static str, &str)> {
        let Self { neutral, happy, sad, excited, thinking } = self;
        [("neutral", neutral), ("happy", happy), ("sad", sad), ("excited", excited), ("thinking", thinking)]
            .into_iter()
            .flat_map(|(what, files)| files.0.iter().map(move |file| (what, file.as_str())))
    }

    /// The one for whoever does nothing now.
    pub fn first(&self) -> Option<&str> {
        self.all().next().map(|(_, file)| file)
    }

    /// Those for a line in this mood, or without one those for thinking. What has none uses those of `neutral`.
    pub fn of(&self, mood: Option<Mood>) -> &[String] {
        let own = match mood {
            None => &self.thinking,
            Some(Mood::Neutral) => &self.neutral,
            Some(Mood::Happy) => &self.happy,
            Some(Mood::Sad) => &self.sad,
            Some(Mood::Excited) => &self.excited,
        };
        if own.0.is_empty() { &self.neutral.0 } else { &own.0 }
    }
}

/// Somebody on stream. Each has a table `[persona.<id>]`, all with the same keys.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Persona {
    /// The word after the dot, which stands for this one in `who` and on the bus.
    #[serde(skip)]
    pub id: String,
    /// What it calls itself, and what viewers and the host call it.
    pub name: String,
    /// Finishes the sentence "You are <name>, ...". More sentences may follow.
    pub character: String,
    /// The languages it may use, best first. Empty means the one it is spoken to in.
    #[serde(default)]
    pub languages: Vec<String>,
    /// What else it is called. The mic is taught these, and viewers may use them.
    #[serde(default)]
    pub nicknames: Vec<String>,
    /// What a recognizer writes in place of a name. Those that only sound like it are known without this.
    #[serde(default, alias = "names")]
    pub heard_as: Vec<String>,
    /// The most letters of an answer. A longer one is cut.
    #[serde(default = "answer_letters")]
    pub answer_letters: usize,
    /// From the end of a line until it says something unasked again.
    #[serde(default)]
    pub rest_seconds: u64,
    #[serde(default)]
    pub avatar: Avatar,
    #[serde(default)]
    pub look: Look,
    /// Without one it sounds like the main persona.
    pub voice: Option<Voice>,
}

impl Persona {
    pub fn new(id: &str, name: &str, character: &str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            character: character.into(),
            languages: vec![],
            nicknames: vec![],
            heard_as: vec![],
            answer_letters: answer_letters(),
            rest_seconds: 0,
            avatar: Avatar::default(),
            look: Look::default(),
            voice: None,
        }
    }

    /// Its names as they are written, the first one first.
    pub fn named(&self) -> impl Iterator<Item = &str> {
        std::iter::once(&self.name).chain(&self.nicknames).map(String::as_str)
    }

    /// Those, and what a recognizer makes of them.
    pub fn called(&self) -> impl Iterator<Item = &str> {
        self.named().chain(self.heard_as.iter().map(String::as_str))
    }

    /// The best of its languages that Pulse has texts in. English if there is none.
    pub fn language(&self) -> Language {
        Language::first_of(&self.languages)
    }

    /// Whether it may say a text in this language.
    pub fn speaks(&self, language: Language) -> bool {
        self.language() == language || self.languages.iter().any(|name| Language::named(name) == Some(language))
    }
}

/// The tables under `[persona]`, each with the id from its header.
pub(crate) fn by_id<'de, D: Deserializer<'de>>(tables: D) -> Result<Vec<Persona>, D::Error> {
    let tables = BTreeMap::<String, Persona>::deserialize(tables)?;
    if tables.is_empty() {
        return Err(D::Error::custom("[persona] needs a table [persona.<id>] for each persona"));
    }
    Ok(tables.into_iter().map(|(id, persona)| Persona { id, ..persona }).collect())
}

/// What all personas have in common, under `[cast]`.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shared {
    /// The id of the one who gets a line of the host that names nobody, and a job without a `who`.
    /// Needed only with more than one persona.
    pub main: Option<String>,
    /// A line with any of these, ignoring case, is never said. Whole words, unless a `*` is at an end.
    pub deny: Vec<String>,
    /// Folder of pictures, relative to the file. It needs no persona, because a component of the owner shows pictures too.
    pub media: Option<String>,
}

impl Shared {
    /// Whether anything in it is about personas.
    pub(crate) fn needs_persona(&self) -> bool {
        self.main.is_some() || !self.deny.is_empty()
    }
}

/// Who does a job: the ids of personas, who take turns. An empty list is the main persona.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(from = "Vec<String>")]
pub struct Who {
    ids: Vec<String>,
    /// The place in `ids` of whoever is next.
    next: usize,
}

impl From<Vec<String>> for Who {
    fn from(ids: Vec<String>) -> Self {
        Self { ids, next: 0 }
    }
}

impl Who {
    /// Whose turn it is now, as an offer names its speaker: nobody stands for the main persona.
    pub fn turn(&mut self) -> Option<String> {
        self.turn_with(|_| Some(())).and_then(|(id, ())| id)
    }

    /// The next one for whom `find` finds something, with what it found. Whoever is passed over has
    /// lost the turn, and if nobody has anything the turn does not move.
    pub fn turn_with<T>(&mut self, mut find: impl FnMut(Option<&str>) -> Option<T>) -> Option<(Option<String>, T)> {
        let count = self.ids.len().max(1);
        let mut from_next = (self.next..self.next + count).map(|at| at % count);
        let (at, id, found) = from_next.find_map(|at| {
            let id = self.ids.get(at);
            Some((at, id.cloned(), find(id.map(String::as_str))?))
        })?;
        self.next = (at + 1) % count;
        Some((id, found))
    }

    /// Whether anybody who takes turns is fit for one. Nobody loses a turn by it.
    pub fn any(&self, fit: impl Fn(Option<&str>) -> bool) -> bool {
        if self.ids.is_empty() { fit(None) } else { self.ids.iter().any(|id| fit(Some(id))) }
    }

    pub fn ids(&self) -> &[String] {
        &self.ids
    }

    /// Whether everybody in it is on stream. The error says which one is not without quoting it.
    pub fn check(&self, personas: &[Persona]) -> Result<(), String> {
        match self.ids.iter().position(|id| !personas.iter().any(|persona| persona.id == *id)) {
            Some(at) => Err(format!("`who`: number {} is not on stream. You have: {}", at + 1, ids(personas))),
            None => Ok(()),
        }
    }
}

/// Everybody on stream. There is always a main one.
#[derive(Debug, Clone)]
pub struct Cast {
    personas: Vec<Persona>,
    /// Its place in `personas`.
    main: usize,
    pub deny: Vec<String>,
}

/// The words of a text, small and without punctuation.
fn words(text: &str) -> Vec<String> {
    let split = text.split(|c: char| !c.is_alphanumeric());
    split.filter(|word| !word.is_empty()).map(str::to_lowercase).collect()
}

fn ids(personas: &[Persona]) -> String {
    let ids: Vec<&str> = personas.iter().map(|persona| persona.id.as_str()).collect();
    if ids.is_empty() { "nobody".into() } else { ids.join(", ") }
}

impl Cast {
    /// A persona that nobody could call, or that would answer to another's name, is a mistake.
    pub fn new(shared: Shared, personas: Vec<Persona>) -> Result<Self, String> {
        let Shared { main, deny, media } = shared;
        // Compared as the mic gate hears them, for which "K.A.Z." is "Kaz".
        let mut taken: Vec<(&str, String)> = vec![];
        for persona in &personas {
            let (id, at) = (persona.id.as_str(), format!("[persona.{}]", persona.id));
            if id.is_empty() || !id.chars().all(|c| c.is_ascii_lowercase()) {
                return Err(format!("{at}: use one word in small letters after the dot"));
            }
            if persona.character.trim().is_empty() {
                return Err(format!("{at} `character` is empty: say who this is"));
            }
            if !ANSWER_LETTERS.contains(&persona.answer_letters) {
                let (least, most) = (ANSWER_LETTERS.start(), ANSWER_LETTERS.end());
                return Err(format!("{at} `answer_letters` must be {least} to {most}"));
            }
            if persona.rest_seconds > MOST_REST_SECONDS {
                return Err(format!("{at} `rest_seconds` must be 0 to {MOST_REST_SECONDS}"));
            }
            if persona.voice.as_ref().is_some_and(|voice| !(0.0..=1.0).contains(&voice.volume)) {
                return Err(format!(
                    "[persona.{id}.voice] `volume` must be 0 to 1, where 1 is as loud as the voice is"
                ));
            }
            if persona.avatar.all().next().is_some() && media.is_none() {
                return Err(format!("{at} avatar needs `media` under [cast], the folder the pictures are in"));
            }
            for name in persona.called() {
                let heard = words(name).concat();
                if heard.is_empty() {
                    return Err(format!("{at} every name needs a letter or a number, so that it can be called"));
                }
                if let Some((other, _)) = taken.iter().find(|(other, n)| *n == heard && *other != id) {
                    return Err(format!("{at} is called {name:?}, and so is {other}"));
                }
                taken.push((id, heard));
            }
        }
        let main = match main {
            Some(main) => personas.iter().position(|persona| persona.id == main),
            None => (personas.len() == 1).then_some(0),
        };
        let main = main.ok_or_else(|| {
            let all = ids(&personas);
            format!("[cast] `main` must be one of these: {all}. It gets a line of yours that names nobody")
        })?;
        Ok(Self { personas, main, deny })
    }

    pub fn personas(&self) -> &[Persona] {
        &self.personas
    }

    pub fn main(&self) -> &Persona {
        &self.personas[self.main]
    }

    /// The main one first, so that it stays the same when others join.
    pub fn in_order(&self) -> impl Iterator<Item = &Persona> {
        let others = self.personas.iter().enumerate().filter(|(at, _)| *at != self.main).map(|(_, other)| other);
        std::iter::once(self.main()).chain(others)
    }

    /// The one with this id. The main one stands in for nobody, and for an id that is not known.
    pub fn get(&self, id: Option<&str>) -> &Persona {
        self.personas.iter().find(|persona| Some(persona.id.as_str()) == id).unwrap_or_else(|| self.main())
    }

    /// Everybody who has a turn at a job.
    pub fn doing<'a>(&'a self, who: &'a Who) -> impl Iterator<Item = &'a Persona> {
        let main = who.ids.is_empty().then(|| self.main());
        main.into_iter().chain(who.ids.iter().map(|id| self.get(Some(id))))
    }

    /// Its own voice, or that of the main persona.
    pub fn voice<'a>(&'a self, persona: &'a Persona) -> Option<&'a Voice> {
        persona.voice.as_ref().or(self.main().voice.as_ref())
    }

    /// Whoever a chat message names first, as whole words. Of two names that start at the same
    /// word the longer one counts, so "Ana María" is not "Ana".
    pub fn named_in(&self, text: &str) -> Option<&Persona> {
        let said = words(text);
        let names = self.personas.iter().flat_map(|persona| persona.named().map(move |name| (persona, name)));
        let found = names.filter_map(|(persona, name)| {
            let name = words(name);
            let at = said.windows(name.len().max(1)).position(|part| part == name)?;
            Some((at, std::cmp::Reverse(name.len()), persona))
        });
        found.min_by_key(|(at, length, _)| (*at, *length)).map(|(.., persona)| persona)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first is the main one.
    fn cast(of: &[(&str, &str)]) -> Cast {
        let main = Some(of[0].0.to_string());
        let personas = of.iter().map(|(id, name)| Persona {
            nicknames: vec![format!("little {name}")],
            heard_as: vec![format!("spelling of {name}")],
            ..Persona::new(id, name, "a tease")
        });
        Cast::new(Shared { main, ..Default::default() }, personas.collect()).unwrap()
    }

    #[test]
    fn she_is_spoken_to_only_by_name() {
        let ene = cast(&[("ene", "ene")]);
        for text in ["ene how are you", "@Ene hi", "what about you, ENE?", "hi Little-Ene"] {
            assert!(ene.named_in(text).is_some(), "{text}");
        }
        for text in ["generic question", "energy drink", "scene", "", "spelling of"] {
            assert!(ene.named_in(text).is_none(), "{text}");
        }
        let ana = cast(&[("ana", "Ana María")]);
        assert!(ana.named_in("hola ana-MARÍA!").is_some() && ana.named_in("hola ana").is_none());
    }

    #[test]
    fn the_first_name_in_a_message_is_who_answers() {
        let cast = cast(&[("ana", "Ana"), ("maria", "Ana María"), ("kaz", "Kaz")]);
        let called = |text| cast.named_in(text).map(|m| m.id.as_str());
        assert_eq!(called("Kaz, do you like Ana?"), Some("kaz"));
        assert_eq!(called("ana do you like kaz"), Some("ana"));
        assert_eq!(called("hola ana maría"), Some("maria"));
        assert_eq!(called("hello both"), None);
        assert_eq!((cast.get(Some("kaz")).id.as_str(), cast.get(Some("gone")).id.as_str()), ("kaz", "ana"));
    }

    #[test]
    fn a_job_goes_round_and_without_names_it_is_the_main_ones() {
        let turns = |ids: &[&str]| {
            let mut who = Who::from(ids.iter().map(|id| id.to_string()).collect::<Vec<_>>());
            [who.turn(), who.turn(), who.turn()].map(Option::unwrap_or_default)
        };
        assert_eq!(turns(&["ene", "kaz"]), ["ene", "kaz", "ene"]);
        assert_eq!(turns(&["kaz"]), ["kaz"; 3]);
        assert_eq!(turns(&[]), [""; 3]);
    }

    #[test]
    fn a_turn_goes_to_the_next_one_who_has_something() {
        let mut who = Who::from(["ene", "kaz", "ana"].map(String::from).to_vec());
        let mut turn = |not: &str| who.turn_with(|id| id.filter(|id| *id != not).map(String::from));
        let said = |id: &str| Some((Some(id.to_string()), id.to_string()));
        assert_eq!([turn("ene"), turn("ene"), turn("ene")], [said("kaz"), said("ana"), said("kaz")]);
        assert_eq!(who.turn_with(|_| None::<()>), None);
        assert_eq!(who.turn().as_deref(), Some("ana"), "nobody had anything, so nobody lost a turn");
    }

    #[test]
    fn a_persona_speaks_its_languages_and_without_any_english() {
        let speaks = |languages: &[&str]| {
            let languages = languages.iter().map(|l| l.to_string()).collect();
            let persona = Persona { languages, ..Persona::new("ene", "Ene", "a tease") };
            (persona.language(), [Language::English, Language::Spanish].map(|l| persona.speaks(l)))
        };
        assert_eq!(speaks(&[]), (Language::English, [true, false]));
        assert_eq!(speaks(&["Japanese"]), (Language::English, [true, false]));
        assert_eq!(speaks(&["Spanish"]), (Language::Spanish, [false, true]));
        assert_eq!(speaks(&["Spanish", "English"]), (Language::Spanish, [true, true]));
    }
}

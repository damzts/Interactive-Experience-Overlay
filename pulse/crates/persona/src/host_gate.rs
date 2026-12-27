//! Turns what the host types into a `do.*` topic for each command, and what the host says to a persona into talk. Everyone else's chat stays data.

use pulse_link::{Grant, Node, Out};
use pulse_settings::{
    cast::Cast,
    effects::{self, Effect},
    words::{fold, sound},
};
use pulse_wire::{
    Signal,
    host::{self, Cmd, Command, Heard},
    twitch::{self, Chat},
    world::{self, Ask, By},
};
use serde_json::json;

/// Spoken lines longer than this are a mic left open, not somebody talking to her.
const MAX_SPOKEN: usize = 1_000;

/// Words that may come before her name, in English and Spanish, as recognizers spell them.
const GREETINGS: [&str; 12] = ["hey", "hi", "hello", "ok", "okay", "hola", "oye", "ey", "oy", "y", "e", "and"];

/// What other parts call their things, which the gate knows only as data.
#[derive(Debug, Clone, Default)]
pub struct Names {
    /// What the host may bring to the world.
    pub effects: Vec<Effect>,
}

/// Who a line is for, and what is left of it.
#[derive(Debug, PartialEq)]
struct Meant {
    /// The ids of the personas that are called, or none if the line named nobody.
    pub to: Vec<String>,
    pub text: String,
}

impl Meant {
    /// A line of talk for each of them, or one for the main persona.
    fn talk(self) -> Vec<Cmd> {
        let Self { to, text } = self;
        let cmd = |to| Cmd { cmd: Command::Talk, args: text.clone(), to };
        if to.is_empty() { vec![cmd(None)] } else { to.into_iter().map(|to| cmd(Some(to))).collect() }
    }
}

/// Who the host spoke to: those whose names start the line, or else end it. Greetings may come
/// first, and names at the start are left out. A line that names nobody is for one of them only if
/// it is `free`, as when a key is held.
fn meant_for(text: &str, free: bool, cast: &Cast) -> Option<Meant> {
    match called(text, cast) {
        Some((meant, _)) => Some(meant),
        None => free.then(|| Meant { to: vec![], text: text.into() }),
    }
}

/// Who is named, and whether the names came first.
fn called(text: &str, cast: &Cast) -> Option<(Meant, bool)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let heard: Vec<String> = words.iter().map(|word| if *word == "&" { "and".into() } else { fold(word) }).collect();
    // As it is written, and only then as it sounds, so that Cas is not taken for Kaz if both are here.
    let names = [Called::of(cast, false), Called::of(cast, true)];
    names.iter().find_map(|first| named(&words, &heard, first, &names))
}

/// A name may be heard as this many words more than it has, like "con oa".
const SPLIT: usize = 2;
/// A shorter name sounds like too many other words.
const LEAST_SOUND: usize = 3;
/// What stands before the last of several names. A comma alone is not enough: "Ene, Kaz is wrong" is only for Ene.
const AND: [&str; 3] = ["and", "y", "e"];

/// What the personas are called.
struct Called<'a> {
    by_sound: bool,
    /// The id, how many words the name has, and the name as one word. The longest first, so that "Ana María" is not
    /// taken for "Ana".
    all: Vec<(&'a str, usize, String)>,
}

impl<'a> Called<'a> {
    fn of(cast: &'a Cast, by_sound: bool) -> Self {
        let mut all = vec![];
        for who in cast.personas() {
            // What was misheard is no name: "ee" for Ene would make "eh" one.
            let names: Vec<&str> = if by_sound { who.named().collect() } else { who.called().collect() };
            for name in names {
                let (count, name) = (name.split_whitespace().count(), Self::how(by_sound, &fold(name)));
                if name.chars().count() >= if by_sound { LEAST_SOUND } else { 1 } {
                    all.push((who.id.as_str(), count, name));
                }
            }
        }
        all.sort_by_key(|(_, count, _)| std::cmp::Reverse(*count));
        Self { by_sound, all }
    }

    fn how(by_sound: bool, word: &str) -> String {
        if by_sound { sound(word) } else { word.into() }
    }

    fn is(&self, part: Option<&[String]>, name: &str) -> bool {
        part.is_some_and(|part| Self::how(self.by_sound, &part.concat()) == name)
    }

    /// Who is named by the words from one of `from` on, the first that fits, and where the rest starts.
    fn starting(&self, heard: &[String], from: std::ops::RangeInclusive<usize>) -> Option<(&'a str, usize)> {
        self.all.iter().find_map(|(id, count, name)| {
            let ends = |at: usize| (1..=count + SPLIT).rev().map(move |n| at + n);
            from.clone().find_map(|at| ends(at).find(|end| self.is(heard.get(at..*end), name))).map(|end| (*id, end))
        })
    }

    /// Who is named by the last of these words, and where the name starts.
    fn ending(&self, heard: &[String]) -> Option<(&'a str, usize)> {
        self.all.iter().find_map(|(id, count, name)| {
            let mut starts = (1..=count + SPLIT).filter_map(|n| heard.len().checked_sub(n));
            starts.find(|at| self.is(heard.get(*at..), name)).map(|at| (*id, at))
        })
    }
}

fn named(words: &[&str], heard: &[String], first: &Called, any: &[Called]) -> Option<(Meant, bool)> {
    let is_and = |at: usize| heard.get(at).is_some_and(|word| AND.contains(&word.as_str()));
    let ids = |to: &[&str]| to.iter().map(|id| id.to_string()).collect();
    let hello = heard.iter().take_while(|w| GREETINGS.contains(&w.as_str())).count();
    // Everybody's name at the start comes before anybody's at the end: "Ana, do you like Kaz?"
    if let Some((id, end)) = first.starting(heard, 0..=hello) {
        let (mut to, mut next) = (vec![id], end);
        // How many of them are called, and where the rest starts.
        let mut sure = (1, end);
        loop {
            let joined = is_and(next);
            let at = next + usize::from(joined);
            let Some((id, end)) = any.iter().find_map(|names| names.starting(heard, at..=at)) else { break };
            if to.contains(&id) {
                break;
            }
            to.push(id);
            next = end;
            if joined {
                sure = (to.len(), next);
            }
        }
        let rest = words[sure.1..].join(" ");
        // Only a name is still something to answer.
        let text = if rest.is_empty() { words.join(" ") } else { rest };
        return Some((Meant { to: ids(&to[..sure.0]), text }, true));
    }
    let (id, mut start) = first.ending(heard)?;
    let mut to = vec![id];
    // Before the last one there is an "and", and before the others there may be.
    while start > 0 && (to.len() > 1 || is_and(start - 1)) {
        let before = &heard[..start - usize::from(is_and(start - 1))];
        match any.iter().find_map(|names| names.ending(before)) {
            Some((id, at)) if !to.contains(&id) => {
                to.push(id);
                start = at;
            }
            _ => break,
        }
    }
    to.reverse();
    Some((Meant { to: ids(&to), text: words.join(" ") }, false))
}

/// What the host said into the mic, for each whom it is for. It is talk and never a command. Nothing if it is for nobody here.
fn asked(text: &str, free: bool, cast: &Cast) -> Vec<Cmd> {
    let Some(meant) = meant_for(text, free, cast) else { return vec![] };
    if !meant.text.chars().any(char::is_alphanumeric) {
        return vec![];
    }
    let length = meant.text.chars().count();
    if length > MAX_SPOKEN {
        tracing::warn!(length, most = MAX_SPOKEN, "what you said to her was too long, so she did nothing");
        return vec![];
    }
    meant.talk()
}

/// As [`asked`], for a sentence that may have been cut into recordings. It is for whoever is named
/// first at the start of one of them, because a name can follow a breath: "... anyway. Ana, hello".
fn asked_in(heard: &Heard, free: bool, cast: &Cast) -> Vec<Cmd> {
    if heard.more {
        return vec![];
    }
    let parts: Vec<&str> = heard.before.iter().chain([&heard.text]).map(|part| part.trim()).collect();
    let from = parts.iter().position(|part| called(part, cast).is_some_and(|(_, first)| first)).unwrap_or(0);
    asked(parts[from..].join(" ").trim(), free, cast)
}

/// The host is the broadcaster, or the configured `user_id`. Never a login: it can be renamed.
pub fn is_host(chat: &Chat, host_id: Option<&str>) -> bool {
    chat.badges.iter().any(|b| b == "broadcaster") || host_id.is_some_and(|id| !id.is_empty() && id == chat.user_id)
}

fn command(chat: &Chat, host_id: Option<&str>) -> Option<Cmd> {
    Cmd::typed(&chat.text).filter(|_| is_host(chat, host_id))
}

/// The name of an effect that a viewer typed, as it is in the list. `effects` are those open to viewers.
pub fn wish<'a>(chat: &Chat, host_id: Option<&str>, effects: &'a [Effect]) -> Option<&'a Effect> {
    let cmd = Cmd::typed(&chat.text).filter(|cmd| cmd.cmd == Command::Effect && !is_host(chat, host_id))?;
    effects::named(effects, &cmd.args)
}

/// `!talk Kaz, hi` is for Kaz, as it would be aloud, and `!talk Kaz and Ene, hi` is one command for each.
pub fn addressed(cmd: Cmd, cast: &Cast) -> Vec<Cmd> {
    match meant_for(&cmd.args, true, cast) {
        Some(meant) if cmd.cmd == Command::Talk => meant.talk(),
        _ => vec![cmd],
    }
}

pub struct HostGate {
    host_id: Option<String>,
    cast: Cast,
    /// Whether a line from an open mic must name somebody. If not, the main persona gets it.
    needs_name: bool,
    names: Names,
}

impl HostGate {
    pub fn new(host_id: Option<String>, cast: Cast, needs_name: bool) -> Self {
        Self { host_id, cast, needs_name, names: Names::default() }
    }

    /// What the host can name besides the personas.
    pub fn knowing(self, names: Names) -> Self {
        Self { names, ..self }
    }
}

impl Node for HostGate {
    const WHO: &str = "host-gate";
    const MAY: Grant = Grant { say: &["do.*", world::ASK], hear: &[twitch::CHAT, host::HEARD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let cmds = if sig.topic == host::HEARD {
            let heard = sig.read::<Heard>();
            heard.map(|h| asked_in(&h, h.held || !self.needs_name, &self.cast))
        } else {
            let typed = sig.read().and_then(|chat| command(&chat, self.host_id.as_deref()));
            typed.map(|cmd| addressed(cmd, &self.cast))
        };
        for cmd in cmds.unwrap_or_default() {
            self.pass_on(cmd, out);
        }
    }
}

impl HostGate {
    fn pass_on(&self, cmd: Cmd, out: &mut Out) {
        if cmd.cmd == Command::Effect {
            match effects::named(&self.names.effects, &cmd.args) {
                Some(effect) => {
                    out.say(world::ASK, json!(Ask { effect: effect.name.clone(), by: By::Host, size: None }))
                }
                None => {
                    let names: Vec<_> = self.names.effects.iter().map(|effect| effect.name.as_str()).collect();
                    tracing::warn!("you cannot bring such an effect. Those you can: {}", names.join(", "));
                }
            }
        } else {
            out.say(&cmd.topic(), json!(cmd.order()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::{
        Language,
        cast::{Persona, Shared},
    };

    /// Each with its id and every spelling of its name. The first is the main one.
    fn cast(of: &[(&str, &[&str])]) -> Cast {
        let main = Some(of[0].0.to_string());
        let personas = of.iter().map(|(id, called)| Persona {
            heard_as: called[1..].iter().map(|name| name.to_string()).collect(),
            ..Persona::new(id, called[0], "a tease")
        });
        Cast::new(Shared { main, ..Default::default() }, personas.collect()).unwrap()
    }

    fn chat(user_id: &str, login: &str, badge: &str, text: &str) -> Chat {
        Chat {
            user_id: user_id.into(),
            login: login.into(),
            badges: vec![badge.into()],
            text: text.into(),
            ..Default::default()
        }
    }

    #[test]
    fn a_name_is_known_by_its_sound_and_what_is_written_goes_first() {
        let cast = cast(&[("ene", &["Ene", "ee"]), ("kaz", &["Kaz"]), ("konoha", &["Konoha"])]);
        let meant = |text| meant_for(text, false, &cast).map(|m| (m.to.join(" "), m.text));
        let found = |to: &str, text: &str| Some((to.to_string(), text.to_string()));
        assert_eq!(meant("Cas, what do you think?"), found("kaz", "what do you think?"));
        assert_eq!(meant("Oye con oa, ven"), found("konoha", "ven"));
        assert_eq!(meant("what about you, Caz?"), found("kaz", "what about you, Caz?"));
        for text in [
            "Casa Blanca is a film",
            "En el juego no",
            "any idea?",
            "so that is the case",
            "the cast is big",
            "Eh, wait",
        ] {
            assert_eq!(meant(text), None, "{text}");
        }
        let both = self::cast(&[("kaz", &["Kaz"]), ("cas", &["Cas"])]);
        assert_eq!(meant_for("Cas, hi", false, &both).unwrap().to, ["cas"]);
    }

    #[test]
    fn a_viewer_brings_only_what_is_open_and_only_by_its_name() {
        let open = &effects::all()[..1];
        let name = open[0].name.as_str();
        let wish = |badge: &str, text: &str| super::wish(&chat("9", "x", badge, text), None, open).map(|e| &*e.name);
        assert_eq!(wish("subscriber", &format!("!effect {name}")), Some(name));
        assert_eq!(wish("", &format!("!effect {}", open[0].called(Language::Spanish))), Some(name));
        for text in ["!effect", "!effect static", &format!("!effect {name} now"), &format!("effect {name}"), name] {
            assert_eq!(wish("", text), None, "{text}");
        }
        assert_eq!(wish("broadcaster", &format!("!effect {name}")), None, "the host has `host-gate`");
    }

    #[test]
    fn the_host_is_known_by_id_or_broadcaster_badge() {
        let say = Some(Cmd { cmd: Command::Say, args: "hello there".into(), to: None });
        assert_eq!(command(&chat("7", "x", "", "!Say  hello there "), Some("7")), say);
        assert_eq!(command(&chat("9", "x", "broadcaster", "!say hello there"), None), say);
    }

    #[test]
    fn what_is_said_is_talk_and_never_a_command() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz"])]);
        let talk = |args: &str, to: Option<&str>| {
            vec![Cmd { cmd: Command::Talk, args: args.into(), to: to.map(str::to_string) }]
        };
        for text in ["shush", "Clear chat.", "!clear", "New task, fix the readme."] {
            assert_eq!(asked(text, true, &cast), talk(text, None), "{text:?}");
            assert_eq!(asked(&format!("Oye Kaz, {text}"), false, &cast), talk(text, Some("kaz")), "{text:?}");
            assert_eq!(asked(text, false, &cast), [], "it names nobody");
        }
        assert_eq!(asked("  ", true, &cast), []);
        assert_eq!(asked(&"a ".repeat(600), true, &cast), [], "a mic left open");
    }

    #[test]
    fn a_sentence_that_was_cut_is_one_line() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz"])]);
        let heard = |parts: &[&str]| {
            let (text, before) = parts.split_last().unwrap();
            let before = before.iter().map(|part| part.to_string()).collect();
            asked_in(&Heard { text: text.to_string(), before, ..Default::default() }, false, &cast)
                .pop()
                .map(|c| (c.args, c.to.unwrap()))
        };
        let is = |args: &str, to: &str| Some((args.to_string(), to.to_string()));
        assert_eq!(
            heard(&["Ene, tell me about the boss that", "explains the breath,", "and then rest."]),
            is("tell me about the boss that explains the breath, and then rest.", "ene")
        );
        assert_eq!(heard(&["Ene, how are you?", ""]), is("how are you?", "ene"), "nothing followed");
        assert_eq!(heard(&["This boss is so hard, anyway.", "Ene, hello."]), is("hello.", "ene"));
        assert_eq!(
            heard(&["So I went there,", "what do you think, Kaz?"]),
            is("So I went there, what do you think, Kaz?", "kaz")
        );
        assert_eq!(heard(&["This boss is", "so hard."]), None);
        let first = Heard { text: "Ene, hello.".into(), more: true, ..Default::default() };
        assert_eq!(asked_in(&first, true, &cast), [], "it goes on");
    }

    #[test]
    fn an_open_mic_is_hers_only_when_she_is_named() {
        let cast = cast(&[("ene", &["ene", "e and e"])]);
        let to_her = |text| meant_for(text, false, &cast).map(|meant| meant.text);
        for text in [
            "Ene, clear chat.",
            "Hey Ene, clear chat.",
            "E.N.E., clear chat.",
            "E and E, clear chat.",
            "Oye y Ene, clear chat.",
        ] {
            assert_eq!(to_her(text).as_deref(), Some("clear chat."), "{text:?}");
        }
        assert_eq!(to_her("What do you think, Ene?").as_deref(), Some("What do you think, Ene?"));
        assert_eq!(to_her("Hey Ene.").as_deref(), Some("Hey Ene."));
        for text in [
            "clear chat",
            "say what you want",
            "I asked Ene about it",
            "the scene",
            "Hey",
            "Oye, mira",
            "y en enero",
            "",
        ] {
            assert_eq!(to_her(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_host_calls_each_of_them_by_name() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz", "cass"]), ("ana", &["Ene Maria"])]);
        for (text, to, rest) in [
            ("Hey Kaz, say hello.", "kaz", "say hello."),
            ("Cass, are you there?", "kaz", "are you there?"),
            ("What do you think, Kaz?", "kaz", "What do you think, Kaz?"),
            ("Ene, do you like Kaz?", "ene", "do you like Kaz?"),
            ("Kaz, wake up Ene", "kaz", "wake up Ene"),
            ("Ene Maria, hi", "ana", "hi"),
        ] {
            for free in [true, false] {
                let meant = meant_for(text, free, &cast).unwrap();
                assert_eq!((meant.to, meant.text.as_str()), (vec![to.to_string()], rest), "{text:?} {free}");
            }
        }
        assert_eq!(meant_for("hello there", false, &cast), None);
        assert_eq!(meant_for("hello there", true, &cast), Some(Meant { to: vec![], text: "hello there".into() }));
    }

    #[test]
    fn several_are_called_in_one_line_if_an_and_joins_them() {
        let cast = cast(&[("ene", &["Ene", "ee"]), ("kaz", &["Kaz"]), ("konoha", &["Konoha"])]);
        for (text, to, rest) in [
            ("Ene and Kaz, what do you think?", "ene kaz", "what do you think?"),
            ("Oye Kaz y Ene, hola", "kaz ene", "hola"),
            ("Ene & Kaz hi", "ene kaz", "hi"),
            ("Ene, Kaz and Konoha, hi", "ene kaz konoha", "hi"),
            ("Ene and Cas and con oa, hi", "ene kaz konoha", "hi"),
            ("What do you think, Ene and Kaz?", "ene kaz", "What do you think, Ene and Kaz?"),
            ("What now, Ene, Kaz y Konoha?", "ene kaz konoha", "What now, Ene, Kaz y Konoha?"),
            ("Ene and Kaz", "ene kaz", "Ene and Kaz"),
            // These are for one of them.
            ("Ene, Kaz is wrong", "ene", "Kaz is wrong"),
            ("Ene and Kaz, Konoha is wrong", "ene kaz", "Konoha is wrong"),
            ("Ene and then what", "ene", "and then what"),
            ("Ene and Ene, hi", "ene", "and Ene, hi"),
            ("Ene, do you like Konoha and Kaz?", "ene", "do you like Konoha and Kaz?"),
            ("so it was Ene, Kaz", "kaz", "so it was Ene, Kaz"),
        ] {
            let meant = meant_for(text, false, &cast).unwrap();
            assert_eq!((meant.to.join(" ").as_str(), meant.text.as_str()), (to, rest), "{text:?}");
        }
        let typed = Cmd::typed("!talk Ene and Kaz, hi").unwrap();
        let each: Vec<_> = addressed(typed, &cast).into_iter().map(|cmd| (cmd.to.unwrap(), cmd.args)).collect();
        assert_eq!(each, [("ene".into(), "hi".into()), ("kaz".into(), "hi".to_string())]);
    }

    #[test]
    fn nobody_else_can_command() {
        assert_eq!(HostGate::WHO, host::GATE);
        assert_eq!(command(&chat("8", "streamer", "moderator", "!say hi"), Some("7")), None, "a copied login");
        assert_eq!(command(&chat("", "x", "", "!say hi"), Some("")), None, "no id configured, none sent");
        assert_eq!(command(&chat("8", "x", "", "!shush"), None), None);
    }

    #[test]
    fn ordinary_lines_are_not_commands() {
        for text in ["say hi", " !say hi", "!", "! say", "!!", "!say!"] {
            assert_eq!(command(&chat("7", "x", "broadcaster", text), None), None, "{text:?}");
        }
    }
}

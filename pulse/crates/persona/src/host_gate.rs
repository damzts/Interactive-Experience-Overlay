//! Turns what the host types into `host.cmd`, and what the host says to a persona into talk. Everyone else's chat stays data.

use pulse_link::{Grant, Node, Out};
use pulse_settings::{
    Language,
    cast::Cast,
    effects::Effect,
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
    /// Whom a session can be given to. Each is one word in small letters.
    pub agents: Vec<String>,
}

/// Who a line is for, and what is left of it.
#[derive(Debug, PartialEq)]
struct Meant {
    /// The id of a persona, or nobody if the line named none.
    pub to: Option<String>,
    pub text: String,
}

/// Who the host spoke to: the one whose name starts the line, or else ends it. Greetings may come
/// first, and a name at the start is left out. A line that names nobody is for one of them only if
/// it is `free`, as when a key is held.
fn meant_for(text: &str, free: bool, cast: &Cast) -> Option<Meant> {
    match called(text, cast) {
        Some((meant, _)) => Some(meant),
        None => free.then(|| Meant { to: None, text: text.into() }),
    }
}

/// Who is named, and whether the name came first.
fn called(text: &str, cast: &Cast) -> Option<(Meant, bool)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let heard: Vec<String> = words.iter().map(|word| fold(word)).collect();
    // As it is written, and only then as it sounds, so that Cas is not taken for Kaz if both are here.
    named(&words, &heard, cast, false).or_else(|| named(&words, &heard, cast, true))
}

/// A name may be heard as this many words more than it has, like "con oa".
const SPLIT: usize = 2;
/// A shorter name sounds like too many other words.
const LEAST_SOUND: usize = 3;

fn named(words: &[&str], heard: &[String], cast: &Cast, by_sound: bool) -> Option<(Meant, bool)> {
    let how = |word: &str| if by_sound { sound(word) } else { word.to_string() };
    let hello = heard.iter().take_while(|w| GREETINGS.contains(&w.as_str())).count();
    let of = |name: &str| (name.split_whitespace().count(), how(&fold(name)));
    let mut names: Vec<(&str, (usize, String))> =
        cast.personas().iter().flat_map(|who| who.called().map(move |name| (who.id.as_str(), of(name)))).collect();
    if by_sound {
        // What was misheard is no name: "ee" for Ene would make "eh" one.
        names =
            cast.personas().iter().flat_map(|who| who.named().map(move |name| (who.id.as_str(), of(name)))).collect();
        names.retain(|(_, (_, name))| name.chars().count() >= LEAST_SOUND);
    }
    names.retain(|(_, (_, name))| !name.is_empty());
    // The longest first, so that "Ana María" is not taken for "Ana".
    names.sort_by_key(|(_, (count, _))| std::cmp::Reverse(*count));
    let is = |part: Option<&[String]>, name: &str| part.is_some_and(|part| how(&part.concat()) == name);
    // From each greeting on, because a name can start like one: "e and e". Gives where the rest starts.
    let starts = |(count, name): &(usize, String)| {
        let lengths = || (1..=count + SPLIT).rev();
        (0..=hello).find_map(|at| lengths().map(|n| at + n).find(|end| is(heard.get(at..*end), name)))
    };
    // Everybody's name at the start comes before anybody's at the end: "Ana, do you like Kaz?"
    if let Some((to, end)) = names.iter().find_map(|(to, name)| Some((to, starts(name)?))) {
        let rest = words[end..].join(" ");
        // Only a name is still something to answer.
        let text = if rest.is_empty() { words.join(" ") } else { rest };
        return Some((Meant { to: Some(to.to_string()), text }, true));
    }
    let ends = |(count, name): &(usize, String)| {
        (1..=count + SPLIT).any(|n| is(heard.len().checked_sub(n).and_then(|at| heard.get(at..)), name))
    };
    let (to, _) = names.iter().find(|(_, name)| ends(name))?;
    Some((Meant { to: Some(to.to_string()), text: words.join(" ") }, false))
}

/// The effect with this name, in any of the languages: `!effect rain`, `!effect lluvia`.
fn effect<'a>(name: &str, effects: &'a [Effect]) -> Option<&'a Effect> {
    let folded = |text: &str| text.split_whitespace().map(fold).collect::<Vec<_>>();
    let named = |effect: &Effect| {
        [&effect.name, effect.called(Language::English), effect.called(Language::Spanish)]
            .iter()
            .any(|called| folded(called) == folded(name))
    };
    effects.iter().find(|effect| named(effect))
}

/// What the host said into the mic, and to whom. It is talk and never a command. Nothing if it is for nobody here.
fn asked(text: &str, free: bool, cast: &Cast) -> Option<Cmd> {
    let Meant { to, text } = meant_for(text, free, cast)?;
    if !text.chars().any(char::is_alphanumeric) {
        return None;
    }
    let length = text.chars().count();
    if length > MAX_SPOKEN {
        tracing::warn!(length, most = MAX_SPOKEN, "what you said to her was too long, so she did nothing");
        return None;
    }
    Some(Cmd { cmd: Command::Talk, args: text, to })
}

/// As [`asked`], for a sentence that may have been cut into recordings. It is for whoever is named
/// first at the start of one of them, because a name can follow a breath: "... anyway. Ana, hello".
fn asked_in(heard: &Heard, free: bool, cast: &Cast) -> Option<Cmd> {
    if heard.more {
        return None;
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
    typed(chat).filter(|_| is_host(chat, host_id))
}

/// The name of an effect that a viewer typed, as it is in the list. `effects` are those open to viewers.
pub fn wish<'a>(chat: &Chat, host_id: Option<&str>, effects: &'a [Effect]) -> Option<&'a Effect> {
    let cmd = typed(chat).filter(|cmd| cmd.cmd == Command::Effect && !is_host(chat, host_id))?;
    effect(&cmd.args, effects)
}

/// A command as anybody could type it.
fn typed(chat: &Chat) -> Option<Cmd> {
    let line = chat.text.strip_prefix('!')?;
    let (name, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    let cmd = Cmd { cmd: Command::named(&name.to_ascii_lowercase()), args: args.trim().into(), to: None };
    named.then_some(cmd)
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
    const MAY: Grant = Grant { say: &[host::CMD, world::ASK], hear: &[twitch::CHAT, host::HEARD], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let cmd = if sig.topic == host::HEARD {
            let heard = sig.read::<Heard>();
            heard.and_then(|h| asked_in(&h, h.held || !self.needs_name, &self.cast))
        } else {
            let typed = sig.read().and_then(|chat| command(&chat, self.host_id.as_deref()));
            // `!talk Kaz, hi` is for Kaz, as it would be aloud.
            typed.map(|cmd| match meant_for(&cmd.args, true, &self.cast) {
                Some(Meant { to, text }) if cmd.cmd == Command::Talk => Cmd { args: text, to, ..cmd },
                // `!cancel coder` is about a session, and leaves a task alone.
                _ if cmd.cmd == Command::Cancel && self.names.agents.contains(&cmd.args.to_lowercase()) => {
                    Cmd { args: format!("session {}", cmd.args), ..cmd }
                }
                _ => cmd,
            })
        };
        let Some(cmd) = cmd else { return };
        out.say(host::CMD, json!(cmd));
        if cmd.cmd == Command::Effect {
            match effect(&cmd.args, &self.names.effects) {
                Some(effect) => {
                    out.say(world::ASK, json!(Ask { effect: effect.name.clone(), by: By::Host, size: None }))
                }
                None => {
                    let names: Vec<_> = self.names.effects.iter().map(|effect| effect.name.as_str()).collect();
                    tracing::warn!("you cannot bring such an effect. Those you can: {}", names.join(", "));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_settings::{
        cast::{Persona, Shared},
        effects,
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
        let meant = |text| meant_for(text, false, &cast).map(|m| (m.to.unwrap(), m.text));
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
        assert_eq!(meant_for("Cas, hi", false, &both).unwrap().to.as_deref(), Some("cas"));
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
    fn an_effect_is_known_by_its_name_in_any_language() {
        for effect in effects::all() {
            for name in [&effect.name, effect.called(Language::English), effect.called(Language::Spanish)] {
                assert_eq!(super::effect(&format!(" {name}."), effects::all()), Some(effect));
            }
        }
        assert_eq!(super::effect("", effects::all()), None);
        assert_eq!(super::effect("rain tomorrow", effects::all()), None);
    }

    #[test]
    fn what_is_said_is_talk_and_never_a_command() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz"])]);
        let talk = |args: &str, to: Option<&str>| {
            Some(Cmd { cmd: Command::Talk, args: args.into(), to: to.map(str::to_string) })
        };
        for text in ["shush", "Clear chat.", "!clear", "confirm 1 2 3 4", "New task, fix the readme."] {
            assert_eq!(asked(text, true, &cast), talk(text, None), "{text:?}");
            assert_eq!(asked(&format!("Oye Kaz, {text}"), false, &cast), talk(text, Some("kaz")), "{text:?}");
            assert_eq!(asked(text, false, &cast), None, "it names nobody");
        }
        assert_eq!(asked("  ", true, &cast), None);
        assert_eq!(asked(&"a ".repeat(600), true, &cast), None, "a mic left open");
    }

    #[test]
    fn a_sentence_that_was_cut_is_one_line() {
        let cast = cast(&[("ene", &["Ene"]), ("kaz", &["Kaz"])]);
        let heard = |parts: &[&str]| {
            let (text, before) = parts.split_last().unwrap();
            let before = before.iter().map(|part| part.to_string()).collect();
            asked_in(&Heard { text: text.to_string(), before, ..Default::default() }, false, &cast)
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
        assert_eq!(asked_in(&first, true, &cast), None, "it goes on");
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
                assert_eq!((meant.to.as_deref(), meant.text.as_str()), (Some(to), rest), "{text:?} {free}");
            }
        }
        assert_eq!(meant_for("hello there", false, &cast), None);
        assert_eq!(meant_for("hello there", true, &cast), Some(Meant { to: None, text: "hello there".into() }));
    }

    #[test]
    fn nobody_else_can_command() {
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

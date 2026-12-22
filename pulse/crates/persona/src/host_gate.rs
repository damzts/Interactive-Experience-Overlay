//! Turns the host's `!command` into `host.cmd`. Everyone else's chat stays data.

use pulse_wire::{host::Cmd, stage::Theme, twitch::Chat};

/// Spoken lines longer than this are a mic left open, not somebody talking to her.
const MAX_SPOKEN: usize = 300;

/// Words that may come before her name, in English and Spanish, as recognizers spell them.
const GREETINGS: [&str; 12] = ["hey", "hi", "hello", "ok", "okay", "hola", "oye", "ey", "oy", "y", "e", "and"];

/// What an open mic heard, if it was meant for her: a line that starts with one of the
/// `names`, without it, or one that ends with it. Greetings may come first. With no names
/// every line is hers, which is right for a mic that is only on while a key is held.
pub fn addressed(text: &str, names: &[String]) -> Option<String> {
    if names.is_empty() {
        return Some(text.into());
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let fold = |word: &str| word.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    let heard: Vec<String> = words.iter().map(|w| fold(w)).collect();
    let hello = heard.iter().take_while(|w| GREETINGS.contains(&w.as_str())).count();
    let names = names.iter().map(|n| n.split_whitespace().map(fold).collect::<Vec<_>>()).filter(|n| !n.is_empty());
    for name in names {
        // From each greeting on, because a name can start like one: "e and e".
        if let Some(at) = (0..=hello).find(|at| heard[*at..].starts_with(&name)) {
            let rest = words[at + name.len()..].join(" ");
            // Only her name is still something to answer.
            return Some(if rest.is_empty() { text.into() } else { rest });
        }
        if heard.ends_with(&name) {
            return Some(text.into());
        }
    }
    None
}

/// What the host said into the mic. A known phrase is that command, `say ...` makes her
/// say the rest, and anything else is talk for her to answer. Nothing here does more than
/// a typed command could, and the worst a misheard word does is one of these.
pub fn spoken(text: &str) -> Option<Cmd> {
    let text = text.trim();
    if !text.chars().any(char::is_alphanumeric) || text.chars().count() > MAX_SPOKEN {
        return None;
    }
    let words = text.trim_end_matches(['.', '!', '?']).to_ascii_lowercase();
    let cmd = |cmd: &str, args: &str| Some(Cmd { cmd: cmd.into(), args: args.into() });
    match words.as_str() {
        "shush" | "be quiet" | "stop talking" => cmd("shush", ""),
        "clear chat" | "clear the screen" => cmd("clear", ""),
        "read chat" => cmd("read", ""),
        "chat recap" => cmd("digest", ""),
        "start a vote" => cmd("vote", ""),
        "vote on the weather" => cmd("vote", "weather"),
        "vote on the theme" => cmd("vote", "theme"),
        "now playing" | "now playing nothing" => cmd("now", ""),
        "cancel errand" | "cancel the errand" => cmd("cancel", ""),
        _ => Some(phrase(text)),
    }
}

/// A spoken command with words after it, or else talk.
fn phrase(text: &str) -> Cmd {
    let cmd = |cmd: &str, args: &str| Cmd { cmd: cmd.into(), args: args.trim().into() };
    let after = |start: &str| {
        let head = text.get(..start.len())?;
        let rest = &text[start.len()..];
        // Some recognizers punctuate: "Say, hello".
        let whole = rest.starts_with([' ', ',', ':', '.']);
        (head.eq_ignore_ascii_case(start) && whole).then(|| rest.trim_start_matches([' ', ',', ':', '.']))
    };
    // A code is digits and nothing else, so "confirm my order" stays talk.
    let code = |rest: &&str| !rest.chars().any(char::is_alphabetic) && rest.chars().any(|c| c.is_ascii_digit());
    if let Some(rest) = after("say") {
        cmd("say", rest)
    } else if let Some(goal) = after("errand") {
        cmd("errand", goal)
    } else if let Some(on) = after("now playing") {
        cmd("now", on)
    } else if let Some(rest) = after("tell the agent") {
        cmd("answer", rest)
    } else if let Some(rest) = after("confirm").filter(code) {
        cmd("confirm", rest)
    } else if let Some(name) = after("theme").filter(|rest| Theme::named(rest).is_some()) {
        cmd("theme", name)
    } else {
        cmd("talk", text)
    }
}

/// The host is the broadcaster, or the configured `user_id`. Never a login: it can be renamed.
pub fn is_host(chat: &Chat, host_id: Option<&str>) -> bool {
    chat.badges.iter().any(|b| b == "broadcaster") || host_id.is_some_and(|id| !id.is_empty() && id == chat.user_id)
}

pub fn command(chat: &Chat, host_id: Option<&str>) -> Option<Cmd> {
    let line = chat.text.strip_prefix('!')?;
    let (name, args) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let named = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (named && is_host(chat, host_id)).then(|| Cmd { cmd: name.to_ascii_lowercase(), args: args.trim().into() })
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn the_host_is_known_by_id_or_broadcaster_badge() {
        let say = Some(Cmd { cmd: "say".into(), args: "hello there".into() });
        assert_eq!(command(&chat("7", "x", "", "!Say  hello there "), Some("7")), say);
        assert_eq!(command(&chat("9", "x", "broadcaster", "!say hello there"), None), say);
    }

    #[test]
    fn speech_is_a_command_only_when_it_is_the_whole_phrase() {
        let heard = |text| spoken(text).map(|c| (c.cmd, c.args));
        let is = |cmd: &str, args: &str| Some((cmd.to_string(), args.to_string()));
        assert_eq!(heard("Clear chat."), is("clear", ""));
        assert_eq!(heard("chat recap"), is("digest", ""));
        assert_eq!(heard("Say hello everyone"), is("say", "hello everyone"));
        assert_eq!(heard("Say, hello!"), is("say", "hello!"));
        assert_eq!(heard("should I clear chat"), is("talk", "should I clear chat"));
        assert_eq!(heard("Errand, fix the README."), is("errand", "fix the README."));
        assert_eq!(heard("Confirm 1 2 3 4."), is("confirm", "1 2 3 4."));
        assert_eq!(heard("confirm the order"), is("talk", "confirm the order"));
        assert_eq!(heard("Tell the agent, use tabs"), is("answer", "use tabs"));
        assert_eq!(heard("Cancel the errand."), is("cancel", ""));
        assert_eq!(heard("Theme amber terminal."), is("theme", "amber terminal."));
        assert_eq!(heard("theme songs are great"), is("talk", "theme songs are great"));
        assert_eq!(heard("Vote on the weather."), is("vote", "weather"));
        assert_eq!(heard("Now playing Elden Ring."), is("now", "Elden Ring."));
        assert_eq!(heard("Now playing nothing."), is("now", ""));
        assert_eq!(heard("now what do we do"), is("talk", "now what do we do"));
        assert_eq!(heard("sayonara friends"), is("talk", "sayonara friends"));
        assert_eq!(heard("  "), None);
        assert_eq!(spoken(&"a ".repeat(200)), None);
    }

    #[test]
    fn an_open_mic_is_hers_only_when_she_is_named() {
        let names = ["ene".to_string(), "e and e".to_string()];
        let to_her = |text| addressed(text, &names);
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
        assert_eq!(addressed("clear chat", &[]).as_deref(), Some("clear chat"), "a held key needs no name");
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

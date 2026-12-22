//! Turns the host's `!command` into `host.cmd`. Everyone else's chat stays data.

use pulse_wire::{host::Cmd, twitch::Chat};

/// Spoken lines longer than this are a mic left open, not somebody talking to her.
const MAX_SPOKEN: usize = 300;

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
    } else if let Some(rest) = after("tell the agent") {
        cmd("answer", rest)
    } else if let Some(rest) = after("confirm").filter(code) {
        cmd("confirm", rest)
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
        assert_eq!(heard("sayonara friends"), is("talk", "sayonara friends"));
        assert_eq!(heard("  "), None);
        assert_eq!(spoken(&"a ".repeat(200)), None);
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

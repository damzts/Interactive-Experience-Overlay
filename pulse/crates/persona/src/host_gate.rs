//! Turns the host's `!command` into `host.cmd`. Everyone else's chat stays data.

use pulse_wire::{host::Cmd, twitch::Chat};

/// All a spoken word may do. Speech recognition can be wrong, so nothing here is worse
/// than silencing her or wiping the screen.
pub const MIC_COMMANDS: [&str; 2] = ["shush", "clear"];

pub fn spoken(text: &str) -> Option<Cmd> {
    MIC_COMMANDS.contains(&text).then(|| Cmd { cmd: text.into(), args: String::new() })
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

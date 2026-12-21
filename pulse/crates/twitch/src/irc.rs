//! Twitch IRC line parsing. Pure functions, no I/O. Everything here is untrusted.

use pulse_wire::twitch::Chat;

/// Longer messages are cut. Twitch's own limit is 500 characters.
pub const MAX_TEXT: usize = 500;

#[derive(Debug, PartialEq)]
pub enum Line {
    Chat(Chat),
    /// Must be answered with `PONG <payload>` or Twitch drops the connection.
    Ping(String),
    /// Someone joined a channel; our own echo confirms our `JOIN`.
    Joined {
        nick: String,
        room: String,
    },
    /// Twitch is about to restart this server.
    Reconnect,
    Other,
}

pub fn parse(line: &str) -> Line {
    let mut rest = line.trim_end_matches(['\r', '\n']);
    let mut tags = "";
    if let Some(r) = rest.strip_prefix('@') {
        let (t, r) = r.split_once(' ').unwrap_or((r, ""));
        tags = t;
        rest = r;
    }
    let mut prefix = "";
    if let Some(r) = rest.strip_prefix(':') {
        let (p, r) = r.split_once(' ').unwrap_or((r, ""));
        prefix = p;
        rest = r;
    }
    let (cmd, params) = rest.split_once(' ').unwrap_or((rest, ""));
    let nick = prefix.split('!').next().unwrap_or("");
    match cmd {
        "PING" => Line::Ping(clean(params.strip_prefix(':').unwrap_or(params))),
        "RECONNECT" => Line::Reconnect,
        "JOIN" => Line::Joined { nick: clean(nick), room: clean(params.trim_start_matches([':', '#'])) },
        "PRIVMSG" => {
            let Some((room, text)) = params.split_once(" :") else { return Line::Other };
            let (text, action) = match text.strip_prefix("\u{1}ACTION ") {
                Some(t) => (t, true),
                None => (text, false),
            };
            let tag = |k: &str| {
                tags.split(';')
                    .find_map(|kv| kv.split_once('=').filter(|(key, _)| *key == k).map(|(_, v)| clean(&unescape(v))))
                    .filter(|v| !v.is_empty())
            };
            let login = clean(nick);
            Line::Chat(Chat {
                id: tag("id").unwrap_or_default(),
                room: clean(room.trim_start_matches('#')),
                user_id: tag("user-id").unwrap_or_default(),
                display: tag("display-name").unwrap_or_else(|| login.clone()),
                login,
                text: clean(text).chars().take(MAX_TEXT).collect(),
                at: tag("tmi-sent-ts").and_then(|t| t.parse().ok()).unwrap_or(0),
                color: tag("color").filter(|c| is_hex_color(c)),
                badges: tag("badges")
                    .map(|b| {
                        b.split(',')
                            .filter_map(|x| x.split('/').next())
                            .filter(|x| !x.is_empty())
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default(),
                action,
            })
        }
        _ => Line::Other,
    }
}

/// Drops control characters and the invisible ones that reorder text on screen.
fn clean(text: &str) -> String {
    let hidden = |c: char| {
        c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    text.chars().filter(|c| !hidden(*c)).collect()
}

fn is_hex_color(c: &str) -> bool {
    c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn unescape(v: &str) -> String {
    let mut out = String::with_capacity(v.len());
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some(':') => out.push(';'),
            Some('s') => out.push(' '),
            Some('r') => out.push('\r'),
            Some('n') => out.push('\n'),
            Some(o) => out.push(o),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn chat(line: &str) -> Chat {
        match parse(line) {
            Line::Chat(c) => c,
            other => panic!("not chat: {other:?}"),
        }
    }

    #[test]
    fn privmsg_with_tags() {
        let c = chat(
            "@badges=broadcaster/1,subscriber/12;color=#1E90FF;display-name=Cool\\sGuy;id=abc-1;tmi-sent-ts=1700000000000;user-id=4242 :coolguy!coolguy@coolguy.tmi.twitch.tv PRIVMSG #streamer :hello world",
        );
        assert_eq!(
            c,
            Chat {
                id: "abc-1".into(),
                room: "streamer".into(),
                login: "coolguy".into(),
                user_id: "4242".into(),
                display: "Cool Guy".into(),
                text: "hello world".into(),
                at: 1_700_000_000_000,
                color: Some("#1E90FF".into()),
                badges: vec!["broadcaster".into(), "subscriber".into()],
                action: false,
            }
        );
    }

    #[test]
    fn action_and_untagged() {
        let c = chat(":a!a@a.tmi.twitch.tv PRIVMSG #r :\u{1}ACTION waves\u{1}\r\n");
        assert!(c.action);
        assert_eq!((c.text.as_str(), c.display.as_str(), c.user_id.as_str()), ("waves", "a", ""));
    }

    #[test]
    fn hostile_text_is_defanged() {
        let long = "é".repeat(600);
        let c = chat(&format!("@color=red;display-name=a\\nb :a!a PRIVMSG #r :\u{202e}x\u{0}y{long}"));
        assert_eq!(c.display, "ab");
        assert_eq!(c.color, None);
        assert_eq!(c.text.chars().count(), MAX_TEXT);
        assert!(c.text.starts_with("xyé"));
    }

    #[test]
    fn control_lines_and_noise() {
        assert_eq!(parse("PING :tmi.twitch.tv"), Line::Ping("tmi.twitch.tv".into()));
        assert_eq!(parse(":tmi.twitch.tv RECONNECT"), Line::Reconnect);
        assert_eq!(
            parse(":justinfan1!justinfan1@x JOIN #streamer"),
            Line::Joined { nick: "justinfan1".into(), room: "streamer".into() }
        );
        assert_eq!(parse(":tmi.twitch.tv 001 justinfan1 :Welcome"), Line::Other);
        assert_eq!(parse(""), Line::Other);
    }

    proptest! {
        #[test]
        fn never_panics(line in "\\PC*|@?[ -~;=\\\\:#!\\x00-\\x1f]{0,80}( PRIVMSG #r :)?.*") {
            parse(&line);
        }
    }
}

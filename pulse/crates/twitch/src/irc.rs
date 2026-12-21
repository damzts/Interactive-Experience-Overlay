//! Twitch IRC line parsing. Pure functions, no I/O.

use pulse_wire::twitch::Chat;

#[derive(Debug, PartialEq)]
pub enum Line {
    Chat(Chat),
    /// Must be answered with `PONG <payload>` or Twitch drops the connection.
    Ping(String),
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
    match cmd {
        "PING" => Line::Ping(params.trim_start_matches(':').into()),
        "PRIVMSG" => {
            let Some((room, text)) = params.split_once(" :") else { return Line::Other };
            let user = prefix.split('!').next().unwrap_or("").to_string();
            let (text, action) = match text.strip_prefix("\u{1}ACTION ") {
                Some(t) => (t.trim_end_matches('\u{1}'), true),
                None => (text, false),
            };
            let tag = |k: &str| {
                tags.split(';').find_map(|kv| kv.split_once('=').filter(|(key, _)| *key == k).map(|(_, v)| unescape(v)))
            };
            Line::Chat(Chat {
                id: tag("id").unwrap_or_default(),
                room: room.trim_start_matches('#').into(),
                name: tag("display-name").filter(|n| !n.is_empty()).unwrap_or_else(|| user.clone()),
                user,
                text: text.into(),
                color: tag("color").filter(|c| !c.is_empty()),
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

    #[test]
    fn privmsg_with_tags() {
        let l = "@badges=moderator/1,subscriber/12;color=#1E90FF;display-name=Cool\\sGuy;id=abc-1 :coolguy!coolguy@coolguy.tmi.twitch.tv PRIVMSG #streamer :hello world";
        let Line::Chat(c) = parse(l) else { panic!("not chat") };
        assert_eq!(c.room, "streamer");
        assert_eq!(c.user, "coolguy");
        assert_eq!(c.name, "Cool Guy");
        assert_eq!(c.text, "hello world");
        assert_eq!(c.color.as_deref(), Some("#1E90FF"));
        assert_eq!(c.badges, vec!["moderator", "subscriber"]);
        assert_eq!(c.id, "abc-1");
        assert!(!c.action);
    }

    #[test]
    fn action_and_untagged() {
        let Line::Chat(c) = parse(":a!a@a.tmi.twitch.tv PRIVMSG #r :\u{1}ACTION waves\u{1}\r\n") else { panic!() };
        assert!(c.action);
        assert_eq!(c.text, "waves");
        assert_eq!(c.name, "a");
        assert_eq!(c.color, None);
    }

    #[test]
    fn ping_and_noise() {
        assert_eq!(parse("PING :tmi.twitch.tv"), Line::Ping("tmi.twitch.tv".into()));
        assert_eq!(parse(":tmi.twitch.tv 001 justinfan1 :Welcome"), Line::Other);
        assert_eq!(parse(""), Line::Other);
    }
}

//! Twitch IRC line parsing. Pure functions, no I/O. Everything here is untrusted.

use pulse_wire::{
    text::invisible,
    twitch::{Chat, Event, Happening, Removed, User},
};

/// Longer messages are cut. Twitch's own limit is 500 characters.
pub const MAX_TEXT: usize = 500;
/// Twitch's own account, which gives in the name of whoever wants to stay anonymous.
const ANONYMOUS: &str = "274598607";

#[derive(Debug, PartialEq)]
pub enum Line {
    Chat(Chat),
    Event(Event),
    Removed(Removed),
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
    let tag = |k: &str| {
        tags.split(';')
            .find_map(|kv| kv.split_once('=').filter(|(key, _)| *key == k).map(|(_, v)| clean(&unescape(v))))
            .filter(|v| !v.is_empty())
    };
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
            let login = clean(nick);
            let shown = kept(text);
            Line::Chat(Chat {
                id: tag("id").unwrap_or_default(),
                room: clean(room.trim_start_matches('#')),
                user_id: tag("user-id").unwrap_or_default(),
                display: tag("display-name").unwrap_or_else(|| login.clone()),
                login,
                emotes: tag("emotes").map(|e| emotes(&e, &shown)).unwrap_or_default(),
                text: shown.iter().take(MAX_TEXT).map(|(_, c)| c).collect(),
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
        "USERNOTICE" => match happening(tag) {
            Some(what) => Line::Event(Event {
                id: tag("id").unwrap_or_default(),
                room: clean(params.split(' ').next().unwrap_or("").trim_start_matches('#')),
                at: tag("tmi-sent-ts").and_then(|t| t.parse().ok()).unwrap_or(0),
                what,
            }),
            None => Line::Other,
        },
        "CLEARMSG" => tag("target-msg-id").map_or(Line::Other, |id| Line::Removed(Removed::Message { id })),
        // Without a name it is the whole chat.
        "CLEARCHAT" => match (tag("target-user-id"), params.contains(" :")) {
            (Some(user_id), _) => Line::Removed(Removed::Viewer { user_id }),
            (None, false) => Line::Removed(Removed::All),
            (None, true) => Line::Other,
        },
        _ => Line::Other,
    }
}

/// What a `USERNOTICE` announces. Nothing for a kind we do not use, and for one that lacks
/// what it should say.
fn happening(tag: impl Fn(&str) -> Option<String>) -> Option<Happening> {
    let number = |k: &str| tag(k)?.parse::<u32>().ok();
    let user = |id: &str, login: &str, display: &str| {
        let login = tag(login).unwrap_or_default();
        let display = tag(display).unwrap_or_else(|| login.clone());
        (!display.is_empty()).then(|| User { user_id: tag(id).unwrap_or_default(), login, display })
    };
    let who = || user("user-id", "login", "display-name");
    let anonymous = tag("user-id").as_deref() == Some(ANONYMOUS);
    let giver = || if anonymous { Some(None) } else { who().map(Some) };
    Some(match tag("msg-id")?.as_str() {
        "sub" => Happening::Sub { who: who()? },
        "resub" => Happening::Resub { who: who()?, months: number("msg-param-cumulative-months")? },
        // Part of a gift bomb, which its `submysterygift` already told. A hundred of these at
        // once would use up what this node may say, and chat would be lost with them.
        "subgift" if tag("msg-param-community-gift-id").is_some() => return None,
        "subgift" => Happening::Gift {
            from: giver()?,
            to: user("msg-param-recipient-id", "msg-param-recipient-user-name", "msg-param-recipient-display-name")?,
        },
        "submysterygift" => Happening::GiftBomb { from: giver()?, count: number("msg-param-mass-gift-count")? },
        "raid" => Happening::Raid { from: who()?, viewers: number("msg-param-viewerCount")? },
        _ => return None,
    })
}

/// Where the emotes are in the text that is left. `tag` is like `25:0-4,12-16/1902:6-10`, and it
/// counts the characters of the text as it was sent.
fn emotes(tag: &str, shown: &[(usize, char)]) -> Vec<(usize, usize)> {
    let moved = |at: usize| shown.partition_point(|&(was, _)| was < at);
    let places = tag.split('/').filter_map(|emote| emote.split_once(':')).flat_map(|(_, places)| places.split(','));
    let mut found: Vec<_> = places
        .filter_map(|place| {
            let (first, last) = place.split_once('-')?;
            Some((moved(first.parse().ok()?), moved(last.parse::<usize>().ok()?.checked_add(1)?)))
        })
        .filter(|&(start, end)| start < end && end <= MAX_TEXT)
        .collect();
    found.sort_unstable();
    found.dedup_by(|next, before| next.0 < before.1);
    found
}

pub(crate) fn clean(text: &str) -> String {
    kept(text).into_iter().map(|(_, c)| c).collect()
}

/// Drops what nobody sees, except the parts of an emoji. Each character comes with the place
/// that it had.
fn kept(text: &str) -> Vec<(usize, char)> {
    let mut shown: Vec<(usize, char)> = Vec::with_capacity(text.len());
    let mut rest = text.chars().enumerate().peekable();
    while let Some((at, c)) = rest.next() {
        let symbol = shown.last().is_some_and(|(_, c)| !c.is_ascii() && !c.is_alphanumeric());
        // A joiner, a style, or a letter of a flag. The keycap follows a plain digit.
        let part = matches!(c, '\u{200d}' | '\u{fe0e}' | '\u{fe0f}' | '\u{e0020}'..='\u{e007f}')
            && (symbol || rest.peek().is_some_and(|(_, c)| *c == '\u{20e3}'));
        if part || !invisible(c) {
            shown.push((at, c));
        }
    }
    shown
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
                emotes: vec![],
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
    fn invisible_characters_go_and_joined_emoji_stay_whole() {
        let kept = [
            "\u{1f3f3}\u{fe0f}\u{200d}\u{1f308} pride",
            "\u{1f469}\u{1f3fd}\u{200d}\u{1f4bb}",
            "\u{2764}\u{fe0f}",
            "1\u{fe0f}\u{20e3}",
            // The flag of Scotland.
            "\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}",
        ];
        for text in kept {
            assert_eq!(chat(&format!(":a!a PRIVMSG #r :{text}")).text, text);
        }
        for hidden in ["\u{ad}", "\u{200d}", "\u{2060}", "\u{fe0f}", "\u{34f}", "\u{e0067}", "\u{feff}"] {
            let c = chat(&format!("@display-name=B{hidden}o :a!a PRIVMSG #r :ba{hidden}d wo{hidden}rd"));
            assert_eq!((c.display.as_str(), c.text.as_str()), ("Bo", "bad word"), "{hidden:?}");
        }
        // Some chat programs add this, so that Twitch takes the same message twice.
        assert_eq!(chat(":a!a PRIVMSG #r :!1 \u{e0000}").text.trim(), "!1");
    }

    #[test]
    fn emotes_are_found_and_the_rest_are_words() {
        let words = |emotes: &str, text: &str| {
            let c = chat(&format!("@emotes={emotes};id=1 :a!a PRIVMSG #r :{text}"));
            let named: Vec<String> =
                c.emotes.iter().map(|&(start, end)| c.text.chars().skip(start).take(end - start).collect()).collect();
            (named.join(","), c.words())
        };
        let cases = [
            ("25:0-4,6-10,12-16", "Kappa Kappa Kappa", "Kappa,Kappa,Kappa", ""),
            ("1902:9-13/25:0-4", "Kappa hi Keepo there", "Kappa,Keepo", "hi  there"),
            // An emoji is one character, however many bytes it has.
            ("25:2-6", "\u{1f600} Kappa nice", "Kappa", "\u{1f600}  nice"),
            // What is dropped counted as well.
            ("25:3-7", "\u{ad}a Kappa nice", "Kappa", "a  nice"),
            ("25:6-10", "\u{1}ACTION waves Kappa\u{1}", "Kappa", "waves"),
            ("", "hello", "", "hello"),
            // Wrong places never break a message.
            ("25:4-1,x-2,3,900-904/:/25", "hello", "", "hello"),
            ("25:0-4,2-6", "Kappa hi", "Kappa", "hi"),
            ("25:0-18446744073709551615", "hello", "", "hello"),
        ];
        for (tag, text, emotes, rest) in cases {
            assert_eq!(words(tag, text), (emotes.into(), rest.into()), "{tag} {text:?}");
        }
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

    fn user(user_id: &str, login: &str, display: &str) -> User {
        User { user_id: user_id.into(), login: login.into(), display: display.into() }
    }

    fn event(line: &str) -> Option<Event> {
        match parse(line) {
            Line::Event(e) => Some(e),
            Line::Other => None,
            other => panic!("not an event: {other:?}"),
        }
    }

    /// The resub, gift and raid lines are the examples in Twitch's documentation. The others have
    /// the tags that its chat sent to an anonymous connection in December 2026, with other names.
    #[test]
    fn usernotices_become_events() {
        let resub = event(
            "@badge-info=;badges=staff/1,broadcaster/1,turbo/1;color=#008000;display-name=ronni;emotes=;id=db25007f-7a18-43eb-9379-80131e44d633;login=ronni;mod=0;msg-id=resub;msg-param-cumulative-months=6;msg-param-streak-months=2;msg-param-should-share-streak=1;msg-param-sub-plan=Prime;msg-param-sub-plan-name=Prime;room-id=12345678;subscriber=1;system-msg=ronni\\shas\\ssubscribed\\sfor\\s6\\smonths!;tmi-sent-ts=1507246572675;turbo=1;user-id=87654321;user-type=staff :tmi.twitch.tv USERNOTICE #dallas :Great stream -- keep it up!",
        );
        let want = Event {
            id: "db25007f-7a18-43eb-9379-80131e44d633".into(),
            room: "dallas".into(),
            at: 1_507_246_572_675,
            what: Happening::Resub { who: user("87654321", "ronni", "ronni"), months: 6 },
        };
        assert_eq!(resub, Some(want));

        let cases = [
            (
                "@display-name=Ana;id=1;login=ana;msg-id=sub;msg-param-cumulative-months=1;msg-param-months=0;msg-param-should-share-streak=0;msg-param-sub-plan=1000;system-msg=Ana\\ssubscribed\\sat\\sTier\\s1.;user-id=7 :tmi.twitch.tv USERNOTICE #r",
                Happening::Sub { who: user("7", "ana", "Ana") },
            ),
            (
                "@badge-info=;badges=staff/1,premium/1;color=#0000FF;display-name=TWW2;emotes=;id=e9176cd8;login=tww2;mod=0;msg-id=subgift;msg-param-months=1;msg-param-recipient-display-name=Mr_Woodchuck;msg-param-recipient-id=55554444;msg-param-recipient-user-name=mr_woodchuck;msg-param-sub-plan-name=House\\sof\\sNyoro~n;msg-param-sub-plan=1000;room-id=12345678;user-id=87654321;user-type=staff :tmi.twitch.tv USERNOTICE #forstycup",
                Happening::Gift {
                    from: Some(user("87654321", "tww2", "TWW2")),
                    to: user("55554444", "mr_woodchuck", "Mr_Woodchuck"),
                },
            ),
            (
                "@display-name=AnAnonymousGifter;id=2;login=ananonymousgifter;msg-id=subgift;msg-param-months=2;msg-param-recipient-display-name=Bo;msg-param-recipient-id=8;msg-param-recipient-user-name=bo;msg-param-sub-plan=1000;user-id=274598607 :tmi.twitch.tv USERNOTICE #r",
                Happening::Gift { from: None, to: user("8", "bo", "Bo") },
            ),
            (
                "@display-name=Cy;id=3;login=cy;msg-id=submysterygift;msg-param-community-gift-id=99;msg-param-mass-gift-count=20;msg-param-origin-id=99;msg-param-sender-count=100;msg-param-sub-plan=1000;user-id=9 :tmi.twitch.tv USERNOTICE #r",
                Happening::GiftBomb { from: Some(user("9", "cy", "Cy")), count: 20 },
            ),
            (
                "@display-name=AnAnonymousGifter;id=4;login=ananonymousgifter;msg-id=submysterygift;msg-param-community-gift-id=98;msg-param-mass-gift-count=10;msg-param-sub-plan=1000;user-id=274598607 :tmi.twitch.tv USERNOTICE #r",
                Happening::GiftBomb { from: None, count: 10 },
            ),
            (
                "@badge-info=;badges=turbo/1;color=#9ACD32;display-name=TestChannel;emotes=;id=3d830f12-795c-447d-af3c-ea05e40fbddb;login=testchannel;mod=0;msg-id=raid;msg-param-displayName=TestChannel;msg-param-login=testchannel;msg-param-viewerCount=15;room-id=33332222;subscriber=0;system-msg=15\\sraiders\\sfrom\\sTestChannel\\shave\\sjoined\\n!;tmi-sent-ts=1507246572675;turbo=1;user-id=123456;user-type= :tmi.twitch.tv USERNOTICE #othertestchannel",
                Happening::Raid { from: user("123456", "testchannel", "TestChannel"), viewers: 15 },
            ),
        ];
        for (line, what) in cases {
            assert_eq!(event(line).map(|e| e.what), Some(what));
        }
    }

    #[test]
    fn what_a_moderator_removes_is_told() {
        // The examples of dev.twitch.tv/docs/chat/irc.
        let cases = [
            (
                "@login=ronni;room-id=;target-msg-id=abc-123-def;tmi-sent-ts=1642720582342 :tmi.twitch.tv CLEARMSG #dallas :HeyGuys",
                Line::Removed(Removed::Message { id: "abc-123-def".into() }),
            ),
            (
                "@room-id=12345678;target-user-id=87654321;tmi-sent-ts=1642715756806 :tmi.twitch.tv CLEARCHAT #dallas :ronni",
                Line::Removed(Removed::Viewer { user_id: "87654321".into() }),
            ),
            (
                "@ban-duration=350;room-id=12345678;target-user-id=87654321;tmi-sent-ts=1642719320727 :tmi.twitch.tv CLEARCHAT #dallas :ronni",
                Line::Removed(Removed::Viewer { user_id: "87654321".into() }),
            ),
            (
                "@room-id=12345678;tmi-sent-ts=1642715695392 :tmi.twitch.tv CLEARCHAT #dallas",
                Line::Removed(Removed::All),
            ),
            (":tmi.twitch.tv CLEARCHAT #dallas :ronni", Line::Other),
            (":tmi.twitch.tv CLEARMSG #dallas :HeyGuys", Line::Other),
        ];
        for (line, want) in cases {
            assert_eq!(parse(line), want, "{line}");
        }
    }

    #[test]
    fn other_notices_are_ignored() {
        let lines = [
            // One of the gifts of a bomb.
            "@display-name=Cy;id=5;login=cy;msg-id=subgift;msg-param-community-gift-id=99;msg-param-gift-months=1;msg-param-months=4;msg-param-origin-id=99;msg-param-recipient-display-name=Bo;msg-param-recipient-id=8;msg-param-recipient-user-name=bo;user-id=9 :x USERNOTICE #r",
            "@display-name=Cy;login=cy;msg-id=announcement;user-id=9 :x USERNOTICE #r :hello",
            // Another channel's sub, during a shared chat.
            "@display-name=Cy;login=cy;msg-id=sharedchatnotice;source-msg-id=sub;user-id=9 :x USERNOTICE #r",
            "@display-name=Cy;login=cy;msg-id=raid;msg-param-viewerCount=lots;user-id=9 :x USERNOTICE #r",
            "@display-name=Cy;login=cy;msg-id=submysterygift;user-id=9 :x USERNOTICE #r",
            "@msg-id=sub :x USERNOTICE #r",
            ":x USERNOTICE #r",
        ];
        for line in lines {
            assert_eq!(event(line), None, "{line}");
        }
    }

    proptest! {
        #[test]
        fn never_panics(line in "\\PC*|@?[ -~;=\\\\:#!\\x00-\\x1f]{0,80}( PRIVMSG #r :)?.*") {
            parse(&line);
            parse(&format!("@msg-id=raid;{line} :x USERNOTICE #r"));
            parse(&format!("@emotes={line} :x PRIVMSG #r :{line}"));
        }
    }
}

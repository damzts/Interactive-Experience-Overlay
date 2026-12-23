//! What she says about subs, gifts, raids and new followers. Everything that arrives before she gets to
//! speak is thanked in one line, led by the biggest news.

use crate::{chat_reader, mouth::MAX_CHARS};
use pulse_core::cast::Who;
use pulse_link::rng::Rng;
use pulse_wire::{
    persona::{Mood, Offer},
    twitch::{Event, Happening, User},
};
use serde::Deserialize;
use std::cmp::Reverse;

/// How long the first event waits for others, so that a burst is one line.
const SETTLE_MS: u64 = 2_000;
/// When to stop waiting for the `done` of a line. The mouth keeps one for a minute at most
/// before it says it.
const GIVE_UP_MS: u64 = 120_000;
/// Twitch's own limit.
const NAME_CHARS: usize = 25;
/// More names than this become a number.
const NAMES: usize = 3;

/// The host's words for each event. An empty list keeps her silent about it.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lines {
    /// Stands in for an anonymous giver, and for a receiver whose name she may not say.
    someone: String,
    sub: Vec<String>,
    resub: Vec<String>,
    gift: Vec<String>,
    gifts: Vec<String>,
    raid: Vec<String>,
    follow: Vec<String>,
    /// For a crowd of followers, who are a number and have no names.
    follows: Vec<String>,
    /// Added when more than one thing happened.
    also: Vec<String>,
}

impl Default for Lines {
    fn default() -> Self {
        let lines = |all: &[&str]| all.iter().map(|l| l.to_string()).collect();
        Self {
            someone: "someone".into(),
            sub: lines(&[
                "Welcome aboard, {name}!",
                "A new subscriber! Hi, {name}, make yourself at home!",
                "Thank you for the sub, {name}!",
            ]),
            resub: lines(&[
                "{months} months with us! Thank you, {name}!",
                "Welcome back, {name}! That makes {months} months.",
                "Still here after {months} months, {name}? I like you.",
            ]),
            gift: lines(&[
                "Look, {name} gave {to} a sub! How kind!",
                "Aww, {name} got {to} a sub. That was sweet.",
                "One gift sub from {name}, for {to}! Thank you!",
            ]),
            gifts: lines(&[
                "Whoa! That's {count} gift subs from {name}! Thank you!",
                "Hold on, {name} just gave away {count} subs? All at once?",
                "It's raining subs! {count} of them, all from {name}!",
            ]),
            raid: lines(&[
                "A raid! It's {name}, with a party of {count}! Welcome in!",
                "Raid alert! Everyone say hi to {name} and a crew of {count}!",
                "Oh! Visitors! Welcome, {name}, and your party of {count}!",
            ]),
            follow: lines(&[
                "Oh, a new face! Hi, {name}, thanks for the follow!",
                "{name} is following us now. Nice to meet you!",
                "Thank you for the follow, {name}!",
            ]),
            follows: lines(&[
                "Whoa, {count} new followers at once! Hi, everyone!",
                "{count} of you just followed? Welcome, all of you!",
                "Hold on, where did {count} new followers come from? Hi!",
            ]),
            also: lines(&[
                "And thank you too, {names}!",
                "Thanks to {names} as well!",
                "Lots of love for {names} too!",
            ]),
        }
    }
}

impl Lines {
    /// Refuses a line that could not be said, so a typo shows at the start and not on stream.
    pub fn check(&self) -> Result<(), String> {
        let longest = "x".repeat(NAME_CHARS);
        let lists: [(&str, &[String], &[&str]); 8] = [
            ("sub", &self.sub, &["name"]),
            ("resub", &self.resub, &["name", "months"]),
            ("gift", &self.gift, &["name", "to"]),
            ("gifts", &self.gifts, &["name", "count"]),
            ("raid", &self.raid, &["name", "count"]),
            ("follow", &self.follow, &["name"]),
            ("follows", &self.follows, &["count"]),
            ("also", &self.also, &["names"]),
        ];
        for (event, lines, keys) in lists {
            let words: Vec<_> = keys.iter().map(|k| (*k, longest.clone())).collect();
            for line in lines {
                let filled = fill(line, &words).ok_or_else(|| {
                    let known: Vec<_> = keys.iter().map(|k| format!("{{{k}}}")).collect();
                    format!("[events] {event}: {line:?} may only use {}", known.join(" and "))
                })?;
                if filled.chars().count() > MAX_CHARS {
                    return Err(format!("[events] {event}: {line:?} is too long to say"));
                }
            }
        }
        Ok(())
    }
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

struct News {
    /// Which event leads the line: first by kind, then by size.
    size: (u8, u32),
    /// Nothing for an anonymous giver.
    who: Option<String>,
    text: String,
    mood: Mood,
    at: u64,
}

pub struct Thanks {
    pub(crate) who: Who,
    lines: Lines,
    deny: Vec<String>,
    rng: Rng,
    news: Vec<News>,
    /// The line offered last, and when to stop waiting for its `done`.
    open: Option<(String, u64)>,
    offered: u64,
}

impl Thanks {
    pub fn new(lines: Lines, deny: &[String], seed: u64) -> Self {
        Self {
            who: Who::default(),
            lines,
            deny: deny.to_vec(),
            rng: Rng::new(seed),
            news: vec![],
            open: None,
            offered: 0,
        }
    }

    /// The name as she may say it.
    fn name(&self, user: &User) -> Option<String> {
        chat_reader::clean(&user.display, &self.deny, NAME_CHARS)
    }

    pub fn hear(&mut self, event: &Event, now: u64) {
        let news = self.told(&event.what, now);
        self.news.extend(news);
    }

    /// Nothing if the name is not fit to say, or the host left this event without a line.
    fn told(&mut self, what: &Happening, at: u64) -> Option<News> {
        let someone = || self.lines.someone.clone();
        let giver = |from: &Option<User>| match from {
            Some(user) => self.name(user).map(Some),
            None => Some(None),
        };
        let l = &self.lines;
        let (size, who, lines, more, mood) = match what {
            Happening::Resub { who, months } if *months > 1 => {
                ((2, *months), Some(self.name(who)?), &l.resub, vec![("months", months.to_string())], Mood::Happy)
            }
            Happening::Sub { who } | Happening::Resub { who, .. } => {
                ((1, 0), Some(self.name(who)?), &l.sub, vec![], Mood::Happy)
            }
            Happening::Gift { from, to } => {
                let to = self.name(to).unwrap_or_else(someone);
                ((3, 1), giver(from)?, &l.gift, vec![("to", to)], Mood::Happy)
            }
            Happening::GiftBomb { from, count: 1 } => {
                ((3, 1), giver(from)?, &l.gift, vec![("to", someone())], Mood::Happy)
            }
            Happening::GiftBomb { from, count } => {
                ((4, *count), giver(from)?, &l.gifts, vec![("count", count.to_string())], Mood::Excited)
            }
            Happening::Raid { from, viewers } => {
                ((5, *viewers), Some(self.name(from)?), &l.raid, vec![("count", viewers.to_string())], Mood::Excited)
            }
            Happening::Follow { who } => ((0, 0), Some(self.name(who)?), &l.follow, vec![], Mood::Happy),
            Happening::Follows { count } => {
                ((0, *count), None, &l.follows, vec![("count", count.to_string())], Mood::Happy)
            }
        };
        let mut words = more;
        words.push(("name", who.clone().unwrap_or_else(someone)));
        let text = fill(pick(&mut self.rng, lines)?, &words)?;
        Some(News { size, who, text, mood, at })
    }

    pub fn finished(&mut self, line_id: &str) {
        self.open.take_if(|(id, _)| id == line_id);
    }

    /// One line for all that happened, once the burst has settled and the last line is over.
    pub fn due(&mut self, now: u64) -> Option<Offer> {
        let settled = self.news.first().is_some_and(|first| now.saturating_sub(first.at) >= SETTLE_MS);
        if !settled || self.open.as_ref().is_some_and(|(_, until)| now < *until) {
            return None;
        }
        let mut news = std::mem::take(&mut self.news);
        news.sort_by_key(|n| Reverse(n.size));
        let mut news = news.into_iter();
        let lead = news.next()?;
        let mut names: Vec<String> = vec![];
        for name in news.filter_map(|n| n.who) {
            if lead.who.as_ref() != Some(&name) && !names.contains(&name) {
                names.push(name);
            }
        }
        let mut text = lead.text;
        if let Some(also) = self.also(names)
            && text.chars().count() + 1 + also.chars().count() <= MAX_CHARS
        {
            text = format!("{text} {also}");
        }
        self.offered += 1;
        let line_id = format!("thanks-{}", self.offered);
        self.open = Some((line_id.clone(), now.saturating_add(GIVE_UP_MS)));
        Some(Offer { line_id, text, mood: lead.mood, about: None, persona: self.who.turn() })
    }

    fn also(&mut self, mut names: Vec<String>) -> Option<String> {
        if names.is_empty() {
            return None;
        }
        if names.len() > NAMES {
            let more = names.split_off(NAMES).len();
            names.push(format!("+{more}"));
        }
        fill(pick(&mut self.rng, &self.lines.also)?, &[("names", names.join(", "))])
    }
}

fn pick<'a>(rng: &mut Rng, lines: &'a [String]) -> Option<&'a String> {
    lines.get(rng.range(0, lines.len() as u64) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(name: &str) -> User {
        User { user_id: name.into(), login: name.to_lowercase(), display: name.into() }
    }

    fn sub(name: &str) -> Happening {
        Happening::Sub { who: user(name) }
    }

    fn follow(name: &str) -> Happening {
        Happening::Follow { who: user(name) }
    }

    fn bomb(name: &str, count: u32) -> Happening {
        Happening::GiftBomb { from: Some(user(name)), count }
    }

    /// One line for each event, so that a test can spell out what is said.
    fn plain() -> Lines {
        toml::from_str(
            "sub = ['Hi {name}.']\nresub = ['{name}: {months} months.']\ngift = ['{name} to {to}.']\n\
             gifts = ['{name} gave {count}.']\nraid = ['{name} with {count}.']\nfollow = ['Hello {name}.']\n\
             follows = ['{count} at once.']\nalso = ['Also {names}.']",
        )
        .unwrap()
    }

    fn thanks(deny: &[&str]) -> Thanks {
        Thanks::new(plain(), &deny.iter().map(|d| d.to_string()).collect::<Vec<_>>(), 1)
    }

    fn hear(thanks: &mut Thanks, what: Happening, now: u64) {
        thanks.hear(&Event { id: "e".into(), room: "r".into(), at: 0, what }, now);
    }

    /// The line for events that arrive together, and its mood.
    fn said(thanks: &mut Thanks, events: Vec<Happening>) -> Option<(String, Mood)> {
        for what in events {
            hear(thanks, what, 0);
        }
        thanks.due(SETTLE_MS).map(|offer| (offer.text, offer.mood))
    }

    #[test]
    fn each_event_has_its_line_and_mood() {
        let from = |name| Some(user(name));
        let cases = [
            (sub("Ana"), "Hi Ana.", Mood::Happy),
            (Happening::Resub { who: user("Ana"), months: 6 }, "Ana: 6 months.", Mood::Happy),
            (Happening::Resub { who: user("Ana"), months: 1 }, "Hi Ana.", Mood::Happy),
            (Happening::Gift { from: from("Ana"), to: user("Bo") }, "Ana to Bo.", Mood::Happy),
            (Happening::Gift { from: None, to: user("Bo") }, "someone to Bo.", Mood::Happy),
            (bomb("Ana", 1), "Ana to someone.", Mood::Happy),
            (bomb("Ana", 20), "Ana gave 20.", Mood::Excited),
            (Happening::GiftBomb { from: None, count: 5 }, "someone gave 5.", Mood::Excited),
            (Happening::Raid { from: user("Ana"), viewers: 15 }, "Ana with 15.", Mood::Excited),
            (follow("Ana"), "Hello Ana.", Mood::Happy),
            (Happening::Follows { count: 300 }, "300 at once.", Mood::Happy),
        ];
        for (what, line, mood) in cases {
            assert_eq!(said(&mut thanks(&[]), vec![what]), Some((line.into(), mood)));
        }
    }

    #[test]
    fn a_burst_is_one_line_led_by_the_biggest_news() {
        let raid = Happening::Raid { from: user("Raider"), viewers: 40 };
        let events = vec![sub("Ana"), sub("Bo"), bomb("Cy", 10), raid, sub("Bo"), sub("Raider"), sub("Di"), sub("Ed")];
        let mut thanks = thanks(&[]);
        assert_eq!(said(&mut thanks, events).unwrap().0, "Raider with 40. Also Cy, Ana, Bo, +2.");
        assert_eq!(thanks.due(u64::MAX), None, "all of it was said");
    }

    #[test]
    fn a_follow_is_the_smallest_news() {
        let crowd = || Happening::Follows { count: 300 };
        assert_eq!(said(&mut thanks(&[]), vec![follow("Ana"), sub("Bo")]).unwrap().0, "Hi Bo. Also Ana.");
        assert_eq!(said(&mut thanks(&[]), vec![crowd(), sub("Bo")]).unwrap().0, "Hi Bo.");
        assert_eq!(said(&mut thanks(&[]), vec![follow("Ana"), crowd()]).unwrap().0, "300 at once. Also Ana.");
    }

    #[test]
    fn what_happens_during_a_line_waits_for_its_end() {
        let mut thanks = thanks(&[]);
        hear(&mut thanks, sub("Ana"), 0);
        assert_eq!(thanks.due(SETTLE_MS - 1), None, "others may follow");
        let first = thanks.due(SETTLE_MS).unwrap();
        hear(&mut thanks, sub("Bo"), 3_000);
        hear(&mut thanks, sub("Cy"), 9_000);
        thanks.finished("a line of somebody else");
        assert_eq!(thanks.due(11_000), None);
        thanks.finished(&first.line_id);
        let second = thanks.due(11_000).unwrap();
        assert_eq!(second.text, "Hi Bo. Also Cy.");
        assert_ne!(second.line_id, first.line_id);

        hear(&mut thanks, sub("Di"), 12_000);
        assert_eq!(thanks.due(60_000), None);
        assert!(thanks.due(11_000 + GIVE_UP_MS).is_some(), "a lost `done` does not silence her");
    }

    #[test]
    fn thanks_go_round() {
        let mut thanks = thanks(&[]);
        thanks.who = vec!["kaz".to_string(), "ene".into()].into();
        let mut by = |now| {
            hear(&mut thanks, sub("Vee"), now);
            let offer = thanks.due(now + 60_000).unwrap();
            thanks.finished(&offer.line_id);
            offer.persona
        };
        assert_eq!([by(0), by(100_000), by(200_000)].map(Option::unwrap), ["kaz", "ene", "kaz"]);
    }

    #[test]
    fn a_name_she_may_not_say_is_never_said() {
        let bad = || user("xBADWORDx");
        let deny = &["*badword*"];
        for what in [
            sub("xBADWORDx"),
            Happening::Raid { from: bad(), viewers: 9 },
            bomb("xBADWORDx", 5),
            sub("www.evil.example"),
            sub("..."),
            follow("xBADWORDx"),
        ] {
            assert_eq!(said(&mut thanks(deny), vec![what]), None);
        }
        let gift = Happening::Gift { from: Some(user("Ana")), to: bad() };
        assert_eq!(said(&mut thanks(deny), vec![gift]).unwrap().0, "Ana to someone.");
        assert_eq!(said(&mut thanks(deny), vec![sub("Ana"), sub("xBADWORDx")]).unwrap().0, "Hi Ana.");
        assert_eq!(said(&mut thanks(&[]), vec![sub("{name}{x}")]).unwrap().0, "Hi {name}{x}.");
    }

    #[test]
    fn her_own_lines_are_sayable_and_vary_with_the_seed() {
        Lines::default().check().unwrap();
        let line = |seed| said(&mut Thanks::new(Lines::default(), &[], seed), vec![sub("Ana")]).unwrap().0;
        assert_eq!(line(3), line(3));
        let all: std::collections::HashSet<String> = (0..30).map(line).collect();
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|l| l.contains("Ana")));
    }

    #[test]
    fn an_empty_list_is_silence_and_a_wrong_line_is_refused() {
        let mut quiet = Thanks::new(Lines { sub: vec![], ..plain() }, &[], 1);
        assert_eq!(said(&mut quiet, vec![sub("Ana")]), None);
        let long = "a".repeat(180) + "{name}";
        for (line, why) in [("Hi {nmae}", "may only use {name}"), ("Hi {name", "may only use"), (&long, "too long")] {
            let lines = Lines { sub: vec![line.into()], ..plain() };
            assert!(lines.check().unwrap_err().contains(why), "{line}");
        }
    }
}

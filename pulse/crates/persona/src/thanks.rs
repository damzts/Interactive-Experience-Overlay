//! What she says about subs, gifts, raids and new followers. Everything that arrives before she gets to
//! speak is thanked in one line, led by the biggest news.

use crate::{
    mouth::MAX_CHARS,
    phrasebook::{self, NAME_CHARS, Phrasebook, Word},
};
use pulse_core::{
    Language,
    config::{Alert, Events},
    text::clean,
};
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal,
    persona::{self, Done, Offer},
    twitch::{self, Event, Happening, User},
};
use serde_json::json;
use std::{cmp::Reverse, time::Duration};

/// How long the first event waits for others, so that a burst is one line.
const SETTLE_MS: u64 = 2_000;
/// When to stop waiting for the `done` of a line. The mouth keeps one for a minute at most
/// before it says it.
const GIVE_UP_MS: u64 = 120_000;
/// More names than this become a number.
const NAMES: usize = 3;

struct News {
    /// Which event leads the line: first by kind, then by size.
    size: (Alert, u32),
    about: phrasebook::Event,
    /// Nothing for an anonymous giver, and for a crowd.
    who: Option<String>,
    /// What else its line may tell.
    more: Vec<Word>,
    at: u64,
}

pub struct Thanks {
    events: Events,
    book: Phrasebook,
    deny: Vec<String>,
    news: Vec<News>,
    /// The line offered last, and when to stop waiting for its `done`.
    open: Option<(String, u64)>,
    offered: u64,
}

impl Thanks {
    pub fn new(events: Events, book: Phrasebook, deny: &[String]) -> Self {
        Self { events, book, deny: deny.to_vec(), news: vec![], open: None, offered: 0 }
    }

    /// The name as she may say it.
    fn name(&self, user: &User) -> Option<String> {
        clean(&user.display, &self.deny, NAME_CHARS)
    }

    pub fn hear(&mut self, event: &Event, now: u64) {
        let news = self.told(&event.what, now);
        self.news.extend(news.filter(|News { size: (kind, size), .. }| self.events.reacts(*kind, *size)));
    }

    /// Nothing if the name is not fit to say.
    fn told(&self, what: &Happening, at: u64) -> Option<News> {
        use phrasebook::Event;
        let giver = |from: &Option<User>| match from {
            Some(user) => self.name(user).map(Some),
            None => Some(None),
        };
        let number = |place, n: &u32| vec![(place, Some(n.to_string()))];
        let (size, about, who, more) = match what {
            Happening::Follow { who } => ((Alert::Follow, 0), Event::Follow, Some(self.name(who)?), vec![]),
            Happening::Follows { count } => ((Alert::Follow, *count), Event::Follows, None, number("count", count)),
            Happening::Resub { who, months } if *months > 1 => {
                ((Alert::Resub, *months), Event::Resub, Some(self.name(who)?), number("months", months))
            }
            Happening::Sub { who } | Happening::Resub { who, .. } => {
                ((Alert::Sub, 0), Event::Sub, Some(self.name(who)?), vec![])
            }
            Happening::Gift { from, to } => ((Alert::Gift, 1), Event::Gift, giver(from)?, vec![("to", self.name(to))]),
            Happening::GiftBomb { from, count: 1 } => ((Alert::Gift, 1), Event::Gift, giver(from)?, vec![("to", None)]),
            Happening::GiftBomb { from, count } => {
                ((Alert::Gifts, *count), Event::Gifts, giver(from)?, number("count", count))
            }
            Happening::Raid { from, viewers } => {
                ((Alert::Raid, *viewers), Event::Raid, Some(self.name(from)?), number("count", viewers))
            }
        };
        Some(News { size, about, who, more, at })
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
        let words = [lead.more, vec![("name", lead.who)]].concat();
        let (persona, said) =
            self.events.who(lead.size.0).turn_with(|id| self.book.about(lead.about, &words, id, None))?;
        let mut text = said.text;
        if let Some(also) = self.also(names, persona.as_deref(), said.language)
            && text.chars().count() + 1 + also.chars().count() <= MAX_CHARS
        {
            text = format!("{text} {also}");
        }
        self.offered += 1;
        let line_id = format!("thanks-{}", self.offered);
        self.open = Some((line_id.clone(), now.saturating_add(GIVE_UP_MS)));
        Some(Offer { line_id, text, mood: said.mood, about: None, persona })
    }

    /// The rest of the news, from the same persona and in the language of the line it follows.
    fn also(&mut self, mut names: Vec<String>, persona: Option<&str>, language: Language) -> Option<String> {
        if names.is_empty() {
            return None;
        }
        if names.len() > NAMES {
            let more = names.split_off(NAMES).len();
            names.push(format!("+{more}"));
        }
        let names = [("names", Some(names.join(", ")))];
        Some(self.book.about(phrasebook::Event::Also, &names, persona, Some(language))?.text)
    }
}

/// Thanks people for subs, gifts, raids and follows. As `attention`, because the gaps of the other
/// kinds are shared with chat, and a line that meets one is lost.
pub struct ThanksNode {
    thanks: Thanks,
}

impl ThanksNode {
    pub fn new(events: Events, book: Phrasebook, deny: &[String]) -> Self {
        Self { thanks: Thanks::new(events, book, deny) }
    }
}

impl Node for ThanksNode {
    const WHO: &str = "thanks";
    const MAY: Grant = Grant { say: &[persona::OFFER_ATTENTION], hear: &[twitch::EVENT, persona::DONE], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        if sig.topic == twitch::EVENT {
            if let Some(event) = sig.read() {
                self.thanks.hear(&event, steady_ms());
            }
        } else if let Some(done) = sig.read::<Done>() {
            self.thanks.finished(&done.line_id);
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(offer) = self.thanks.due(now) {
            out.say(persona::OFFER_ATTENTION, json!(offer));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrasebook::tests::cast;
    use pulse_core::config::Config;
    use pulse_wire::persona::Mood;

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
    const PLAIN: &str = "line = [{ event = 'sub', text = 'Hi {name}.' }, { event = 'resub', text = '{name}: {months} months.' },\n\
        { event = 'gift', text = '{name} to {to}.' }, { event = 'gifts', text = '{name} gave {count}.' },\n\
        { event = 'raid', text = '{name} with {count}.' }, { event = 'follow', text = 'Hello {name}.' },\n\
        { event = 'follows', text = '{count} at once.' }, { event = 'also', text = 'Also {names}.' }]";

    /// Kaz is the main one, and speaks only English.
    fn with(lines: &str, deny: &[&str], seed: u64) -> Thanks {
        with_events(Events::default(), lines, deny, seed)
    }

    fn with_events(events: Events, lines: &str, deny: &[&str], seed: u64) -> Thanks {
        let cast = cast(&[("kaz", &[]), ("ene", &["Spanish", "English"])]);
        let book = Phrasebook::parse(lines, &cast, seed).unwrap();
        Thanks::new(events, book, &deny.iter().map(|d| d.to_string()).collect::<Vec<_>>())
    }

    fn thanks(deny: &[&str]) -> Thanks {
        with(PLAIN, deny, 1)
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
        thanks.events.who = vec!["kaz".to_string(), "ene".into()].into();
        let mut by = |now| {
            hear(&mut thanks, sub("Vee"), now);
            let offer = thanks.due(now + 60_000).unwrap();
            thanks.finished(&offer.line_id);
            offer.persona
        };
        assert_eq!([by(0), by(100_000), by(200_000)].map(Option::unwrap), ["kaz", "ene", "kaz"]);
    }

    /// Kaz thanks for everything, Ene for raids of 10 or more, and nobody for follows or for fewer than 5 gifts.
    fn some() -> Thanks {
        let config = "[cast]\nmain = 'kaz'\n[persona.kaz]\nname = 'Kaz'\ncharacter = 'x'\n\
            [persona.ene]\nname = 'Ene'\ncharacter = 'x'\n[events]\nwho = ['kaz']\n[events.follow]\non = false\n\
            [events.gifts]\nleast = 5\n[events.raid]\nwho = ['ene']\nleast = 10";
        with_events(Config::parse(config).unwrap().events.unwrap(), PLAIN, &[], 1)
    }

    #[test]
    fn the_biggest_news_of_a_burst_decides_who_says_it() {
        let raid = |viewers| Happening::Raid { from: user("Raider"), viewers };
        let by = |events: Vec<Happening>| {
            let mut thanks = some();
            events.into_iter().for_each(|what| hear(&mut thanks, what, 0));
            thanks.due(SETTLE_MS).map(|offer| (offer.persona.unwrap(), offer.text))
        };
        let said = |id: &str, text: &str| Some((id.to_string(), text.to_string()));
        assert_eq!(by(vec![sub("Ana"), raid(10)]), said("ene", "Raider with 10. Also Ana."));
        assert_eq!(by(vec![sub("Ana")]), said("kaz", "Hi Ana."));
        assert_eq!(
            by(vec![sub("Ana"), raid(9), bomb("Cy", 4), follow("Bo")]),
            said("kaz", "Hi Ana."),
            "not even in `also`"
        );
        assert_eq!(by(vec![raid(9), follow("Bo"), Happening::Follows { count: 300 }]), None);
        assert_eq!(by(vec![bomb("Cy", 5)]), said("kaz", "Cy gave 5."));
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
    fn the_built_in_lines_vary_with_the_seed() {
        let line = |seed| said(&mut with("", &[], seed), vec![sub("Ana")]).unwrap().0;
        assert_eq!(line(3), line(3));
        let all: std::collections::HashSet<String> = (0..30).map(line).collect();
        assert_eq!(all.len(), 3);
        assert!(all.iter().all(|l| l.contains("Ana")));
    }

    #[test]
    fn a_line_and_what_is_added_to_it_are_in_one_language() {
        let lines = "line = [{ event = 'sub', text = 'Hi {name}.', language = 'English' },\n\
            { event = 'sub', text = 'Hola {name}.', language = 'Spanish' },\n\
            { event = 'also', text = 'Also {names}.', language = 'English' },\n\
            { event = 'also', text = 'Y {names}.', language = 'Spanish' }]";
        let mut seen = std::collections::BTreeSet::new();
        for seed in 0..30 {
            let mut thanks = with(lines, &[], seed);
            thanks.events.who = vec!["ene".to_string()].into();
            seen.insert(said(&mut thanks, vec![sub("Ana"), sub("Bo")]).unwrap().0);
        }
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), ["Hi Ana. Also Bo.", "Hola Ana. Y Bo."]);
    }
}

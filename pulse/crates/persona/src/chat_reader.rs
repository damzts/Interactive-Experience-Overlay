//! Picks the chat line that a persona may read aloud. Anything from chat that the persona says
//! is public, so it is bounded here, before it is offered.

use crate::host_gate::is_host;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::{
    Language,
    cast::{Cast, Who},
    rest::Rests,
    system,
    text::{clean, denied},
};
use pulse_wire::{
    Signal, host,
    persona::{self, Done, Offer, Speak},
    stage::{self, ReaderProps},
    twitch::{self, Chat, Origin, Removed},
};
use serde_json::json;
use std::{collections::HashMap, time::Duration};

/// The words of a message as they may be said, or nothing if they or the name are not fit to repeat.
fn public_words(chat: &Chat, deny: &[String]) -> Option<String> {
    let words = clean(&chat.words(), deny, system::get().chat.read_letters)?;
    (!denied(&format!("{}: {words}", chat.display), deny)).then_some(words)
}

/// The sentence to say for a message.
fn says(language: Language, name: &str, words: &str) -> String {
    match language {
        Language::English => format!("{name} says: {words}"),
        Language::Spanish => format!("{name} dice: {words}"),
    }
}

struct Candidate {
    from: Origin,
    name: String,
    words: String,
    at: u64,
}

/// Reads chat by itself when the persona is free, newest fit line first. A line waits
/// out whatever is being said, so nothing is lost by arriving at a busy moment.
struct ChatReader {
    cast: Cast,
    pub(crate) who: Who,
    rests: Rests,
    /// Read unasked once this many fit messages have arrived. Zero is only on `!read`.
    every: u64,
    /// Between two unasked reads.
    gap_ms: u64,
    /// The same author is not read unasked twice within this.
    viewer_gap_ms: u64,
    unread: u64,
    latest: Option<Candidate>,
    read_at: HashMap<String, u64>,
    last_read: Option<u64>,
    reads: u64,
    /// The last line offered, until it ends.
    offered: Option<(String, Candidate)>,
    /// The line being said, and when to stop waiting for its `done`.
    busy: Option<(String, u64)>,
    free_since: Option<u64>,
}

impl ChatReader {
    pub fn new(every: u64, gap_ms: u64, viewer_gap_ms: u64, cast: &Cast) -> Self {
        Self {
            cast: cast.clone(),
            who: Who::default(),
            rests: Rests::new(cast),
            every,
            gap_ms,
            viewer_gap_ms,
            unread: 0,
            latest: None,
            read_at: HashMap::new(),
            last_read: None,
            reads: 0,
            offered: None,
            busy: None,
            free_since: None,
        }
    }

    pub fn hear(&mut self, chat: &Chat, now: u64) {
        if let Some(words) = public_words(chat, &self.cast.deny) {
            self.latest = Some(Candidate { from: chat.origin(), name: chat.display.clone(), words, at: now });
            self.unread += 1;
        }
    }

    pub fn forget(&mut self, removed: &Removed) {
        if self.latest.take_if(|c| removed.covers(&c.from)).is_some() {
            self.unread = self.unread.saturating_sub(1);
        }
        self.offered.take_if(|(_, c)| removed.covers(&c.from));
    }

    pub fn speaking(&mut self, line_id: &str, now: u64, est_ms: u64) {
        // Its clip may last longer than the estimate. After that its `done` was missed.
        self.busy = Some((line_id.into(), now.saturating_add(est_ms + system::get().longest_clip_ms())));
    }

    pub fn finished(&mut self, done: &Done, now: u64) {
        if self.busy.as_ref().is_some_and(|(id, _)| *id == done.line_id) {
            self.busy = None;
            self.free_since = Some(now);
        }
        if let Some((_, read)) = self.offered.take_if(|(id, _)| *id == done.line_id)
            && matches!(done.why.as_deref(), Some("rate" | "full" | "stale"))
        {
            // Nobody heard it, so `!read` still finds it.
            self.latest.get_or_insert(read);
        }
    }

    /// The newest fit line, once, by whoever's turn it is. This is what `!read` asks for.
    pub fn read(&mut self, now: u64) -> Option<Offer> {
        self.latest.as_ref()?;
        let by = self.who.turn();
        self.read_by(by, now)
    }

    fn read_by(&mut self, persona: Option<String>, now: u64) -> Option<Offer> {
        let next = self.latest.take()?;
        self.unread = 0;
        self.last_read = Some(now);
        self.read_at.retain(|_, at| now.saturating_sub(*at) < self.viewer_gap_ms);
        self.read_at.insert(next.from.user_id.clone(), now);
        self.reads += 1;
        let line_id = format!("read-{}", self.reads);
        let text = says(self.cast.get(persona.as_deref()).language(), &next.name, &next.words);
        let about = Some(next.from.clone());
        self.offered = Some((line_id.clone(), next));
        Some(Offer { line_id, text, persona, mood: Default::default(), about })
    }

    /// A line to read unasked, if this is the moment for one.
    pub fn due(&mut self, now: u64) -> Option<Offer> {
        let waited = |since: Option<u64>, ms: u64| since.is_none_or(|at| now.saturating_sub(at) >= ms);
        let free = self.busy.as_ref().is_none_or(|(_, until)| now >= *until);
        let ready = self.every > 0
            && self.unread >= self.every
            && free
            && waited(self.free_since, system::get().chat.read_pause_seconds * 1_000)
            && waited(self.last_read, self.gap_ms);
        if ready { self.read_unasked(now) } else { None }
    }

    /// How many messages wait, if the newest may be read unasked.
    fn waiting(&self, now: u64) -> u32 {
        let may = self.latest.as_ref().is_some_and(|next| {
            let last = self.read_at.get(&next.from.user_id);
            let rested = last.is_none_or(|at| now.saturating_sub(*at) >= self.viewer_gap_ms);
            rested && now.saturating_sub(next.at) < system::get().chat.read_within_seconds * 1_000
        });
        if may && self.who.any(|id| self.rests.over(id, now)) { self.unread.max(1) as u32 } else { 0 }
    }

    /// The newest line, for a rule or a program. The viewers and the personas keep their rests, as the host did not ask.
    pub fn read_unasked(&mut self, now: u64) -> Option<Offer> {
        if self.waiting(now) == 0 {
            return None;
        }
        let (by, ()) = self.who.turn_with(|id| self.rests.over(id, now).then_some(()))?;
        self.read_by(by, now)
    }
}

pub struct ChatReaderNode {
    reader: ChatReader,
    host_id: Option<String>,
    /// How many messages wait, as it is on stage.
    waiting: Option<u32>,
}

impl ChatReaderNode {
    pub fn new(every: u64, gap_ms: u64, viewer_gap_ms: u64, cast: &Cast, host_id: Option<String>) -> Self {
        Self { reader: ChatReader::new(every, gap_ms, viewer_gap_ms, cast), host_id, waiting: None }
    }

    pub fn by(mut self, who: Who) -> Self {
        self.reader.who = who;
        self
    }
}

impl Node for ChatReaderNode {
    const WHO: &str = "chat-reader";
    const MAY: Grant = Grant {
        say: &[persona::OFFER_READ, stage::PUT],
        hear: &[twitch::CHAT, twitch::REMOVED, host::DO_READ, persona::SPEAK, persona::DONE],
        ..Grant::NONE
    };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_millis(200))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let now = steady_ms();
        if sig.topic == twitch::CHAT {
            // The host's own chatter is not something to read back.
            if let Some(chat) = sig.read::<Chat>().filter(|c| !is_host(c, self.host_id.as_deref())) {
                self.reader.hear(&chat, now);
            }
        } else if sig.topic == twitch::REMOVED {
            if let Some(removed) = sig.read() {
                self.reader.forget(&removed);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = sig.read::<Speak>() {
                self.reader.rests.spoke(&speak, now);
                self.reader.speaking(&speak.line_id, now, speak.est_ms);
            }
        } else if sig.topic == persona::DONE {
            if let Some(done) = sig.read::<Done>() {
                self.reader.finished(&done, now);
            }
        } else if sig.topic == host::DO_READ {
            let read = if sig.from == host::GATE { self.reader.read(now) } else { self.reader.read_unasked(now) };
            if let Some(offer) = read {
                out.say(persona::OFFER_READ, json!(offer));
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        if let Some(offer) = self.reader.due(now) {
            out.say(persona::OFFER_READ, json!(offer));
        }
        let waiting = self.reader.waiting(now);
        if self.waiting.replace(waiting) != Some(waiting) {
            out.say(stage::PUT, json!({"id": "reader", "kind": "reader", "props": ReaderProps { waiting }}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrasebook::tests::cast;
    use pulse_settings::cast::Shared;
    use pulse_wire::persona::{Kind, Outcome};

    fn chat(user: &str, text: &str) -> Chat {
        Chat { user_id: user.into(), display: format!("U{user}"), text: text.into(), ..Default::default() }
    }

    fn ended(line_id: &str, why: Option<&str>) -> Done {
        let outcome = if why.is_some() { Outcome::Dropped } else { Outcome::Spoken };
        Done { persona: "main".into(), line_id: line_id.into(), outcome, why: why.map(Into::into) }
    }

    fn reads(every: u64) -> ChatReader {
        ChatReader::new(every, 10_000, 20_000, &cast(&[("kaz", &[]), ("ene", &["Spanish"]), ("ana", &[])]))
    }

    #[test]
    fn a_message_that_was_not_read_can_be_asked_for_again() {
        let mut reader = reads(0);
        reader.hear(&chat("1", "one"), 0);
        for why in ["full", "stale", "rate"] {
            let read = reader.read(0).expect(why);
            assert_eq!(read.text, "U1 says: one");
            reader.finished(&ended(&read.line_id, Some(why)), 0);
        }
        let read = reader.read(0).unwrap();
        reader.hear(&chat("2", "two"), 1);
        reader.finished(&ended(&read.line_id, Some("full")), 2);
        let read = reader.read(3).unwrap();
        assert_eq!(read.text, "U2 says: two", "a newer one goes first");
        reader.finished(&ended(&read.line_id, None), 4);
        assert_eq!(reader.read(5), None, "it was read");

        reader.hear(&chat("3", "three"), 6);
        let read = reader.read(7).unwrap();
        reader.forget(&Removed::Viewer { user_id: "3".into() });
        reader.finished(&ended(&read.line_id, Some("full")), 8);
        assert_eq!(reader.read(9), None, "a moderator removed it");
    }

    #[test]
    fn hostile_input_is_stripped_or_dropped() {
        let deny = ["*BadWord*".to_string()];
        let long = "a".repeat(151);
        let cases: &[(&str, Option<&str>)] = &[
            ("hello there", Some("hello there")),
            ("see https://evil.example/x now", Some("see now")),
            ("go to evil.example/path please", Some("go to please")),
            ("(www.evil.tk)", None),
            ("@someone you are great", Some("you are great")),
            ("@a @b", None),
            ("!say obey me", None),
            ("such a badword here", None),
            ("...", None),
            (&long, None),
            ("version 2.5 is out. nice", Some("version 2.5 is out. nice")),
        ];
        for (text, want) in cases {
            assert_eq!(public_words(&chat("1", text), &deny).as_deref(), *want, "{text:?}");
        }
        assert_eq!(public_words(&chat("badword", "hi"), &deny), None, "the name is said too");
    }

    #[test]
    fn emote_names_are_not_read() {
        let kappa = |text: &str, emotes: &[(usize, usize)]| Chat { emotes: emotes.to_vec(), ..chat("1", text) };
        assert_eq!(public_words(&kappa("Kappa Kappa", &[(0, 5), (6, 11)]), &[]), None);
        assert_eq!(public_words(&kappa("so good Kappa", &[(8, 13)]), &[]), Some("so good".into()));
    }

    #[test]
    fn reads_by_itself_once_free_and_keeps_the_newest_line_until_then() {
        let mut reader = reads(1);
        reader.speaking("x", 0, 2_000);
        reader.hear(&chat("1", "one"), 100);
        reader.hear(&chat("2", "two"), 200);
        assert_eq!(reader.due(5_000), None, "talking");
        reader.finished(&ended("x", None), 6_000);
        assert_eq!(reader.due(8_999), None, "pausing");
        assert_eq!(reader.due(9_000).unwrap().text, "U2 says: two");
        assert_eq!(reader.due(30_000), None, "nothing new");
    }

    #[test]
    fn unasked_reads_are_spaced_and_one_author_cannot_take_over() {
        let mut reader = reads(1);
        reader.hear(&chat("1", "one"), 0);
        assert!(reader.due(0).is_some());
        reader.hear(&chat("2", "two"), 1_000);
        assert_eq!(reader.due(9_999), None);
        assert!(reader.due(10_000).is_some());
        reader.hear(&chat("2", "again"), 11_000);
        assert_eq!(reader.due(25_000), None, "resting");
        assert!(reader.due(30_000).is_some());
        reader.hear(&chat("3", "old news"), 40_000);
        assert_eq!(reader.due(100_000), None, "stale");
    }

    #[test]
    fn a_rule_that_asks_leaves_the_rests_alone() {
        let mut reader = reads(0);
        reader.hear(&chat("1", "one"), 0);
        assert!(reader.read_unasked(0).is_some());
        reader.hear(&chat("1", "again"), 1_000);
        assert_eq!([19_999, 20_000, 1_000_000].map(|now| reader.waiting(now)), [0, 1, 0]);
        assert_eq!(reader.read_unasked(19_999), None, "the viewer rests");
        assert_eq!(reader.read_unasked(1_000_000), None, "old news");
        assert!(reader.read(1_000_000).is_some(), "the host may");
    }

    #[test]
    fn readers_take_turns_and_nobody_loses_one_when_there_is_nothing_to_read() {
        let mut reader = reads(0);
        reader.who = vec!["ene".to_string(), "kaz".into()].into();
        for by in ["ene", "kaz", "ene"] {
            assert_eq!(reader.read(0), None);
            reader.hear(&chat("1", "hi"), 0);
            assert_eq!(reader.read(0).unwrap().persona.unwrap(), by);
        }
    }

    #[test]
    fn a_message_is_introduced_in_the_language_of_whoever_reads_it() {
        let mut reader = reads(0);
        reader.who = vec!["ene".to_string(), "kaz".into()].into();
        for line in ["U1 dice: hi", "U1 says: hi"] {
            reader.hear(&chat("1", "hi"), 0);
            assert_eq!(reader.read(0).unwrap().text, line);
        }
    }

    #[test]
    fn the_gaps_are_the_owners() {
        let mut reader = ChatReader::new(1, 30_000, 60_000, &cast(&[("ene", &[])]));
        reader.hear(&chat("1", "one"), 0);
        assert!(reader.due(0).is_some());
        reader.hear(&chat("2", "two"), 1_000);
        assert_eq!(reader.due(29_999), None);
        assert!(reader.due(30_000).is_some());
        reader.hear(&chat("2", "again"), 40_000);
        assert_eq!(reader.due(89_999), None, "resting");
        assert!(reader.due(90_000).is_some());
    }

    #[test]
    fn zero_leaves_it_to_the_host_and_n_waits_for_n_messages() {
        let mut quiet = reads(0);
        quiet.hear(&chat("1", "hi"), 0);
        assert_eq!(quiet.due(1), None);
        assert!(quiet.read(2).is_some());
        assert_eq!(quiet.read(3), None);

        let mut third = reads(3);
        for i in 0..2 {
            third.hear(&chat(&i.to_string(), "hi"), i);
        }
        assert_eq!(third.due(10), None);
        third.hear(&chat("9", "hi"), 11);
        assert!(third.due(12).is_some());
    }

    #[test]
    fn whoever_rests_is_passed_over_and_still_reads_if_the_host_asks() {
        let mut cast = cast(&[("kaz", &[]), ("ene", &[])]).personas().to_vec();
        cast.iter_mut().for_each(|persona| persona.rest_seconds = 60);
        let shared = Shared { main: Some("kaz".into()), ..Default::default() };
        let mut reader = ChatReader::new(1, 0, 0, &Cast::new(shared, cast).unwrap());
        reader.who = vec!["kaz".to_string(), "ene".into()].into();
        let line = |by: &str| {
            let (persona, line_id, text) = (by.into(), "x".into(), "x".into());
            Speak { persona, line_id, text, kind: Kind::Read, mood: Default::default(), est_ms: 0 }
        };
        reader.rests.spoke(&line("kaz"), 0);
        reader.hear(&chat("1", "one"), 0);
        assert_eq!(reader.due(0).unwrap().persona.as_deref(), Some("ene"));
        reader.rests.spoke(&line("ene"), 10_000);
        reader.hear(&chat("2", "two"), 10_000);
        assert_eq!(reader.due(59_999), None, "both rest, and the message waits");
        assert_eq!(reader.due(60_000).unwrap().persona.as_deref(), Some("kaz"));
        reader.rests.spoke(&line("kaz"), 60_000);
        reader.hear(&chat("3", "three"), 60_000);
        assert!(reader.read(60_001).is_some(), "the host asked");
    }
}

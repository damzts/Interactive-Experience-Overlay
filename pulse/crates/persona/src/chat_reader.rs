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

/// Keeps the newest line that is fit to say, until somebody asks to read it.
struct ChatReader {
    cast: Cast,
    pub(crate) who: Who,
    rests: Rests,
    /// The same author is not read unasked twice within this.
    viewer_gap_ms: u64,
    unread: u64,
    latest: Option<Candidate>,
    read_at: HashMap<String, u64>,
    reads: u64,
    /// The last line offered, until it ends.
    offered: Option<(String, Candidate)>,
}

impl ChatReader {
    pub fn new(viewer_gap_ms: u64, cast: &Cast) -> Self {
        Self {
            cast: cast.clone(),
            who: Who::default(),
            rests: Rests::new(cast),
            viewer_gap_ms,
            unread: 0,
            latest: None,
            read_at: HashMap::new(),
            reads: 0,
            offered: None,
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

    /// Somebody answers this message, so it needs no reading.
    pub fn answered(&mut self, about: &Origin) {
        if self.latest.take_if(|c| c.from == *about).is_some() {
            self.unread = self.unread.saturating_sub(1);
        }
        self.offered.take_if(|(_, c)| c.from == *about);
    }

    pub fn finished(&mut self, done: &Done) {
        if let Some((_, read)) = self.offered.take_if(|(id, _)| *id == done.line_id)
            && matches!(done.why.as_deref(), Some("rate" | "full" | "stale"))
        {
            // Nobody heard it, so it can still be read.
            self.read_at.remove(&read.from.user_id);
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
        self.read_at.retain(|_, at| now.saturating_sub(*at) < self.viewer_gap_ms);
        self.read_at.insert(next.from.user_id.clone(), now);
        self.reads += 1;
        let line_id = format!("read-{}", self.reads);
        let text = says(self.cast.get(persona.as_deref()).language(), &next.name, &next.words);
        let about = Some(next.from.clone());
        self.offered = Some((line_id.clone(), next));
        Some(Offer { line_id, text, persona, mood: Default::default(), about })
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
    pub fn new(viewer_gap_ms: u64, cast: &Cast, host_id: Option<String>) -> Self {
        Self { reader: ChatReader::new(viewer_gap_ms, cast), host_id, waiting: None }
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
        hear: &[twitch::CHAT, twitch::REMOVED, host::DO_READ, persona::OFFER_REPLY, persona::SPEAK, persona::DONE],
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
        } else if sig.topic == persona::OFFER_REPLY {
            if let Some(Offer { about: Some(about), .. }) = sig.read() {
                self.reader.answered(&about);
            }
        } else if sig.topic == persona::SPEAK {
            if let Some(speak) = sig.read::<Speak>() {
                self.reader.rests.spoke(&speak, now);
            }
        } else if sig.topic == persona::DONE {
            if let Some(done) = sig.read::<Done>() {
                self.reader.finished(&done);
            }
        } else if sig.topic == host::DO_READ {
            let read = if sig.from == host::GATE { self.reader.read(now) } else { self.reader.read_unasked(now) };
            if let Some(offer) = read {
                out.say(persona::OFFER_READ, json!(offer));
            }
        }
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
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

    fn reads() -> ChatReader {
        ChatReader::new(20_000, &cast(&[("kaz", &[]), ("ene", &["Spanish"]), ("ana", &[])]))
    }

    #[test]
    fn a_message_that_was_not_read_can_be_asked_for_again() {
        let mut reader = reads();
        reader.hear(&chat("1", "one"), 0);
        for why in ["full", "stale", "rate"] {
            let read = reader.read(0).expect(why);
            assert_eq!(read.text, "U1 says: one");
            reader.finished(&ended(&read.line_id, Some(why)));
        }
        let read = reader.read(0).unwrap();
        reader.hear(&chat("2", "two"), 1);
        reader.finished(&ended(&read.line_id, Some("full")));
        let read = reader.read(3).unwrap();
        assert_eq!(read.text, "U2 says: two", "a newer one goes first");
        reader.finished(&ended(&read.line_id, None));
        assert_eq!(reader.read(5), None, "it was read");

        reader.hear(&chat("3", "three"), 6);
        let read = reader.read(7).unwrap();
        reader.forget(&Removed::Viewer { user_id: "3".into() });
        reader.finished(&ended(&read.line_id, Some("full")));
        assert_eq!(reader.read(9), None, "a moderator removed it");
    }

    #[test]
    fn a_message_that_was_answered_is_not_read() {
        let mut reader = reads();
        let question = Chat { id: "a".into(), ..chat("1", "ene why?") };
        reader.hear(&question, 0);
        reader.answered(&Origin { id: "b".into(), user_id: "1".into() });
        assert_eq!(reader.waiting(0), 1, "another message of the same viewer was");
        reader.answered(&question.origin());
        assert_eq!((reader.waiting(0), reader.read(0)), (0, None));

        reader.hear(&question, 0);
        let read = reader.read(0).unwrap();
        reader.answered(&question.origin());
        reader.finished(&ended(&read.line_id, Some("full")));
        assert_eq!(reader.read(0), None, "it does not come back either");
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
    fn a_rule_that_asks_leaves_the_rests_alone() {
        let mut reader = reads();
        reader.hear(&chat("1", "one"), 0);
        let lost = reader.read_unasked(0).unwrap();
        reader.finished(&ended(&lost.line_id, Some("rate")));
        assert!(reader.read_unasked(0).is_some(), "nobody heard it, so nobody rests");
        reader.hear(&chat("1", "older"), 1_000);
        reader.hear(&chat("1", "again"), 1_000);
        assert_eq!([19_999, 20_000, 1_000_000].map(|now| reader.waiting(now)), [0, 2, 0]);
        assert_eq!(reader.read_unasked(19_999), None, "the viewer rests");
        assert_eq!(reader.read_unasked(1_000_000), None, "old news");
        assert!(reader.read(1_000_000).is_some(), "the host may");
    }

    #[test]
    fn readers_take_turns_and_nobody_loses_one_when_there_is_nothing_to_read() {
        let mut reader = reads();
        reader.who = vec!["ene".to_string(), "kaz".into()].into();
        for by in ["ene", "kaz", "ene"] {
            assert_eq!(reader.read(0), None);
            reader.hear(&chat("1", "hi"), 0);
            assert_eq!(reader.read(0).unwrap().persona.unwrap(), by);
        }
    }

    #[test]
    fn a_message_is_introduced_in_the_language_of_whoever_reads_it() {
        let mut reader = reads();
        reader.who = vec!["ene".to_string(), "kaz".into()].into();
        for line in ["U1 dice: hi", "U1 says: hi"] {
            reader.hear(&chat("1", "hi"), 0);
            assert_eq!(reader.read(0).unwrap().text, line);
        }
    }

    #[test]
    fn whoever_rests_is_passed_over_and_still_reads_if_the_host_asks() {
        let mut cast = cast(&[("kaz", &[]), ("ene", &[])]).personas().to_vec();
        cast.iter_mut().for_each(|persona| persona.rest_seconds = 60);
        let shared = Shared { main: Some("kaz".into()), ..Default::default() };
        let mut reader = ChatReader::new(0, &Cast::new(shared, cast).unwrap());
        reader.who = vec!["kaz".to_string(), "ene".into()].into();
        let line = |by: &str| {
            let (persona, line_id, text) = (by.into(), "x".into(), "x".into());
            Speak { persona, line_id, text, kind: Kind::Read, mood: Default::default(), est_ms: 0 }
        };
        reader.rests.spoke(&line("kaz"), 0);
        reader.hear(&chat("1", "one"), 0);
        assert_eq!(reader.read_unasked(0).unwrap().persona.as_deref(), Some("ene"));
        reader.rests.spoke(&line("ene"), 10_000);
        reader.hear(&chat("2", "two"), 10_000);
        assert_eq!(reader.read_unasked(59_999), None, "both rest, and the message waits");
        assert_eq!(reader.read_unasked(60_000).unwrap().persona.as_deref(), Some("kaz"));
        reader.rests.spoke(&line("kaz"), 60_000);
        reader.hear(&chat("3", "three"), 60_000);
        assert!(reader.read(60_001).is_some(), "the host asked");
    }
}

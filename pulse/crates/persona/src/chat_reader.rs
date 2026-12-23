//! Which chat line the persona may read aloud. Anything from chat that the persona says
//! is public, so it is bounded here, before it is offered.

use pulse_core::{
    Language,
    cast::{Cast, Who},
};
use pulse_wire::{
    persona::{Done, Offer},
    text::invisible,
    twitch::{Chat, Origin, Removed},
};
use std::collections::HashMap;

const MAX_CHARS: usize = 150;
/// Breathing room after any line before chat is read unasked.
const PAUSE_MS: u64 = 3_000;
/// An older line has scrolled out of the conversation.
const STALE_MS: u64 = 60_000;
/// How long past its estimate a line may run before its `done` is given up on.
const DONE_GRACE_MS: u64 = 30_000;

/// A link, with or without a scheme.
fn is_url(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    let host = word.split(['/', '?', '#']).next().unwrap_or("");
    let domain = host.rsplit_once('.').is_some_and(|(name, tld)| {
        !name.is_empty() && tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic)
    });
    word.contains("://") || word.starts_with("www.") || domain
}

/// Text as it is compared: small letters, single spaces, and nothing that cannot be seen.
pub(crate) fn fold(text: &str) -> String {
    let shown: String = text.chars().filter(|c| c.is_whitespace() || !invisible(*c)).collect();
    shown.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Whether the text has a phrase the host never wants said. Nothing else compares with `deny`.
pub fn denied(text: &str, deny: &[String]) -> bool {
    let folded = fold(text);
    deny.iter().any(|d| has_phrase(&folded, &fold(d)))
}

/// Whether the entry is there as whole words, so "ass" is not in "class". A `*` at an end of
/// the entry lets the word go on there, which finds it inside a viewer's name.
fn has_phrase(text: &str, entry: &str) -> bool {
    let phrase = entry.trim_matches(['*', ' ']);
    let (Some(first), Some(last)) = (phrase.chars().next(), phrase.chars().next_back()) else { return false };
    let (any_before, any_after) = (entry.starts_with('*'), entry.ends_with('*'));
    let goes_on = |next: Option<char>, end: char| next.is_some_and(char::is_alphanumeric) && end.is_alphanumeric();
    text.char_indices().any(|(i, _)| {
        let Some(after) = text[i..].strip_prefix(phrase) else { return false };
        (any_before || !goes_on(text[..i].chars().next_back(), first))
            && (any_after || !goes_on(after.chars().next(), last))
    })
}

/// Text fit to pass on: mentions and links removed. Nothing for a command, for text
/// with no words or over `max_chars`, or for a denied phrase.
pub fn clean(text: &str, deny: &[String], max_chars: usize) -> Option<String> {
    if text.starts_with('!') {
        return None;
    }
    let words: Vec<&str> = text.split_whitespace().filter(|w| !w.starts_with('@') && !is_url(w)).collect();
    let said = words.join(" ");
    let fit = said.chars().any(char::is_alphanumeric) && said.chars().count() <= max_chars && !denied(&said, deny);
    fit.then_some(said)
}

/// As [`clean`], but a long text is cut and not refused. An error is safe to log: it says what
/// was wrong and never quotes the text.
pub fn shortened(text: &str, deny: &[String], max_chars: usize) -> Result<String, &'static str> {
    if denied(text, deny) {
        return Err("it has a phrase from `deny`");
    }
    clean(text, deny, usize::MAX).map(|said| cut(&said, max_chars)).ok_or("there is nothing in it to say")
}

/// At the end of a sentence if that keeps at least half, or else after a word.
fn cut(text: &str, max_chars: usize) -> String {
    let Some((end, _)) = text.char_indices().nth(max_chars) else { return text.into() };
    let mut sentences = text[..end].match_indices(['.', '!', '?']).filter(|(i, _)| text[i + 1..].starts_with(' '));
    if let Some((i, _)) = sentences.next_back().filter(|(i, _)| i * 2 >= end) {
        return text[..=i].into();
    }
    // One character less, for the ellipsis.
    let end = text.char_indices().nth(max_chars.saturating_sub(1)).map_or(0, |(i, _)| i);
    let whole = text[end..].starts_with(' ');
    let space = text[..end].rfind(' ').filter(|_| !whole);
    let words = &text[..space.unwrap_or(end)];
    format!("{}…", words.trim_end_matches(|c: char| !c.is_alphanumeric()))
}

/// The words of a message as they may be said, or nothing if they or the name are not fit to repeat.
fn public_words(chat: &Chat, deny: &[String]) -> Option<String> {
    let words = clean(&chat.words(), deny, MAX_CHARS)?;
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
pub struct ChatReader {
    cast: Cast,
    pub(crate) who: Who,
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
        self.busy = Some((line_id.into(), now.saturating_add(est_ms + DONE_GRACE_MS)));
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

    /// The newest fit line, once. This is also what `!read` asks for, `by` whoever the host named.
    pub fn read(&mut self, by: Option<String>, now: u64) -> Option<Offer> {
        let next = self.latest.take()?;
        self.unread = 0;
        self.last_read = Some(now);
        self.read_at.retain(|_, at| now.saturating_sub(*at) < self.viewer_gap_ms);
        self.read_at.insert(next.from.user_id.clone(), now);
        self.reads += 1;
        let line_id = format!("read-{}", self.reads);
        let persona = by.or_else(|| self.who.turn());
        let text = says(self.cast.get(persona.as_deref()).language(), &next.name, &next.words);
        let about = Some(next.from.clone());
        self.offered = Some((line_id.clone(), next));
        Some(Offer { line_id, text, persona, mood: Default::default(), about })
    }

    /// A line to read unasked, if this is the moment for one.
    pub fn due(&mut self, now: u64) -> Option<Offer> {
        let waited = |since: Option<u64>, ms: u64| since.is_none_or(|at| now.saturating_sub(at) >= ms);
        let next = self.latest.as_ref()?;
        let free = self.busy.as_ref().is_none_or(|(_, until)| now >= *until);
        let ready = self.every > 0
            && self.unread >= self.every
            && free
            && waited(self.free_since, PAUSE_MS)
            && waited(self.last_read, self.gap_ms)
            && waited(self.read_at.get(&next.from.user_id).copied(), self.viewer_gap_ms)
            && now.saturating_sub(next.at) < STALE_MS;
        if ready { self.read(None, now) } else { None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::phrasebook::tests::cast;
    use pulse_wire::persona::Outcome;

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
            let read = reader.read(None, 0).expect(why);
            assert_eq!(read.text, "U1 says: one");
            reader.finished(&ended(&read.line_id, Some(why)), 0);
        }
        let read = reader.read(None, 0).unwrap();
        reader.hear(&chat("2", "two"), 1);
        reader.finished(&ended(&read.line_id, Some("full")), 2);
        let read = reader.read(None, 3).unwrap();
        assert_eq!(read.text, "U2 says: two", "a newer one goes first");
        reader.finished(&ended(&read.line_id, None), 4);
        assert_eq!(reader.read(None, 5), None, "it was read");

        reader.hear(&chat("3", "three"), 6);
        let read = reader.read(None, 7).unwrap();
        reader.forget(&Removed::Viewer { user_id: "3".into() });
        reader.finished(&ended(&read.line_id, Some("full")), 8);
        assert_eq!(reader.read(None, 9), None, "a moderator removed it");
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
    fn a_denied_phrase_is_found_however_it_is_written() {
        let deny = ["Bad  Word".to_string(), "\u{200b}".into()];
        for text in ["a bad word", "BAD\nWORD", "a b\u{ad}ad w\u{200d}ord", "ba\u{e0067}d \u{fe0f}word"] {
            assert!(denied(text, &deny), "{text:?}");
        }
        assert!(!denied("a bad sword is no match, and an empty phrase matches nothing", &deny));
    }

    #[test]
    fn a_denied_phrase_is_only_found_as_whole_words() {
        let deny = ["ass", "coño", "go away", "🍆"].map(String::from);
        for text in ["ass", "what an ASS!", "class ass", "x_ass_x", "¡Coño!", "please go away.", "yum🍆yum"] {
            assert!(denied(text, &deny), "{text:?}");
        }
        for text in ["class", "assets", "ass2", "coños", "ñass", "cargo away", "go awayyy"] {
            assert!(!denied(text, &deny), "{text:?}");
        }
    }

    #[test]
    fn a_star_lets_a_denied_word_go_on_at_that_end() {
        let found = |entry: &str| ["bad", "xbad", "badx", "xbadx"].map(|text| denied(text, &[entry.to_string()]));
        assert_eq!(found("bad"), [true, false, false, false]);
        assert_eq!(found("bad*"), [true, false, true, false]);
        assert_eq!(found("*bad"), [true, true, false, false]);
        assert_eq!(found("*bad*"), [true; 4]);
        assert_eq!(found("*"), [false; 4]);
    }

    #[test]
    fn a_long_text_is_cut_and_checked_whole_first() {
        let deny = ["BadWord".to_string()];
        let fit = |text: &str| shortened(text, &deny, 20);
        assert_eq!(fit("short enough").as_deref(), Ok("short enough"));
        assert_eq!(fit("One is done. Two is not done yet").as_deref(), Ok("One is done."));
        assert_eq!(fit("Hi. This one goes on and on").as_deref(), Ok("Hi. This one goes…"));
        assert_eq!(fit("version 2.5, of the game").as_deref(), Ok("version 2.5, of the…"));
        assert_eq!(fit(&"é".repeat(30)).unwrap(), "é".repeat(19) + "…");
        assert_eq!(fit("this is fine but then a badword"), Err("it has a phrase from `deny`"));
        assert_eq!(fit("https://evil.example/badword"), Err("it has a phrase from `deny`"));
        assert_eq!(fit("..."), Err("there is nothing in it to say"));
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
    fn readers_take_turns_and_one_that_the_host_names_goes_first() {
        let mut reader = reads(0);
        reader.who = vec!["ene".to_string(), "kaz".into()].into();
        let mut by = |named: Option<&str>| {
            reader.hear(&chat("1", "hi"), 0);
            reader.read(named.map(Into::into), 0).unwrap().persona.unwrap()
        };
        assert_eq!([by(None), by(None), by(None)], ["ene", "kaz", "ene"]);
        assert_eq!([by(Some("ana")), by(None)], ["ana", "kaz"], "nobody loses a turn");
    }

    #[test]
    fn a_message_is_introduced_in_the_language_of_whoever_reads_it() {
        let mut reader = reads(0);
        for (by, line) in [("ene", "U1 dice: hi"), ("kaz", "U1 says: hi")] {
            reader.hear(&chat("1", "hi"), 0);
            assert_eq!(reader.read(Some(by.into()), 0).unwrap().text, line);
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
        assert!(quiet.read(None, 2).is_some());
        assert_eq!(quiet.read(None, 3), None);

        let mut third = reads(3);
        for i in 0..2 {
            third.hear(&chat(&i.to_string(), "hi"), i);
        }
        assert_eq!(third.due(10), None);
        third.hear(&chat("9", "hi"), 11);
        assert!(third.due(12).is_some());
    }
}

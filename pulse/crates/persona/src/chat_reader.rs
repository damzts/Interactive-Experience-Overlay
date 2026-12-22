//! Which chat line the persona may read aloud. Anything from chat that the persona says
//! is public, so it is bounded here, before it is offered.

use pulse_wire::twitch::Chat;
use std::collections::HashMap;

const MAX_CHARS: usize = 150;
const USER_REST_MS: u64 = 120_000;

/// A link, with or without a scheme.
fn is_url(word: &str) -> bool {
    let word = word.trim_matches(|c: char| !c.is_alphanumeric());
    let host = word.split(['/', '?', '#']).next().unwrap_or("");
    let domain = host.rsplit_once('.').is_some_and(|(name, tld)| {
        !name.is_empty() && tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic)
    });
    word.contains("://") || word.starts_with("www.") || domain
}

/// The sentence to say for a message, or nothing if it is not fit to repeat.
pub fn public_line(chat: &Chat, deny: &[String]) -> Option<String> {
    if chat.text.starts_with('!') {
        return None;
    }
    let words: Vec<&str> = chat.text.split_whitespace().filter(|w| !w.starts_with('@') && !is_url(w)).collect();
    let said = words.join(" ");
    if !said.chars().any(char::is_alphanumeric) || said.chars().count() > MAX_CHARS {
        return None;
    }
    let line = format!("{} says: {said}", chat.display);
    let folded = line.to_lowercase();
    (!deny.iter().any(|d| !d.is_empty() && folded.contains(&d.to_lowercase()))).then_some(line)
}

#[derive(Default)]
pub struct ChatReader {
    /// Offer every Nth fit message unasked. Zero is off.
    every: u64,
    deny: Vec<String>,
    fit: u64,
    /// The newest fit line not yet offered, with its author.
    latest: Option<(String, String)>,
    offered: HashMap<String, u64>,
}

impl ChatReader {
    pub fn new(every: u64, deny: &[String]) -> Self {
        Self { every, deny: deny.to_vec(), ..Default::default() }
    }

    fn rested(&self, user: &str, now: u64) -> bool {
        self.offered.get(user).is_none_or(|at| now.saturating_sub(*at) >= USER_REST_MS)
    }

    /// Takes in a message. Returns a line when it is this one's turn.
    pub fn hear(&mut self, chat: &Chat, now: u64) -> Option<String> {
        let line = public_line(chat, &self.deny).filter(|_| self.rested(&chat.user_id, now))?;
        self.latest = Some((chat.user_id.clone(), line));
        self.fit += 1;
        if self.every > 0 && self.fit.is_multiple_of(self.every) { self.read(now) } else { None }
    }

    /// The host asked: the newest fit line, once.
    pub fn read(&mut self, now: u64) -> Option<String> {
        let (user, line) = self.latest.take()?;
        self.offered.retain(|_, at| now.saturating_sub(*at) < USER_REST_MS);
        self.offered.insert(user, now);
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chat(user: &str, text: &str) -> Chat {
        Chat { user_id: user.into(), display: format!("U{user}"), text: text.into(), ..Default::default() }
    }

    #[test]
    fn hostile_input_is_stripped_or_dropped() {
        let deny = ["BadWord".to_string()];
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
            let got = public_line(&chat("1", text), &deny);
            assert_eq!(got, want.map(|w| format!("U1 says: {w}")), "{text:?}");
        }
        assert_eq!(public_line(&chat("badword", "hi"), &deny), None, "the name is said too");
    }

    #[test]
    fn read_gives_the_newest_line_once_and_rests_its_author() {
        let mut reader = ChatReader::new(0, &[]);
        assert_eq!(reader.hear(&chat("1", "one"), 0), None);
        reader.hear(&chat("2", "two"), 1);
        assert_eq!(reader.read(2).as_deref(), Some("U2 says: two"));
        assert_eq!(reader.read(3), None);
        reader.hear(&chat("2", "again"), 4);
        assert_eq!(reader.read(5), None, "that author is resting");
        reader.hear(&chat("2", "later"), 130_000);
        assert!(reader.read(130_001).is_some());
    }

    #[test]
    fn every_nth_fit_message_is_offered_unasked() {
        let mut reader = ChatReader::new(3, &[]);
        let offered: Vec<bool> = (0..6).map(|i| reader.hear(&chat(&i.to_string(), "hi"), i).is_some()).collect();
        assert_eq!(offered, [false, false, true, false, false, true]);
    }
}

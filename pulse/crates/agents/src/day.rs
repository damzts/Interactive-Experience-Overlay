//! A day of the memory is a text file with a note on each line: `20:31 [vote] Busy won.` The owner may
//! change it with any editor. So nothing here fails on a line, and what is no note is still something
//! that the owner wrote.

use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use pulse_settings::words::fold;
use std::{collections::HashSet, path::Path};

/// Where a note from chat is said to be from. Only of it may a persona say no more than that chat said so.
/// Any other word is as good as the next: a feature that has something to remember brings its own.
pub(crate) const CHAT: &str = "chat";

/// What the personas thought up and asked while there were huddles. Files from then still have such notes.
pub(crate) const IDEA: &str = "idea";
pub(crate) const QUESTION: &str = "question";

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Note<'a> {
    /// `20:31`, or nothing.
    pub time: &'a str,
    /// Nothing for what the owner wrote in their own way.
    pub from: &'a str,
    pub text: &'a str,
}

fn is_time(word: &str) -> bool {
    word.len() == 5 && word.bytes().enumerate().all(|(i, b)| if i == 2 { b == b':' } else { b.is_ascii_digit() })
}

impl<'a> Note<'a> {
    /// Nothing for an empty line and a headline.
    pub fn read(line: &'a str) -> Option<Self> {
        let line = line.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            return None;
        }
        let (time, rest) = match line.split_once(' ') {
            Some((time, rest)) if is_time(time) => (time, rest.trim_start()),
            _ => ("", line),
        };
        let labelled = rest.strip_prefix('[').and_then(|rest| rest.split_once(']'));
        let word = |from: &str| !from.is_empty() && from.chars().all(char::is_alphanumeric);
        match labelled.filter(|(from, text)| word(from) && !text.trim().is_empty()) {
            Some((from, text)) => Some(Self { time, from, text: text.trim() }),
            None => Some(Self { time: "", from: "", text: line }),
        }
    }

    pub fn written(&self) -> String {
        let from = if self.from.is_empty() { String::new() } else { format!("[{}]", self.from) };
        [self.time, &from, self.text].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
    }
}

/// The day that a moment belongs to, if days end at the hour `ends`. Up to noon a day has the date on which it began.
/// After it, the one on which it ends, because most of it is on that date.
pub(crate) fn day_of(now: NaiveDateTime, ends: u32) -> NaiveDate {
    let ends = i64::from(ends);
    (now - Duration::hours(if ends > 12 { ends - 24 } else { ends })).date()
}

/// `2026-12-22 Tuesday`, because people ask by the day of the week.
pub(crate) fn named(day: NaiveDate) -> String {
    day.format("%Y-%m-%d %A").to_string()
}

/// The day that a file is about, if it is one.
pub(crate) fn of_file(path: &Path) -> Option<NaiveDate> {
    let name = path.file_name()?.to_str()?.strip_suffix(".md")?;
    let day = NaiveDate::parse_from_str(name, "%Y-%m-%d").ok()?;
    // "2026-1-2.md" is somebody's own.
    (name.len() == 10 && day.year() > 2000).then_some(day)
}

/// Whether two notes tell the same, nearly word for word.
pub(crate) fn alike(one: &str, other: &str) -> bool {
    let words = |text: &str| text.split_whitespace().map(fold).filter(|w| !w.is_empty()).collect::<HashSet<_>>();
    let (one, other) = (words(one), words(other));
    let both = one.intersection(&other).count();
    // Another number is another note: "six tries" and "seven tries" differ in one word of many.
    let numbers = |words: &HashSet<String>| {
        let mut all: Vec<_> = words.iter().filter(|w| w.chars().any(|c| c.is_ascii_digit())).cloned().collect();
        all.sort();
        all
    };
    both * 5 >= one.union(&other).count() * 4 && numbers(&one) == numbers(&other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_a_note_or_the_owners_own_words_and_never_an_error() {
        for (line, time, from, text) in [
            ("20:31 [vote] Busy won.", "20:31", "vote", "Busy won."),
            ("  [host] No time.", "", "host", "No time."),
            ("\u{feff}20:31 [idea] A new source.", "20:31", "idea", "A new source."),
            ("20:31 [vote]", "", "", "20:31 [vote]"),
            ("20:31 We moved to Friday.", "", "", "20:31 We moved to Friday."),
            ("- [x] done", "", "", "- [x] done"),
            ("[two words] x", "", "", "[two words] x"),
            ("8:31 [vote] x", "", "", "8:31 [vote] x"),
            ("ñandú", "", "", "ñandú"),
        ] {
            assert_eq!(Note::read(line), Some(Note { time, from, text }), "{line}");
        }
        assert_eq!((Note::read("  "), Note::read("# Headline")), (None, None));
        assert_eq!(Note::read("20:31  [vote]  Busy won.").unwrap().written(), "20:31 [vote] Busy won.");
    }

    #[test]
    fn a_stream_after_midnight_is_still_the_same_day() {
        let day =
            |at: &str, ends| day_of(NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M").unwrap(), ends).to_string();
        assert_eq!(day("2026-12-22 21:00", 5), "2026-12-22");
        assert_eq!(day("2026-12-23 02:30", 5), "2026-12-22");
        assert_eq!(day("2026-12-23 05:00", 5), "2026-12-23");
    }

    #[test]
    fn a_day_has_the_date_that_most_of_it_is_on() {
        for (ends, last, first) in
            [(0, "23:59", "00:00"), (12, "11:59", "12:00"), (13, "12:59", "13:00"), (23, "22:59", "23:00")]
        {
            let day = |time: &str| {
                let at = NaiveDateTime::parse_from_str(&format!("2026-12-22 {time}"), "%Y-%m-%d %H:%M").unwrap();
                day_of(at, ends).day()
            };
            let expected = match ends {
                0 => (22, 22),
                12 => (21, 22),
                _ => (22, 23),
            };
            assert_eq!((day(last), day(first)), expected, "{ends}");
        }
    }

    #[test]
    fn only_a_day_is_a_day() {
        let day = |name: &str| of_file(Path::new(name)).map(named);
        assert_eq!(day("x/2026-12-22.md").as_deref(), Some("2026-12-22 Tuesday"));
        for name in ["always.md", "2026-12-22.txt", "2026-12-22 copy.md", "2026-13-22.md", "2026-1-2.md"] {
            assert_eq!(day(name), None, "{name}");
        }
    }

    #[test]
    fn the_same_told_again_is_one_note() {
        assert!(alike("The host beat the Mantis Lords.", "the host beat the mantis lords"));
        assert!(!alike("The host died 3 times to the boss today", "The host died 5 times to the boss today"));
        assert!(!alike("The host wants a new mic.", "The host plans a sub goal."));
    }
}

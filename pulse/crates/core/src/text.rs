//! Whether a text may be said or shown, and the part of it that may.

use pulse_wire::text::invisible;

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
pub fn fold(text: &str) -> String {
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

#[cfg(test)]
mod tests {
    use super::*;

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
}

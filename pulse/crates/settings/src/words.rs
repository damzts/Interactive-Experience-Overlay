//! What the host means, however people say it and recognizers write it. Whether a text may be said is for
//! [`crate::text`], whose `fold` is another one: `deny` tells accents apart.

/// A word without what people and recognizers write in different ways: capitals, accents and punctuation.
pub fn fold(word: &str) -> String {
    let plain = |c: char| match c {
        'á' => 'a',
        'é' => 'e',
        'í' => 'i',
        'ó' => 'o',
        'ú' | 'ü' => 'u',
        _ => c,
    };
    word.to_lowercase().chars().filter(|c| c.is_alphanumeric()).map(plain).collect()
}

/// How a word sounds, roughly, in Spanish and English, so that a name is known however a recognizer writes it:
/// "Cas" is "Kaz". The word is one from [`fold`], or several without the spaces.
pub fn sound(word: &str) -> String {
    #[rustfmt::skip]
    const SAME: [(&str, &str); 14] = [
        ("sh", "s"), ("ch", "s"), ("ph", "f"), ("qu", "k"), ("q", "k"), ("ce", "se"), ("ci", "si"), ("c", "k"),
        ("z", "s"), ("v", "b"), ("y", "i"), ("x", "ks"), ("ñ", "n"), ("h", ""),
    ];
    let mut plain = SAME.iter().fold(word.to_string(), |word, (from, to)| word.replace(from, to));
    let mut last = None;
    plain.retain(|c| last.replace(c) != Some(c));
    plain
}

/// The newest idea of the personas, as the host may call it. No accents or capitals, see [`fold`].
#[rustfmt::skip]
pub const THAT_ONE: [&str; 21] = [
    "do that one", "do that idea", "do the idea", "do your idea", "lets do that one", "lets do that idea",
    "hand it over", "hand that over", "hand that one over", "that one", "that idea",
    "haz esa", "haz esa idea", "haz la idea", "hagan esa", "hagan esa idea", "hagamos esa", "pasa esa idea", "pasalo", "esa",
    "esa idea",
];

/// Whether these words are nothing but "that one", as what an agent should do.
pub fn that_one(said: &str) -> bool {
    let said = said.split_whitespace().map(fold).filter(|word| !word.is_empty()).collect::<Vec<_>>();
    let said: Vec<&str> = said.iter().map(String::as_str).collect();
    THAT_ONE.contains(&politely(&said).join(" ").as_str())
}

/// The words without a "please" at the end.
pub fn politely<'a, 'b>(heard: &'a [&'b str]) -> &'a [&'b str] {
    heard.strip_suffix(&["please"]).or(heard.strip_suffix(&["por", "favor"])).unwrap_or(heard)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_sounds_the_same_however_it_is_written() {
        for (name, heard) in [
            ("kaz", &["cas", "caz", "kass"][..]),
            ("konoha", &["konoa", "conoha", "conoa"]),
            ("shintaro", &["sintaro", "chintaro"]),
            ("ene", &["enne", "hene"]),
        ] {
            assert!(heard.iter().all(|word| sound(word) == sound(name)), "{name}");
        }
        for (name, other) in [("ene", "en"), ("ene", "any"), ("kaz", "casa"), ("kaz", "cast"), ("ana", "ene")] {
            assert_ne!(sound(name), sound(other));
        }
    }
}

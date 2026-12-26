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

//! Which picture of a persona is on screen. It is chosen once, here, and is part of the fact, so every page shows the same one.

/// The pictures that one persona has shown.
#[derive(Default)]
pub struct Pictures {
    /// Each file once, the one shown last at the end.
    seen: Vec<String>,
    /// It is on screen until then.
    pub until: u64,
}

impl Pictures {
    /// One of `files` for somebody who is on screen from `now`. Whoever is on already keeps its picture if that is one of them.
    /// Otherwise it is the one that was not shown for the longest time, so they take turns also where lists share a file.
    pub fn pick(&mut self, files: &[String], now: u64) -> Option<String> {
        let shown = self.seen.last().filter(|last| now < self.until && files.contains(last));
        let longest = || files.iter().min_by_key(|file| self.seen.iter().position(|seen| seen == *file));
        let file = shown.or_else(longest)?.clone();
        self.seen.retain(|seen| *seen != file);
        self.seen.push(file.clone());
        Some(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &str) -> Vec<String> {
        names.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn pictures_take_turns_and_none_comes_twice_in_a_row() {
        let mut own = Pictures::default();
        let mut comes = |names: &str| own.pick(&files(names), 0).unwrap_or_default();
        assert_eq!([comes("a b c"), comes("a b c"), comes("a b c"), comes("a b c")], ["a", "b", "c", "a"]);
        assert_eq!([comes("a d"), comes("a d")], ["d", "a"], "another list that shares one");
        assert_eq!([comes("a a"), comes("a a"), comes("")], ["a", "a", ""], "there is no other");
    }

    #[test]
    fn whoever_is_on_screen_keeps_its_picture_if_it_fits() {
        let mut own = Pictures::default();
        let first = own.pick(&files("a b"), 0);
        own.until = 100;
        assert_eq!(own.pick(&files("a b"), 99), first, "it thought, and now it talks");
        assert_eq!(own.pick(&files("c"), 99).as_deref(), Some("c"), "but another mood has pictures of its own");
        assert_eq!(own.pick(&files("a b"), 100).as_deref(), Some("b"));
    }
}

//! Dot-separated topics. `*` matches one segment, a trailing `**` matches the rest.

pub fn valid(topic: &str) -> bool {
    !topic.is_empty()
        && topic.len() <= 128
        && topic
            .split('.')
            .all(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
}

pub fn matches(pattern: &str, topic: &str) -> bool {
    let mut p = pattern.split('.');
    let mut t = topic.split('.');
    loop {
        match (p.next(), t.next()) {
            (Some("**"), Some(_)) => return p.next().is_none(),
            (Some("*"), Some(_)) => {}
            (Some(a), Some(b)) if a == b => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

pub fn matches_any<S: AsRef<str>>(patterns: &[S], topic: &str) -> bool {
    patterns.iter().any(|p| matches(p.as_ref(), topic))
}

/// True if every topic matched by `pattern` is also matched by `pass`.
pub fn covers(pass: &str, pattern: &str) -> bool {
    let mut g = pass.split('.');
    let mut p = pattern.split('.');
    loop {
        match (g.next(), p.next()) {
            (Some("**"), Some(_)) => return g.next().is_none(),
            (Some("*"), Some(s)) if s != "**" => {}
            (Some(a), Some(b)) if a == b => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// True if there is a topic that both patterns match.
pub fn meet(a: &str, b: &str) -> bool {
    let mut a = a.split('.');
    let mut b = b.split('.');
    loop {
        match (a.next(), b.next()) {
            (Some("**"), Some(_)) | (Some(_), Some("**")) => return true,
            (Some(x), Some(y)) if x == "*" || y == "*" || x == y => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching() {
        assert!(matches("chat.message", "chat.message"));
        assert!(matches("chat.*", "chat.message"));
        assert!(!matches("chat.*", "chat.message.edit"));
        assert!(matches("chat.**", "chat.message.edit"));
        assert!(!matches("chat.**", "chat"));
        assert!(matches("**", "a.b.c"));
        assert!(!matches("a.b", "a"));
    }

    #[test]
    fn coverage() {
        assert!(covers("**", "chat.**"));
        assert!(covers("chat.*", "chat.message"));
        assert!(!covers("chat.*", "chat.**"));
        assert!(covers("chat.**", "chat.*"));
        assert!(!covers("chat.message", "chat.*"));
        assert!(!covers("chat.**", "viewer.click"));
    }

    #[test]
    fn meeting() {
        for (a, b, is) in [
            ("room.*", "room.heat", true),
            ("room.*", "*.heat", true),
            ("room.**", "room.heat.now", true),
            ("room.*", "room.heat.now", false),
            ("twich.event", "twitch.**", false),
            ("**", "a", true),
            ("a.**", "a", false),
            ("a", "a.b", false),
        ] {
            assert_eq!((meet(a, b), meet(b, a)), (is, is), "{a} {b}");
        }
    }

    #[test]
    fn validity() {
        assert!(valid("viewer.click"));
        assert!(!valid("a..b"));
        assert!(!valid("a.*"));
        assert!(!valid(""));
    }
}

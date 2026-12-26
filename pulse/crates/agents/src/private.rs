//! What must not reach viewers in text that an agent or the host wrote: keys, passwords, addresses
//! and the like. It would rather hide something harmless than show a secret.

use crate::record::{Opened, Stands};
use pulse_core::Secret;
use pulse_settings::{jobs::GitHub, text::denied};
use regex::{Captures, Regex};
use std::sync::LazyLock;

/// Stands where something was left out.
const HIDDEN: &str = "[hidden]";

fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("the patterns are constants, and a test uses each")
}

/// What a secret is called.
const NAMED: &str = r"[\w\-]*(?:passw|passphrase|passcode|pwd|secret|token|credential|contraseña|(?:api|access|private|secret|encryption|signing)[ _\-]?key|_pass\b|authorization)[\w\-]*";

/// Each finds one kind of thing to hide. A block comes before the parts that are in it.
static KINDS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        // A private key, also when its end is missing.
        r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY.*?(?:-----END [A-Z ]*-----|\z)",
        // Keys that begin with their maker's mark.
        r"\b(?:sk-|gh[opusr]_|github_pat_|glpat-|npm_|xox[a-z]-|AKIA|ASIA|AIza|eyJ)[\w.\-]{8,}",
        r"(?i)\bbearer\s+[\w.~+/=\-]{8,}",
        r"(?i)\bbasic\s+[a-z0-9+/]{6,}={1,2}",
        // An option of a command, as in "--password x".
        &format!(r"(?i)--?{NAMED}[ =]+\S+"),
        // What follows such a name goes to the end of the line or of a table's cell, because a passphrase has spaces.
        // "Token::new" is code.
        &format!(r#"(?i)["']?{NAMED}(?:[ \t]+[\w'\-]+){{0,4}}["']?[ \t]*(?:=>|:=|[=:|])[ \t]*[^\s:|][^\n|]*"#),
        // The same for the names of settings, as in "DB_PASS=x".
        r"\b[A-Z0-9]+(?:_[A-Z0-9]+)*_(?:KEY|PASS|DSN|AUTH)\b[ \t]*[=:|][ \t]*[^\s:|][^\n|]*",
        r"(?i)\b(?:password|passphrase|passcode|contraseña)(?:[ \t]+[\w'\-]+){0,3}[ \t]+(?:is|was|to|es|era)[ \t]+\S+",
        // A name and a password in front of a server.
        r"[^\s:/@]+:[^\s@/]+@\S+",
        // An email address.
        r"[\w.+\-]+@[\w\-]+(?:\.[\w\-]+)+",
        // The name of whoever uses the computer, in a path. On Windows it may have spaces.
        r"(?i)\b[a-z]:[\\/]+users[\\/]+(?:[^\\/\n:]{1,40}[\\/]+|[^\s\\/]+)",
        r"\B(?:/mnt)?(?:/[a-z])?/(?:home|Users)/[^\s/]+",
        // Addresses on a network.
        r"\b\d{1,3}(?:\.\d{1,3}){3}\b",
        r"(?i)\b(?:[0-9a-f]{1,4}:){4,7}[0-9a-f]{1,4}\b",
        r"(?i)\b[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6}::(?:[0-9a-f]{1,4}(?::[0-9a-f]{1,4}){0,6}\b)?",
        // Phone numbers.
        r"\+\d{1,3}[ .\-]?\(?\d{1,4}\)?(?:[ .\-]?\d{2,4}){2,4}\b",
        r"\(?\b\d{3}\)?[ .\-]\d{3}[ .\-]\d{4}\b",
    ]
    .map(pattern)
    .into()
});
/// Long runs, and longer ones that may have the signs of base64.
static LONG: LazyLock<Regex> = LazyLock::new(|| pattern(r"[A-Za-z0-9+/]{40,}|[A-Za-z0-9]{20,}"));
/// `[words](address)`, also of a picture.
static MARKDOWN: LazyLock<Regex> = LazyLock::new(|| pattern(r"!?\[([^\]\n]*)\]\(([^)\s]*)\)"));
/// Without a scheme only the usual ends count, because "main.rs/x" is no link.
static LINK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(?i)\b(?:[a-z][a-z0-9+.\-]*://|www\.|(?:[a-z0-9\-]+\.)+(?:com|net|org|io|dev|app|tv|gg|me|ai|example)/)[^\s)\]>"']*"#,
    )
});

/// The one gate between what agents write and what viewers or a persona get.
pub struct Private {
    deny: Vec<String>,
    /// The tokens that a job uses, whatever they look like.
    tokens: Vec<String>,
    /// Without a slash at the end.
    repo: String,
}

impl Private {
    /// `tokens` are those besides the one for GitHub.
    pub fn new(github: &GitHub, tokens: &[&Secret], deny: &[String]) -> Self {
        let tokens = tokens.iter().copied().chain([&github.github_token]).filter_map(Secret::reveal);
        Self {
            deny: deny.to_vec(),
            tokens: tokens.map(String::from).collect(),
            repo: github.repo.trim_end_matches('/').trim_end_matches(".git").into(),
        }
    }

    /// The text without markup, links, mentions and secrets. Line breaks stay.
    fn hide(&self, text: &str) -> String {
        // Marks inside a word would keep a pattern from finding it.
        let text = text.replace("**", "").replace('`', "");
        let named = |link: &Captures| self.opened(&link[2]).unwrap_or_else(|| link[1].to_string());
        let mut text = MARKDOWN.replace_all(&text, named).into_owned();
        for token in &self.tokens {
            text = text.replace(token, HIDDEN);
        }
        // Secrets first, because a link may hold one that goes on after a space.
        for kind in KINDS.iter() {
            text = kind.replace_all(&text, HIDDEN).into_owned();
        }
        let mixed = |run: &Captures| {
            let run = &run[0];
            let has = |kind: fn(&char) -> bool| run.chars().any(|c| kind(&c));
            // A long path has signs too, but seldom digits and both kinds of letters.
            let letters = match run.contains(['/', '+']) {
                true => has(char::is_ascii_uppercase) && has(char::is_ascii_lowercase),
                false => has(char::is_ascii_alphabetic),
            };
            if letters && has(char::is_ascii_digit) { HIDDEN.to_string() } else { run.to_string() }
        };
        text = LONG.replace_all(&text, mixed).into_owned();
        let link = |link: &Captures| {
            let address = link[0].trim_end_matches(['.', ',', ';', ':', '!', '?']);
            self.opened(address).unwrap_or_default() + &link[0][address.len()..]
        };
        text = LINK.replace_all(&text, link).into_owned();
        let lines = text.lines().map(|line| {
            let words = line.split_whitespace().filter(|word| !word.starts_with('@'));
            words.collect::<Vec<_>>().join(" ")
        });
        lines.collect::<Vec<_>>().join("\n")
    }

    /// "pull request 12" for a link to one in the job's repository.
    pub fn opened(&self, text: &str) -> Option<String> {
        let Opened { number, pull, .. } = self.on_github(text)?;
        Some(format!("{} {number}", if pull { "pull request" } else { "issue" }))
    }

    /// The first pull request that the text links to in the job's repository, or else the first issue.
    pub fn on_github(&self, text: &str) -> Option<Opened> {
        [(true, "pull"), (false, "issues")].into_iter().find_map(|(pull, path)| {
            let (_, after) = text.split_once(&format!("{}/{path}/", self.repo))?;
            let number: String = after.chars().take_while(char::is_ascii_digit).collect();
            Some(Opened { number: number.parse().ok()?, pull, stands: Stands::Open })
        })
    }

    /// One line of at most `chars`, or nothing if it has a phrase from `deny` or no words.
    pub fn line(&self, text: &str, chars: usize) -> Option<String> {
        let text = self.hide(text).split_whitespace().collect::<Vec<_>>().join(" ");
        self.fit(text, chars)
    }

    /// A text of several lines. Those with a phrase from `deny` are left out.
    pub fn report(&self, text: &str, chars: usize) -> Option<String> {
        let text = self.hide(text);
        let kept: Vec<&str> = text.lines().filter(|line| !line.is_empty() && !denied(line, &self.deny)).collect();
        self.fit(kept.join("\n"), chars)
    }

    fn fit(&self, text: String, chars: usize) -> Option<String> {
        // Also for a phrase that goes on from one line to the next. The marks do not count as words.
        if !text.replace(HIDDEN, "").chars().any(char::is_alphanumeric) || denied(&text, &self.deny) {
            return None;
        }
        if text.chars().count() <= chars {
            return Some(text);
        }
        let cut: String = text.chars().take(chars.saturating_sub(1)).collect();
        Some(format!("{}…", cut.rsplit_once(char::is_whitespace).map_or(cut.as_str(), |(whole, _)| whole)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn private() -> Private {
        let config = json!({"repo": "https://github.com/o/r.git", "base": "b", "github_token": "short-one"});
        let token = Secret::from("short-two".to_string());
        Private::new(&serde_json::from_value(config).unwrap(), &[&token], &["forbidden".into(), "the plan".into()])
    }

    #[test]
    fn secrets_and_personal_details_are_hidden_and_the_words_around_them_stay() {
        for secret in [
            "short-one",
            "short-two",
            "ghp_abcDEF123456",
            "sk-ant-api03-AbC_d-9",
            "AKIAIOSFODNN7EXAMPLE",
            "Bearer abc.def.ghi",
            "eyJhbGciOi.eyJzdWIi.sig",
            "password: hunter2",
            "DB_PASSWORD=hunter2",
            "API key: hunter2",
            r#""client_secret": "two words""#,
            "passphrase: correct horse battery staple",
            "Password for admin: hunter2",
            "Secret key: hunter2",
            "DB_PASS=hunter2",
            "ENCRYPTION_KEY=hunter2",
            "db_pass: hunter2",
            "password is `hunter2`",
            "--password hunter2",
            "Authorization: Basic YWRtaW46aHVudGVyMg==",
            "Basic YWRtaW46aHVudGVyMg==",
            "root:hunter2@tcp(127.0.0.1:3306)/app",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "a**uth**_token = hunter2",
            "someone@example.com",
            r"C:\Users\someone",
            r"C:\Users\John Smith\",
            "/home/someone",
            "/mnt/c/Users/someone",
            "192.168.1.20",
            "2001:db8:85a3:8d3:1319:8a2e:370:7348",
            "2001:db8::8a2e:370:7334",
            "fe80::1ff:fe23:4567:890a",
            "+34 612 345 678",
            "(555) 123-4567",
            "0123456789abcdef0123456789abcdef",
            "-----BEGIN RSA PRIVATE KEY-----\nabc\ndef\n-----END RSA PRIVATE KEY-----",
            "-----BEGIN PRIVATE KEY-----\nabc",
        ] {
            assert_eq!(
                private().report(&format!("It has {secret}"), 500).as_deref(),
                Some("It has [hidden]"),
                "{secret}"
            );
        }
    }

    #[test]
    fn a_secret_in_a_table_is_hidden() {
        let table = "| DB_PASSWORD | hunter2 | x |\n| AWS secret access key | abc/def |";
        assert_eq!(private().report(table, 500).as_deref(), Some("| [hidden]| x |\n| AWS [hidden]|"));
    }

    #[test]
    fn an_ordinary_report_stays_as_it_is() {
        let report = "Fixed the token check in crates/agents/src/session_runner.rs:120.\n- 42 tests pass, 2026-12-22\n\
                      - internationalization works, commit ebabf9b, version 1.2.3, at 12:30:45\n\
                      - GET /api/users/:id and src/components/home/Header.tsx, +353 -101 (23 files)\n\
                      - Token::refresh keeps the secrets out, and basic functionality passes: see main.rs";
        assert_eq!(private().report(report, 500).as_deref(), Some(report));
    }

    #[test]
    fn a_link_into_the_repository_is_named_and_any_other_is_left_out() {
        let private = private();
        let text = "See https://github.com/o/r/pull/12. Also https://evil.example/x and @someone too";
        assert_eq!(private.report(text, 500).as_deref(), Some("See pull request 12. Also and too"));
        let text = "Opened [#12](https://github.com/o/r/pull/12), by [Claude Code](https://claude.com/claude-code)";
        assert_eq!(private.report(text, 500).as_deref(), Some("Opened pull request 12, by Claude Code"));
        assert_eq!(private.report("see evil.example/x or www.foo.com now", 500).as_deref(), Some("see or now"));
        assert_eq!(private.opened("https://github.com/o/r/issues/7").as_deref(), Some("issue 7"));
        assert_eq!(private.opened("https://github.com/x/y/pull/12"), None);
    }

    #[test]
    fn a_denied_phrase_takes_its_line_or_all_of_it() {
        assert_eq!(private().report("One.\nIt is FORBIDDEN.\nTwo.", 500).as_deref(), Some("One.\nTwo."));
        assert_eq!(private().report("One. The\nplan is out.", 500), None, "it goes over two lines");
        assert_eq!(private().line("the forbidden one", 500), None);
        assert_eq!(private().line("password: hunter2", 500), None, "nothing is left to say");
    }

    #[test]
    fn a_long_text_is_cut_after_a_word() {
        assert_eq!(private().line("one two\nthree", 9).as_deref(), Some("one two…"));
    }
}

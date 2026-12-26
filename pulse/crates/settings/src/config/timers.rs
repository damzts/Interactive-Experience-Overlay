//! Files from before `[[when]]` said when a feature acts by itself.

use toml::{Table, Value};

/// The settings that are gone, by their table.
const GONE: [(&str, &str); 5] = [
    ("idle", "seconds"),
    ("reader", "every"),
    ("reader", "gap_seconds"),
    ("vote", "every_minutes"),
    ("hints", "every_minutes"),
];

/// What to do with them, and rules that do the same. They have the numbers of the file, and nothing else of it.
pub fn gone(text: &str) -> Option<String> {
    let file: Table = text.parse().ok()?;
    let table = |name: &str| file.get(name).and_then(Value::as_table);
    let found: Vec<_> =
        GONE.iter().filter(|(of, name)| table(of).is_some_and(|table| table.contains_key(*name))).collect();
    if found.is_empty() {
        return None;
    }
    // 0 turned one off.
    let set = |of: &str, name: &str, usual: i64| {
        let value = table(of)?.get(name).map_or(Some(usual), Value::as_integer)?;
        (value > 0).then_some(value)
    };
    let idle = set("idle", "seconds", 90)
        .map(|seconds| format!("[[when]]\nif = {{ voice.quiet = true }}\nfor_seconds = {seconds}\ndo = \"!idle\""));
    let reader = set("reader", "every", 1).map(|every| {
        let gap = set("reader", "gap_seconds", 10).unwrap_or(10);
        format!(
            "[[when]]\nif = {{ voice.quiet = true, reader.waiting = {every} }}\nfor_seconds = 3\nrest_seconds = {gap}\n\
             do = \"!read\""
        )
    });
    let vote = set("vote", "every_minutes", 15).map(|minutes| {
        let viewers = set("vote", "min_voters", 3).unwrap_or(1);
        let seconds = minutes.saturating_mul(60);
        format!("[[when]]\nif = {{ chat.viewers = {viewers} }}\nrest_seconds = {seconds}\ndo = \"!vote\"")
    });
    let hints = set("hints", "every_minutes", 10).map(|minutes| {
        let seconds = minutes.saturating_mul(60);
        format!("[[when]]\nif = {{ chat.viewers = 2 }}\nrest_seconds = {seconds}\ndo = \"!hint\"")
    });
    let names: Vec<_> = found.iter().map(|(of, name)| format!("`{name}` in [{of}]")).collect();
    let rules: Vec<_> = [idle, reader, vote, hints].into_iter().flatten().collect();
    let rules = if rules.is_empty() {
        "They need nothing in their place.".into()
    } else {
        format!("In their place, these rules do the same. Put them at the end of the file:\n\n{}\n", rules.join("\n\n"))
    };
    Some(format!("a [[when]] now says when a feature acts by itself. Delete {}. {rules}", names.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, When};

    const OLD: &str = "[persona.ene]\nname = 'Ene'\ncharacter = 'x'\n[idle]\nseconds = 340\n[reader]\nevery = 2\n\
                       gap_seconds = 30\n[vote]\nevery_minutes = 20\nmin_voters = 4\n[hints]\n[claude]\napi_key = 'FAKE'\n";

    #[test]
    fn an_old_file_is_told_the_rules_that_do_the_same() {
        let why = Config::parse(OLD).unwrap_err();
        assert!(why.contains("Delete `seconds` in [idle], `every` in [reader], `gap_seconds` in [reader]"), "{why}");
        assert!(!why.contains("FAKE"), "{why}");
        let rules = &why[why.find("[[when]]\n").unwrap()..];
        let kept = |line: &&str| {
            !["seconds", "every", "gap_seconds", "every_minutes"]
                .iter()
                .any(|old| line.starts_with(&format!("{old} =")))
        };
        let new = OLD.lines().filter(kept).collect::<Vec<_>>().join("\n");
        let config = Config::parse(&format!("{new}\n{rules}")).unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(
            config.when.iter().map(|rule| (rule.for_seconds, rule.rest_seconds)).collect::<Vec<_>>(),
            [(340, 0), (3, 30), (0, 1_200), (0, 600)]
        );
        assert_eq!(
            config.when.iter().flat_map(When::says).collect::<Vec<_>>(),
            ["do.idle", "do.read", "do.vote", "do.hint"]
        );
        assert_eq!(
            (&config.when[1].facts["reader"]["waiting"], &config.when[2].facts["chat"]["viewers"]),
            (&2.into(), &4.into())
        );
        assert_eq!(config.unasked(), Vec::<String>::new());
    }

    #[test]
    fn what_was_off_gets_no_rule_and_another_mistake_is_told_as_ever() {
        let why = gone("[vote]\nevery_minutes = 0").unwrap();
        assert!(why.contains("`every_minutes` in [vote]. They need nothing"), "{why}");
        assert_eq!(gone("[vote]\nevery = 0"), None);
    }
}

//! What an older `pulse.toml` had in another place. It is read only to say what to change: the
//! file has one shape, and the hub does not start with another.

/// The table, the setting in it and the line of everything in the file. A header has no setting.
fn seen(text: &str) -> Vec<(&str, &str, usize)> {
    let (mut seen, mut table, mut in_text) = (vec![], "", false);
    for (n, line) in (1..).zip(text.lines().map(str::trim)) {
        let was_in_text = in_text;
        in_text ^= (line.matches("\"\"\"").count() + line.matches("'''").count()) % 2 == 1;
        if was_in_text {
            continue;
        }
        if let Some(header) = line.strip_prefix('[') {
            table = header.split(']').next().unwrap_or_default().trim();
            seen.push((table, "", n));
        } else if let Some((setting, _)) = line.split_once('=') {
            seen.push((table, setting.trim(), n));
        }
    }
    seen
}

/// Each line of an older file to change, and into what. Nothing if there is none. It names tables
/// and settings, and never quotes a value.
pub fn moved(text: &str) -> Option<String> {
    let seen = seen(text);
    let has = |table: &str, setting: &str| seen.iter().any(|(t, s, _)| (*t, *s) == (table, setting));
    let is_guest = |table: &str| {
        table.strip_prefix("cast.").is_some_and(|id| id.chars().all(|c| c.is_ascii_lowercase() || c == '.'))
    };
    let mut changes = vec![];
    for (table, setting, line) in &seen {
        let into = match (*table, *setting) {
            ("persona", "") => match (has("persona", "name"), has("persona", "character")) {
                (true, true) => "[persona] becomes [persona.<id>]".into(),
                _ => "[persona] becomes [persona.<id>], and needs a `name` and a `character`".into(),
            },
            ("persona", "deny" | "media") => {
                format!("move `{setting}` to a new table [cast], which is for what all personas share")
            }
            ("persona.avatar", "") if has("persona", "") => "[persona.avatar] becomes [persona.<id>.avatar]".into(),
            ("voice", "") => "[voice] becomes [persona.<id>.voice]".into(),
            (guest, "") if is_guest(guest) => format!("[{guest}] becomes [{}]", guest.replacen("cast", "persona", 1)),
            ("mic", "names") => "move `names` to [persona.<id>]".into(),
            ("mic", "") if has("persona", "") && !has("mic", "names") => {
                "add `needs_name = false` to [mic], if an open mic is to act on every line as before".into()
            }
            ("responder", "name") => "delete `name`. Each persona has its own".into(),
            // Both became one table, and the file may have only one of it.
            ("ambiance", "") if !has("world", "") => "[ambiance] becomes [world]".into(),
            ("lens", "") if !has("world", "") && !has("ambiance", "") => "[lens] becomes [world]".into(),
            ("ambiance" | "lens", "") => format!("delete the table [{table}], because [world] is both"),
            ("recorder", "") => "delete the table [recorder], because Pulse does not record chat".into(),
            _ => continue,
        };
        changes.push(format!("  line {line}: {into}"));
    }
    if changes.is_empty() {
        return None;
    }
    if seen.iter().any(|(table, ..)| is_guest(table)) {
        changes.push("  add `main = \"<id>\"` to [cast]. That persona gets a line of yours that names nobody".into());
    }
    if changes.iter().any(|change| change.contains("<id>")) {
        changes.push("<id> is one word in small letters that you choose, the same one in every line above.".into());
    }
    let changes = changes.join("\n");
    Some(format!("this file has the shape of an older Pulse. Change it, and see pulse.example.toml:\n{changes}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_older_file_gets_a_list_of_what_to_change_and_no_value_of_it() {
        let old = "theme = 'plain'\n[persona]\nname = 'FAKE'\ncharacter = '''\n[voice]\nFAKE'''\nmedia = 'FAKE'\n\
                   deny = [\n  'FAKE',\n]\n[cast.kaz]\nname = 'FAKE'\n[cast.kaz.voice]\ncommand = ['FAKE']\n\
                   [voice] # hers\ncommand = ['FAKE']\n[mic]\nrecord = ['FAKE']\nnames = ['FAKE']\n\
                   [responder]\nname = 'FAKE'\n[recorder]";
        let said = moved(old).unwrap();
        let lines: Vec<&str> = said.lines().skip(1).map(str::trim).collect();
        let want = [
            "line 2: [persona] becomes [persona.<id>]",
            "line 7: move `media` to a new table [cast]",
            "line 8: move `deny` to a new table [cast]",
            "line 11: [cast.kaz] becomes [persona.kaz]",
            "line 13: [cast.kaz.voice] becomes [persona.kaz.voice]",
            "line 15: [voice] becomes [persona.<id>.voice]",
            "line 19: move `names` to [persona.<id>]",
            "line 21: delete `name`",
            "line 22: delete the table [recorder]",
            "add `main = \"<id>\"` to [cast]",
            "<id> is one word",
        ];
        assert_eq!(lines.len(), want.len(), "{said}");
        for (line, want) in lines.iter().zip(want) {
            assert!(line.starts_with(want), "{want}: {line}");
        }
        assert!(!said.contains("FAKE"), "{said}");
    }

    #[test]
    fn an_older_file_with_little_in_it_is_told_what_has_no_default_now() {
        let said = moved("[persona]\n[mic]\nrecord = []").unwrap();
        assert!(said.contains("needs a `name` and a `character`") && said.contains("`needs_name = false`"), "{said}");
        for (old, says) in [
            ("[ambiance]", "line 1: [ambiance] becomes [world]"),
            ("[lens]", "line 1: [lens] becomes [world]"),
            ("[ambiance]\n[lens]", "line 1: [ambiance] becomes [world]\n  line 2: delete the table [lens]"),
            ("[world]\n[ambiance]", "line 2: delete the table [ambiance]"),
        ] {
            let said = moved(old).unwrap();
            assert!(said.contains(says), "{old:?}: {said}");
        }
        assert_eq!(moved("[world]\n[cast]\ndeny = []\n[persona.ene]\nname = 'Ene'\n[mic]\nrecord = []"), None);
    }
}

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

/// What became of the old table [errand]. It is [session] for what runs on the API key, [task] for
/// what runs on the Claude subscription, and [github] for what both need.
struct Errand {
    key: bool,
    plan: bool,
    /// What goes to a new table, by that table.
    into: Vec<(&'static str, String)>,
}

impl Errand {
    /// `None` if the file has no such table.
    fn of(seen: &[(&str, &str, usize)]) -> Option<Self> {
        let paths: Vec<String> = seen.iter().map(|(table, setting, _)| path(table, setting)).collect();
        paths.iter().find(|path| *path == "errand" || path.starts_with("errand."))?;
        let plan = paths.iter().any(|path| path.starts_with("errand.routine"));
        // Without either, it could only have been meant for a key.
        let key = !plan || paths.iter().any(|path| path == "claude.api_key") || seen.iter().any(|s| s.1 == "claude");
        Some(Self { key, plan, into: vec![] })
    }

    /// What to do with a line, if it is one to change.
    fn line(&mut self, table: &str, setting: &str) -> Option<String> {
        let path = path(table, setting);
        let below = path.strip_prefix("errand")?;
        let name = match below.split('.').collect::<Vec<_>>().as_slice() {
            [""] if !setting.is_empty() => {
                return Some(
                    "write `errand` as the tables [session], [task] and [github], see pulse.example.toml".into(),
                );
            }
            [""] => return Some(format!("[errand] becomes [{}]", if self.key { "session" } else { "task" })),
            ["", "agents", agent @ ..] => return self.agent(agent, setting.is_empty()),
            ["", name] => name.to_string(),
            _ => return None,
        };
        let mut goes = |into: &'static str| {
            self.into.push((into, name.clone()));
            Some(format!("move `{name}` to a new table [{into}]"))
        };
        match name.as_str() {
            "github_token" | "repo" | "base" => goes("github"),
            "routine" | "routine_token" if self.key => goes("task"),
            "runs_on" => Some(RUNS_ON.into()),
            "model" | "effort" if !self.key => Some(format!("delete `{name}`. The routine of [task] has its own")),
            "max_usd" | "max_usd_per_day" if !self.key => {
                Some(format!("delete `{name}`. A task has only the limits of your plan"))
            }
            _ => None,
        }
    }

    /// `below` is what comes after `errand.agents.`, and `header` whether the line is one.
    fn agent(&self, below: &[&str], header: bool) -> Option<String> {
        let fits = |name: &&str| !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase());
        let agent = match below.first() {
            Some(name) if fits(name) => format!(".{name}"),
            Some(_) => ".<name>".into(),
            None => String::new(),
        };
        match below {
            [_, "runs_on"] if self.key => Some(RUNS_ON.into()),
            [] | [_] if header && self.key => Some(format!("[errand.agents{agent}] becomes [session.agents{agent}]")),
            [] | [_] if header => Some(format!(
                "delete [errand.agents{agent}] and what is in it. A task has no agents. What Claude should know goes \
                 in `instructions` of [task]"
            )),
            [] | [_] if !self.key => Some("delete it. A task has no agents, only `instructions`".into()),
            _ => None,
        }
    }

    /// What is left to say after the lines.
    fn rest(&self) -> Vec<String> {
        let mut rest = vec![];
        if !self.into.is_empty() {
            rest.push("  the new tables, each line with the value that it has now:".into());
        }
        for table in ["github", "task"] {
            let lines: Vec<_> = self.into.iter().filter(|(into, _)| *into == table).collect();
            if !lines.is_empty() {
                rest.push(format!("    [{table}]"));
            }
            rest.extend(lines.iter().map(|(_, setting)| format!("    {setting} = ...")));
        }
        if self.plan && self.key {
            rest.push(
                "  `who`, `confirm`, `on_stream`, `full_report` and `show_seconds` of [session] are not for tasks. \
                 Write them in [task] too, if you want the same there"
                    .into(),
            );
        }
        if self.plan {
            rest.push(
                "  on claude.ai, paste task-routine.md into the prompt of your routine again. It has changed".into(),
            );
        }
        rest
    }
}

const RUNS_ON: &str = "delete `runs_on`. A session runs on your API key, and a task on your Claude subscription";

fn path(table: &str, setting: &str) -> String {
    let parts =
        [table, setting].into_iter().flat_map(|part| part.split('.')).map(|part| part.trim().trim_matches(['"', '\'']));
    parts.filter(|part| !part.is_empty()).collect::<Vec<_>>().join(".")
}

/// Each line of an older file to change, and into what. Nothing if there is none. It names tables
/// and settings, and never quotes a value.
pub fn moved(text: &str) -> Option<String> {
    let seen = seen(text);
    let has = |table: &str, setting: &str| seen.iter().any(|(t, s, _)| (*t, *s) == (table, setting));
    let is_guest = |table: &str| {
        table.strip_prefix("cast.").is_some_and(|id| id.chars().all(|c| c.is_ascii_lowercase() || c == '.'))
    };
    let mut errand = Errand::of(&seen);
    let mut changes = vec![];
    for (table, setting, line) in &seen {
        if let Some(into) = errand.as_mut().and_then(|errand| errand.line(table, setting)) {
            changes.push(format!("  line {line}: {into}"));
            continue;
        }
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
            ("banter", "") if has("huddle", "") => "delete the table [banter], because [huddle] took its place".into(),
            ("banter", "") => {
                "[banter] becomes [huddle]. It needs [digest], because they now talk about what they remember".into()
            }
            ("banter", "every_minutes") if !has("huddle", "") => {
                "`every_minutes` becomes `gap_minutes`, the least time between two. Nothing starts one by the clock"
                    .into()
            }
            ("", "banter") => "write `banter` as the table [huddle], see pulse.example.toml".into(),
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
    changes.extend(errand.iter().flat_map(Errand::rest));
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

    /// Every key that the table could hold.
    const ERRAND: &str = "[errand]\nwho = ['FAKE']\ngithub_token = 'FAKE'\nroutine = 'FAKE'\nroutine_token = 'FAKE'\n\
                          runs_on = 'FAKE'\nrepo = 'FAKE'\nbase = 'FAKE'\nconfirm = false\nmodel = 'FAKE'\n\
                          effort = 'FAKE'\nmax_usd = 1.0\nmax_usd_per_day = 1.0\non_stream = true\n\
                          full_report = true\nshow_seconds = 60\n[errand.agents.coder]\ndescription = 'FAKE'\n\
                          instructions = 'FAKE'\nskills = ['FAKE']\nopens = ['FAKE']\nruns_on = 'FAKE'\n\
                          model = 'FAKE'\neffort = 'FAKE'\nmax_usd = 1.0\n[errand.agents.FAKE]\n";

    fn lines(old: &str) -> Vec<String> {
        let said = moved(old).unwrap();
        assert!(!said.contains("FAKE"), "{said}");
        said.lines().skip(1).map(|line| line.trim().to_string()).collect()
    }

    fn starts(lines: &[String], want: &[&str]) {
        assert_eq!(lines.len(), want.len(), "{lines:#?}");
        for (line, want) in lines.iter().zip(want) {
            assert!(line.starts_with(want), "{want}: {line}");
        }
    }

    #[test]
    fn errands_on_a_key_and_a_subscription_become_sessions_and_tasks() {
        starts(
            &lines(&format!("{ERRAND}[claude]\napi_key = 'FAKE'")),
            &[
                "line 1: [errand] becomes [session]",
                "line 3: move `github_token` to a new table [github]",
                "line 4: move `routine` to a new table [task]",
                "line 5: move `routine_token` to a new table [task]",
                "line 6: delete `runs_on`",
                "line 7: move `repo` to a new table [github]",
                "line 8: move `base` to a new table [github]",
                "line 17: [errand.agents.coder] becomes [session.agents.coder]",
                "line 22: delete `runs_on`",
                "line 26: [errand.agents.<name>] becomes [session.agents.<name>]",
                "the new tables, each line with the value that it has now:",
                "[github]",
                "github_token = ...",
                "repo = ...",
                "base = ...",
                "[task]",
                "routine = ...",
                "routine_token = ...",
                "`who`, `confirm`",
                "on claude.ai, paste task-routine.md",
            ],
        );
    }

    #[test]
    fn errands_on_a_key_alone_become_sessions_and_on_a_subscription_alone_tasks() {
        let key = "[errand]\nrepo = 'FAKE'\nmax_usd = 1.0\n[errand.agents.coder]\nmodel = 'FAKE'";
        let new = "the new tables, each line with the value that it has now:";
        let session = [
            "line 1: [errand] becomes [session]",
            "line 2: move `repo` to a new table [github]",
            "line 4: [errand.agents.coder] becomes [session.agents.coder]",
            new,
            "[github]",
            "repo = ...",
        ];
        starts(&lines(key), &session);
        starts(
            &lines(ERRAND),
            &[
                "line 1: [errand] becomes [task]",
                "line 3: move `github_token` to a new table [github]",
                "line 6: delete `runs_on`",
                "line 7: move `repo` to a new table [github]",
                "line 8: move `base` to a new table [github]",
                "line 10: delete `model`",
                "line 11: delete `effort`",
                "line 12: delete `max_usd`",
                "line 13: delete `max_usd_per_day`",
                "line 17: delete [errand.agents.coder]",
                "line 26: delete [errand.agents.<name>]",
                new,
                "[github]",
                "github_token = ...",
                "repo = ...",
                "base = ...",
                "on claude.ai, paste task-routine.md",
            ],
        );
    }

    #[test]
    fn errands_written_in_one_line_are_seen_too() {
        assert!(lines("errand = { repo = 'FAKE' }")[0].contains("[session], [task] and [github]"));
        assert!(lines("[errand]\nagents.coder.runs_on = 'FAKE'\nagents.coder.model = 'FAKE'")[1].contains("`runs_on`"));
        assert!(lines("[errand.agents]\ncoder = { model = 'FAKE' }")[0].ends_with("becomes [session.agents]"));
    }

    /// What the message says to do gives a file that the hub takes.
    #[test]
    fn a_file_changed_as_it_says_is_read() {
        let text = "[persona.ene]\nname = 'Ene'\ncharacter = 'x'\n[claude]\napi_key = 'k'\n[session]\nconfirm = false\n\
                    max_usd = 1.0\n[session.agents.coder]\ndescription = 'x'\nopens = ['issue']\n\
                    [github]\ngithub_token = 't'\nrepo = 'https://github.com/o/r'\nbase = 'b'\n\
                    [task]\nroutine = 'trig_1'\nroutine_token = 't'\nconfirm = false\n";
        crate::config::Config::parse(text).unwrap();
        assert_eq!(moved(text), None);
    }

    #[test]
    fn an_older_file_with_little_in_it_is_told_what_has_no_default_now() {
        let said = moved("[persona]\n[mic]\nrecord = []").unwrap();
        assert!(said.contains("needs a `name` and a `character`") && said.contains("`needs_name = false`"), "{said}");
        for (old, says) in [
            ("[banter]\nmodel = 'FAKE'", "line 1: [banter] becomes [huddle]. It needs [digest]"),
            ("[banter]\nevery_minutes = 9", "line 2: `every_minutes` becomes `gap_minutes`"),
            ("[huddle]\n[banter]\nevery_minutes = 9", "line 2: delete the table [banter]"),
            ("banter = { model = 'FAKE' }", "line 1: write `banter` as the table [huddle]"),
            ("[ambiance]", "line 1: [ambiance] becomes [world]"),
            ("[lens]", "line 1: [lens] becomes [world]"),
            ("[ambiance]\n[lens]", "line 1: [ambiance] becomes [world]\n  line 2: delete the table [lens]"),
            ("[world]\n[ambiance]", "line 2: delete the table [ambiance]"),
        ] {
            let said = moved(old).unwrap();
            assert!(said.contains(says) && !said.contains("FAKE"), "{old:?}: {said}");
        }
        assert_eq!(moved("[world]\n[cast]\ndeny = []\n[persona.ene]\nname = 'Ene'\n[mic]\nrecord = []"), None);
    }
}

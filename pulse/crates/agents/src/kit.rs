//! What the host can give to a session and to a task alike: who does it, and the skills and texts that go with it. The
//! files leave this computer for Claude, so none that holds a key does. They are read when a job starts.

use crate::issue::Goal;
use pulse_core::Secret;
use pulse_settings::jobs::{Agent, Opens};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

/// Skills Anthropic hosts. Any other name is a folder.
pub(crate) const PREBUILT: [&str; 4] = ["pdf", "docx", "xlsx", "pptx"];

#[derive(Clone, Default)]
pub struct Kit {
    agents: BTreeMap<String, Agent>,
    /// The path of each skill or text, by the name that the host types after a `+`.
    context: BTreeMap<String, String>,
    keys: Vec<String>,
    /// The folder of `pulse.toml`.
    home: PathBuf,
}

/// What the host wants, as far as the words tell.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Wish {
    pub agent: Option<String>,
    /// Names under `[context]`.
    pub with: Vec<String>,
    pub goal: Goal,
}

#[derive(Clone)]
pub struct Skill {
    /// As it is in the settings.
    pub name: String,
    /// Each with its path in the folder. None if Anthropic hosts it.
    pub files: Vec<(String, Vec<u8>)>,
}

/// What goes with one job, as it is on the disk now.
#[derive(Default)]
pub(crate) struct Pack {
    /// Of the agent, how it works and what it may open.
    how: String,
    opens: Vec<Opens>,
    skills: Vec<Skill>,
    texts: Vec<(String, String)>,
}

impl Kit {
    /// `keys` are all that `pulse.toml` holds, so that none of them leaves with a file.
    pub fn new(
        agents: BTreeMap<String, Agent>,
        context: BTreeMap<String, String>,
        keys: &[&Secret],
        home: &Path,
    ) -> Self {
        let keys = keys.iter().filter_map(|key| key.reveal()).map(String::from).collect();
        Self { agents, context, keys, home: home.into() }
    }

    pub(crate) fn agents(&self) -> &BTreeMap<String, Agent> {
        &self.agents
    }

    pub(crate) fn home(&self) -> &Path {
        &self.home
    }

    /// The agent and the `+names` that the words begin with, and the rest as the goal.
    pub(crate) fn wish(&self, said: &str) -> Result<Wish, String> {
        let (mut agent, mut with, mut rest) = (None, vec![], said);
        loop {
            let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            if let Some(name) = word.strip_prefix('+') {
                let name = name.trim_end_matches([',', ':', '.']).to_lowercase();
                if !self.context.contains_key(&name) {
                    let known: Vec<_> = self.context.keys().map(String::as_str).collect();
                    return Err(format!("there is no {name:?} under [context]. There are: {}", known.join(", ")));
                }
                if !with.contains(&name) {
                    with.push(name);
                }
                rest = after.trim_start();
            } else if agent.is_none()
                && let Some((name, after)) = self.named(rest)
            {
                (agent, rest) = (Some(name), after);
            } else {
                return Ok(Wish { agent, with, goal: Goal::said(rest) });
            }
        }
    }

    /// The agent the goal names first, as in "coder, fix it" or "for the coder: fix it", and the rest.
    fn named<'a>(&self, goal: &'a str) -> Option<(String, &'a str)> {
        let mut rest = goal;
        loop {
            let (word, after) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            let word = word.trim_end_matches([',', ':', '.']).to_lowercase();
            if self.agents.contains_key(&word) {
                return Some((word, after.trim_start_matches([' ', ',', ':'])));
            }
            if after.is_empty() || !["for", "the", "para", "el", "la", "al"].contains(&word.as_str()) {
                return None;
            }
            rest = after.trim_start();
        }
    }

    /// The first agent among these words, as in `!cancel coder`.
    pub(crate) fn named_in(&self, said: &str) -> Option<String> {
        said.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).find(|word| self.agents.contains_key(word))
    }

    /// Reads what goes with a job for `agent`, and with it what the host added by name.
    pub(crate) fn pack(&self, agent: Option<&str>, with: &[String]) -> Result<Pack, String> {
        let mut pack = Pack::default();
        let mut names: Vec<&String> = vec![];
        if let Some(name) = agent {
            let agent = self.agents.get(name).ok_or_else(|| format!("there is no [agents.{name}]"))?;
            pack.how = format!("Work as the {name}. {} {}", agent.description.trim(), agent.instructions.trim());
            pack.opens = agent.opens.clone();
            for path in &agent.skills {
                self.add_skill(path, &mut pack)?;
            }
            names.extend(&agent.context);
        }
        for name in with {
            if !names.contains(&name) {
                names.push(name);
            }
        }
        for name in names {
            let path = self.context.get(name).ok_or_else(|| format!("there is no {name} under [context]"))?;
            if PREBUILT.contains(&path.as_str()) || self.home.join(path).is_dir() {
                self.add_skill(path, &mut pack)?;
            } else {
                let text = String::from_utf8(self.read(&self.home.join(path))?);
                let text = text.map_err(|_| format!("{path:?} is not a text in UTF-8"))?;
                pack.texts.push((name.clone(), text.trim_start_matches('\u{feff}').into()));
            }
        }
        Ok(pack)
    }

    /// Whether everything that the settings name is there and may leave this computer, for `--check`.
    pub fn check(&self) -> Vec<(String, Result<(), String>)> {
        let agents = self.agents.keys().map(|name| (format!("[agents.{name}]"), self.pack(Some(name), &[]).map(drop)));
        let one = |name: &String| self.pack(None, std::slice::from_ref(name)).map(drop);
        agents.chain(self.context.keys().map(|name| (format!("[context] {name}"), one(name)))).collect()
    }

    fn add_skill(&self, path: &str, pack: &mut Pack) -> Result<(), String> {
        if pack.skills.iter().any(|skill| skill.name == path) {
            return Ok(());
        }
        let mut files = vec![];
        if !PREBUILT.contains(&path) {
            let folder = self.home.join(path);
            if !folder.join("SKILL.md").is_file() {
                return Err(format!("skill {path:?} is not a folder with a SKILL.md in it"));
            }
            self.read_folder(&folder, "", &mut files)?;
        }
        pack.skills.push(Skill { name: path.into(), files });
        Ok(())
    }

    fn read_folder(&self, folder: &Path, inside: &str, files: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("reading {} failed: {e}", folder.display());
        let mut entries: Vec<_> = std::fs::read_dir(folder).map_err(fail)?.collect::<Result<_, _>>().map_err(fail)?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let name = format!("{inside}{}", entry.file_name().to_string_lossy());
            // It may lead out of the folder, or round in it.
            if entry.file_type().map_err(fail)?.is_symlink() {
                return Err(format!("{} is a link, and a skill must have the file itself", entry.path().display()));
            }
            match entry.path() {
                path if path.is_dir() => self.read_folder(&path, &format!("{name}/"), files)?,
                path => files.push((name, self.read(&path)?)),
            }
        }
        Ok(())
    }

    /// The one way for a file to Claude.
    fn read(&self, file: &Path) -> Result<Vec<u8>, String> {
        let at = file.display();
        let fail = |e: std::io::Error| format!("reading {at} failed: {e}");
        // A link may lead to what is refused.
        let real = file.canonicalize().map_err(fail)?;
        let is_config = real.file_name().is_some_and(|name| name.eq_ignore_ascii_case("pulse.toml"));
        if is_config || self.home.join("cache").canonicalize().is_ok_and(|cache| real.starts_with(cache)) {
            return Err(format!("{at} is Pulse's own and may hold keys, so it is not given to Claude"));
        }
        let bytes = std::fs::read(&real).map_err(fail)?;
        // Without the zeros of UTF-16, in which Windows likes to write.
        let plain: Vec<u8> = bytes.iter().copied().filter(|byte| *byte != 0).collect();
        if self.keys.iter().any(|key| plain.windows(key.len()).any(|part| part == key.as_bytes())) {
            return Err(format!("{at} has a key or token of pulse.toml in it, so it is not given to Claude"));
        }
        Ok(bytes)
    }
}

impl Pack {
    pub fn skills(&self) -> &[Skill] {
        &self.skills
    }

    /// What the owner adds and then asks. The goal is last, because the text of an issue may end it.
    pub fn brief(&self, goal: &str) -> String {
        let one = |(name, text): &(String, String)| {
            format!("The owner adds {name}:\n<context name=\"{name}\">\n{}\n</context>\n", text.trim_end())
        };
        format!("{}The owner asks: {goal}", self.texts.iter().map(one).collect::<String>())
    }

    /// How to work, for a routine, which knows neither the agents nor this computer. `goes_on` is with a pull request
    /// that is there already.
    pub fn how(&self, goes_on: bool) -> Result<String, String> {
        let mut how = vec![self.how.clone()];
        how.push(match self.opens[..] {
            [Opens::Issue] if !goes_on => "Open only an issue, and change nothing.".into(),
            [Opens::PullRequest] if !goes_on => "Open only a pull request, and no issue.".into(),
            _ => String::new(),
        });
        for Skill { name, files } in &self.skills {
            if files.is_empty() {
                how.push(format!("Use your skill {name} where it helps."));
                continue;
            }
            how.push(format!("Follow this skill where it applies:\n<skill name=\"{name}\">"));
            for (file, bytes) in files {
                let text = std::str::from_utf8(bytes)
                    .map_err(|_| format!("{file} of the skill {name} is no text, and a task can only be given text"))?;
                how.push(format!("<file name=\"{file}\">\n{}\n</file>", text.trim_end()));
            }
            how.push("</skill>".into());
        }
        how.retain(|part| !part.trim().is_empty());
        Ok(how.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn kit(home: &Path) -> Kit {
        let agents = json!({
            "coder": {"description": "Changes code.", "skills": ["skills/dev", "pdf"], "context": ["style"]},
            "reviewer": {"description": "Reports.", "opens": ["issue"]},
        });
        let context = [("style", "notes/style.md"), ("review", "skills/review"), ("gone", "notes/gone.md")];
        let context = context.map(|(name, path)| (name.to_string(), path.to_string())).into();
        let key = Secret::from("FAKE-KEY".to_string());
        Kit::new(serde_json::from_value(agents).unwrap(), context, &[&key, &Secret::default()], home)
    }

    fn home(name: &str) -> PathBuf {
        let home = std::env::temp_dir().join(format!("pulse-kit-{}-{name}", std::process::id()));
        for folder in ["notes", "skills/dev/more", "skills/review", "cache"] {
            std::fs::create_dir_all(home.join(folder)).unwrap();
        }
        for (file, text) in [
            ("notes/style.md", "Short words.\n"),
            ("skills/dev/SKILL.md", "How to build."),
            ("skills/dev/more/a.md", "More."),
            ("skills/review/SKILL.md", "How to review."),
            ("cache/a.md", "x"),
        ] {
            std::fs::write(home.join(file), text).unwrap();
        }
        home
    }

    #[test]
    fn a_job_names_its_agent_the_way_people_talk_and_what_goes_with_it() {
        let kit = kit(Path::new(""));
        let wish =
            |said| kit.wish(said).map(|w| (w.agent.unwrap_or_default(), w.with.join(" "), w.goal.words().into()));
        let is = |agent: &str, with: &str, goal: &str| Ok((agent.to_string(), with.to_string(), goal.to_string()));
        assert_eq!(wish("Coder, fix the readme"), is("coder", "", "fix the readme"));
        assert_eq!(wish("for the coder: fix it"), is("coder", "", "fix it"));
        assert_eq!(wish("para el coder, arregla el readme"), is("coder", "", "arregla el readme"));
        assert_eq!(wish("al coder: arréglalo"), is("coder", "", "arréglalo"));
        assert_eq!(wish("coder"), is("coder", "", ""));
        assert_eq!(wish("fix what the coder did"), is("", "", "fix what the coder did"));
        assert_eq!(wish("the"), is("", "", "the"));
        assert_eq!(wish("coder +style +Review, +style fix it"), is("coder", "style review", "fix it"));
        assert_eq!(wish("+style fix a+b +c"), is("", "style", "fix a+b +c"));
        assert_eq!(wish("+style coder fix it"), is("coder", "style", "fix it"));
        for said in ["+stile fix it", "coder +style +nope fix it", "+ fix it"] {
            assert!(wish(said).is_err(), "{said}");
        }
    }

    #[test]
    fn a_pack_has_what_the_agent_and_the_host_named() {
        let home = home("pack");
        let kit = kit(&home);
        let pack = kit.pack(Some("coder"), &["review".into(), "style".into()]).unwrap();
        let names: Vec<_> = pack.skills().iter().map(|skill| skill.name.as_str()).collect();
        assert_eq!(names, ["skills/dev", "pdf", "skills/review"]);
        let brief = pack.brief("fix it");
        assert_eq!(brief.matches("Short words.").count(), 1, "{brief}");
        assert!(brief.ends_with("</context>\nThe owner asks: fix it"), "{brief}");
        let how = pack.how(false).unwrap();
        for part in
            ["Work as the coder. Changes code.", "How to build.", "more/a.md", "your skill pdf", "How to review."]
        {
            assert!(how.contains(part), "{part}: {how}");
        }
        let reviewer = kit.pack(Some("reviewer"), &[]).unwrap();
        assert!(reviewer.how(false).unwrap().contains("Open only an issue"));
        assert!(!reviewer.how(true).unwrap().contains("Open only"), "the pull request is there already");
        assert_eq!(kit.pack(None, &[]).unwrap().how(false), Ok(String::new()));

        std::fs::write(home.join("skills/dev/more/b.png"), [0xff, 0xfe, 1]).unwrap();
        let pack = kit.pack(Some("coder"), &[]).unwrap();
        assert!(pack.how(false).is_err_and(|why| why.contains("more/b.png")), "a task gets text only");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_file_with_a_key_never_leaves() {
        let home = home("keys");
        let kit = |path: &str| Kit { context: [("x".to_string(), path.to_string())].into(), ..kit(&home) };
        let why = |path: &str| kit(path).pack(None, &["x".into()]).map(drop).unwrap_err();
        std::fs::write(home.join("Pulse.toml"), "bind = 'x'").unwrap();
        assert!(why("Pulse.toml").contains("Pulse's own"));
        assert!(why("notes/../cache/a.md").contains("Pulse's own"));
        assert!(why("notes/gone.md").contains("failed"));
        let wide: Vec<u8> = "a FAKE-KEY".encode_utf16().flat_map(u16::to_le_bytes).collect();
        for text in [b"see FAKE-KEY here".to_vec(), wide] {
            std::fs::write(home.join("notes/key.md"), &text).unwrap();
            std::fs::write(home.join("skills/review/key.txt"), &text).unwrap();
            for path in ["notes/key.md", "skills/review"] {
                assert!(why(path).contains("has a key") && !why(path).contains("FAKE"), "{}", why(path));
            }
        }
        std::fs::remove_dir_all(home).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn a_skill_with_a_link_is_refused() {
        let home = home("link");
        std::os::unix::fs::symlink(home.join("notes"), home.join("skills/dev/more/out")).unwrap();
        assert!(kit(&home).pack(Some("coder"), &[]).is_err_and(|why| why.contains("is a link")));
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn a_check_names_what_is_not_there() {
        let home = home("check");
        let found = kit(&home).check();
        let broken: Vec<_> = found.iter().filter(|(_, is)| is.is_err()).map(|(what, _)| what.as_str()).collect();
        assert_eq!((found.len(), broken), (5, vec!["[context] gone"]));
        std::fs::remove_dir_all(home).unwrap();
    }
}

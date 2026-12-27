//! Every example of the docs in TOML is read as the hub reads the files of the owner, so that whoever copies one can start.

use pulse_persona::phrasebook::Phrasebook;
use pulse_settings::{config::Config, own};
use std::{
    fs,
    path::{Path, PathBuf},
};
use toml::Table;

/// What an example of `pulse.toml` may leave to the rest of the file.
const AROUND: &str = "chat = {}
claude = { api_key = 'k' }
github = { github_token = 't', repo = 'https://github.com/o/r', base = 'main' }
agents.coder = { description = 'x' }
cast = { main = 'ene', media = 'persona' }
persona.ene = { name = 'Ene', character = 'x' }
persona.shintaro = { name = 'Shintaro', character = 'x' }";

struct Example {
    /// The page, and the line on which it begins.
    at: String,
    text: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pages(dir: &Path, out: &mut Vec<PathBuf>) {
    for path in fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()) {
        if path.is_dir() {
            pages(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

/// The blocks of a page that are TOML. Those that only include a whole file are left out, as other tests read that file.
fn examples(page: &str, doc: &str) -> Vec<Example> {
    let mut lines = doc.lines().enumerate();
    let mut found = vec![];
    while let Some((at, line)) = lines.next() {
        if line.trim() != "```toml" {
            continue;
        }
        let block = lines.by_ref().map(|(_, line)| line).take_while(|line| line.trim() != "```");
        let text = block.map(|line| format!("{}\n", line.trim_start())).collect::<String>();
        // The owner puts their own there, and the hub rightly refuses the dots.
        let text = text.replace("trig_...", "trig_01AB");
        if !text.starts_with("{{#include") {
            found.push(Example { at: format!("{page}, the block at line {}", at + 1), text });
        }
    }
    found
}

/// `more` with what it does not say itself.
fn with(mut more: Table, around: Table) -> Table {
    for (name, value) in around {
        match (more.remove(&name), value) {
            (Some(toml::Value::Table(own)), toml::Value::Table(value)) => {
                more.insert(name, with(own, value).into());
            }
            (own, value) => {
                more.insert(name, own.unwrap_or(value));
            }
        }
    }
    more
}

fn parsed(text: &str) -> Table {
    text.parse().unwrap()
}

/// Whether the hub takes it in the file that it is a piece of, which its names tell.
fn accepted(text: &str) -> Result<(), String> {
    let table: Table = text.parse().map_err(|e| format!("{e}"))?;
    let has = |names: &[&str]| names.iter().any(|name| table.contains_key(*name));
    if has(&["views", "components", "effects", "theme", "viewers_rest_seconds"]) {
        return Config::read("[chat]", Some(text)).map(drop);
    }
    if has(&["draw"]) {
        return Config::read("[chat]", Some(&format!("[components.example]\n{text}"))).map(drop);
    }
    if has(&["line"]) {
        let cast = Config::parse(AROUND)?.cast()?.expect("it has personas");
        return Phrasebook::parse(text, &cast, 0).map(drop);
    }
    Config::parse(&with(table, parsed(AROUND)).to_string()).map(drop)
}

/// Whether it is a piece of `my-world`: a `component.toml`, or an entry of `effects.toml`.
fn is_own(example: &Example) -> bool {
    example
        .text
        .parse::<Table>()
        .is_ok_and(|table| ["shows", "scales", "effect"].iter().any(|key| table.contains_key(*key)))
}

/// Opens a `my-world` with these. A process can do so once.
fn open_own(own: &[&Example]) -> Result<(), String> {
    let (effects, components): (Vec<&Example>, Vec<&Example>) =
        own.iter().partition(|one| one.text.starts_with("[[effect]]"));
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("docs").join(own::FOLDER);
    let _ = fs::remove_dir_all(&dir);
    for (one, name) in components.iter().zip('a'..='z') {
        let folder = dir.join("components").join(name.to_string());
        fs::create_dir_all(&folder).unwrap();
        for (file, text) in
            [("component.toml", one.text.as_str()), (&format!("{name}.js"), ""), (&format!("{name}.css"), "")]
        {
            fs::write(folder.join(file), text).unwrap();
        }
    }
    if !effects.is_empty() {
        fs::write(dir.join("effects.toml"), effects.iter().map(|one| one.text.as_str()).collect::<String>()).unwrap();
    }
    own::open(&dir)
}

#[test]
fn every_example_in_the_docs_is_accepted() {
    let mut found = vec![root().join("README.md"), root().join("../README.md")];
    pages(&root().join("docs"), &mut found);
    let read = |page: &PathBuf| {
        let name = page.strip_prefix(root()).unwrap().to_string_lossy().replace('\\', "/");
        examples(&name, &fs::read_to_string(page).unwrap())
    };
    let all: Vec<Example> = found.iter().flat_map(read).collect();
    let (own, pieces): (Vec<&Example>, Vec<&Example>) = all.iter().partition(|one| is_own(one));
    assert!(!own.is_empty() && pieces.len() > 20, "the examples are not found any more");

    let mut refused = vec![];
    if let Err(why) = open_own(&own) {
        let at: Vec<_> = own.iter().map(|one| one.at.as_str()).collect();
        refused.push(format!("{}: {why}", at.join(" or ")));
    }
    refused.extend(pieces.iter().filter_map(|one| Some(format!("{}: {}", one.at, accepted(&one.text).err()?))));
    assert!(refused.is_empty(), "the hub refuses examples of the docs:\n{}", refused.join("\n"));
    one_that_cannot_work_is_caught();
}

/// Not a test of its own, as whoever reads settings first decides which `my-world` this process has.
fn one_that_cannot_work_is_caught() {
    let doc =
        "Text\n```toml\n{{#include ../x.toml}}\n```\n1. In a list:\n\n   ```toml\n   [vote]\n   seconds = 5\n   ```\n";
    let found = examples("docs/start.md", doc);
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].at.as_str(), found[0].text.as_str()),
        ("docs/start.md, the block at line 7", "[vote]\nseconds = 5\n")
    );
    for (text, says) in [
        (found[0].text.as_str(), "[vote]"),
        ("[[when]]\nhear = 'a.b'\ndo = '!effect rain'", "none yet"),
        ("[persona.ene]\nmood = 'x'", "unknown field `mood`"),
        ("[components.nope]", "nope"),
        ("[views.wide]\nnope = {}", "no component"),
        ("draw = { shows = 'a', as = 'pie' }", "expected one of `number`"),
        ("[[line]]\nevent = 'raid'\ntext = '{x}'", "may only use"),
        ("[nothing]", "unknown field `nothing`"),
    ] {
        let why = accepted(text).unwrap_err();
        assert!(why.contains(says), "{text}: {why}");
    }
}

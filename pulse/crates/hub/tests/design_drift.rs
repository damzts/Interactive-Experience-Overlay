//! Fails when `skills/pulse-dev/design.md` and the code disagree about what exists, when a table of
//! `pulse.toml` has no page, or when a page points at nothing.

use pulse_agents::{DemoNode, DigestNode, HuddleNode, ResponderNode, SessionRunner, TaskRunner};
use pulse_core::config::Config;
use pulse_hub::minds::{backstage::Backstage, chat_wall::ChatWall};
use pulse_link::{Grant, Node};
use pulse_persona::{
    ChatAskerNode, ChatReaderNode, DeskNode, HostCaption, HostGate, IdleNode, MouthNode, NowNode, Presenter,
    ThanksNode, ViewerGate, VoiceNode, host_mic::HostMic,
};
use pulse_world::{Herald, HintsNode, ThemeNode, VoteNode, WorldKeeper};
use std::{fs, path::Path, path::PathBuf};

fn grant<N: Node>() -> (&'static str, Grant) {
    (N::WHO, N::MAY)
}

/// Every built-in node with what its code says it may do.
fn grants() -> Vec<(&'static str, Grant)> {
    let twitch = Grant { say: &pulse_twitch::SAYS, ..Grant::NONE };
    vec![
        (pulse_twitch::WHO, twitch),
        grant::<HostGate>(),
        grant::<ViewerGate>(),
        grant::<NowNode>(),
        grant::<DigestNode>(),
        grant::<ChatAskerNode>(),
        grant::<ResponderNode>(),
        grant::<HuddleNode>(),
        grant::<ChatReaderNode>(),
        grant::<IdleNode>(),
        grant::<ThanksNode>(),
        grant::<MouthNode>(),
        grant::<Presenter>(),
        grant::<VoiceNode>(),
        grant::<WorldKeeper>(),
        grant::<Herald>(),
        grant::<ThemeNode>(),
        grant::<VoteNode>(),
        grant::<HintsNode>(),
        grant::<SessionRunner>(),
        grant::<TaskRunner>(),
        grant::<ChatWall>(),
        grant::<Backstage>(),
        grant::<DeskNode>(),
        grant::<HostMic>(),
        grant::<HostCaption>(),
        grant::<DemoNode>(),
    ]
}

/// The topics as a table cell.
fn cell(topics: &[&str], peek: &[&str]) -> String {
    let shown = topics.iter().map(|t| format!("`{t}`")).chain(peek.iter().map(|t| format!("`{t}` (peek)")));
    Some(shown.collect::<Vec<_>>().join(", ")).filter(|c| !c.is_empty()).unwrap_or_else(|| "none".into())
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, ext, out);
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

/// Cells of every row of the table whose header starts with `| {first} |`.
fn table<'a>(doc: &'a str, first: &str) -> Vec<Vec<&'a str>> {
    let header = format!("| {first} |");
    doc.lines()
        .skip_while(|l| !l.starts_with(&header))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| l.trim_matches('|').split('|').map(str::trim).collect())
        .collect()
}

fn known_tag(tag: &str) -> bool {
    tag == "(built)"
        || tag == "(later)"
        || tag.strip_prefix("(planned M").and_then(|r| r.strip_suffix(')')).is_some_and(|m| m.parse::<u8>().is_ok())
}

/// `stage.put/remove` is shorthand for `stage.put` and `stage.remove`.
fn expand(cell: &str) -> Vec<String> {
    let mut parts = cell.trim_matches('`').split('/');
    let head = parts.next().unwrap_or_default().to_string();
    let stem = head.rsplit_once('.').map_or("", |(s, _)| s).to_string();
    std::iter::once(head).chain(parts.map(|verb| format!("{stem}.{verb}"))).collect()
}

fn node_has_code(name: &str) -> bool {
    let root = root();
    if name == "overlay" {
        return root.join("world/index.html").exists();
    }
    let mut sources = vec![];
    files(&root.join("crates"), "rs", &mut sources);
    let module = format!("{}.rs", name.replace('-', "_"));
    root.join("crates").join(name).is_dir() || sources.iter().any(|p| p.ends_with(&module))
}

/// Topic constants declared in `wire`.
fn wire_topics() -> Vec<String> {
    let mut sources = vec![];
    files(&root().join("crates/wire/src"), "rs", &mut sources);
    sources
        .iter()
        .flat_map(|p| {
            let text = fs::read_to_string(p).unwrap();
            text.lines()
                .filter_map(|l| l.trim().strip_prefix("pub const ")?.split_once(": &str = \""))
                .filter_map(|(_, v)| v.strip_suffix("\";").map(str::to_string))
                .filter(|v| v.contains('.'))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn problems(doc: &str) -> Vec<String> {
    let mut found = vec![];
    let nodes = table(doc, "Node");
    let topics = table(doc, "Topic");
    if nodes.is_empty() || topics.is_empty() {
        return vec!["node or topic table is missing".into()];
    }
    for row in &nodes {
        let (name, tag) = (row[0].trim_matches('`'), *row.last().unwrap());
        if !known_tag(tag) {
            found.push(format!("node {name}: unknown status {tag:?}"));
        }
        if tag == "(built)" && !node_has_code(name) {
            found.push(format!("node {name} is tagged built but has no code"));
        }
    }
    for (who, may) in grants() {
        let Some(row) = nodes.iter().find(|row| row[0].trim_matches('`') == who) else {
            found.push(format!("node {who} is not in the table"));
            continue;
        };
        for (does, code, doc) in
            [("publishes", cell(may.say, &[]), row[2]), ("subscribes to", cell(may.hear, may.peek), row[3])]
        {
            if code != doc {
                found.push(format!("node {who} {does} {code}, the table says {doc}"));
            }
        }
    }
    let declared = wire_topics();
    let mut documented = vec![];
    for row in &topics {
        let tag = *row.last().unwrap();
        for topic in expand(row[0]) {
            if !known_tag(tag) {
                found.push(format!("topic {topic}: unknown status {tag:?}"));
            }
            if tag == "(built)" && !declared.contains(&topic) {
                found.push(format!("topic {topic} is tagged built but wire has no constant"));
            }
            documented.push(topic);
        }
    }
    for topic in declared.iter().filter(|t| !documented.contains(t)) {
        found.push(format!("wire declares {topic} but the topic map omits it"));
    }
    found
}

fn design() -> String {
    fs::read_to_string(root().join("skills/pulse-dev/design.md")).unwrap()
}

#[test]
fn design_matches_the_code() {
    assert_eq!(problems(&design()), Vec::<String>::new());
}

#[test]
fn a_wrong_tag_is_caught() {
    let wrong = design().replace("| nothing visible | (built) |", "| nothing visible | (done) |");
    assert!(problems(&wrong).iter().any(|p| p.contains("unknown status")));
    let early = design().replace("| `idle` | Mind |", "| `doorman` | Mind |");
    assert!(problems(&early).iter().any(|p| p.contains("doorman is tagged built")));
    let more = design()
        .replace("| `host-mic` | Sense | `host.heard`, `host.hearing` |", "| `host-mic` | Sense | `host.cmd` |");
    assert!(problems(&more).iter().any(|p| p.contains("host-mic publishes `host.heard`")));
    let gone = design().replace("| `twitch.chat` | twitch |", "| `twitch.gone` | twitch |");
    assert!(problems(&gone).iter().any(|p| p.contains("omits")));
}

/// Every name that may stand at the top level of `pulse.toml`, as its own error lists them.
fn settings() -> Vec<String> {
    let why = Config::parse("nope = 1").unwrap_err();
    let (_, names) = why.split_once("expected one of").expect("the error lists the names");
    names.split('`').skip(1).step_by(2).map(str::to_string).collect()
}

/// The part of a link that is a file, and the heading in it.
fn links(doc: &str) -> impl Iterator<Item = (&str, &str)> {
    let targets = doc.split("](").skip(1).filter_map(|rest| Some(rest.split_once(')')?.0));
    targets.filter(|to| !to.contains("://")).map(|to| to.split_once('#').unwrap_or((to, "")))
}

/// Headings as GitHub names them in an address.
fn anchors(doc: &str) -> Vec<String> {
    let kept = |c: &char| c.is_alphanumeric() || [' ', '-', '_'].contains(c);
    let slug = |heading: &str| heading.trim().to_lowercase().chars().filter(kept).collect::<String>().replace(' ', "-");
    doc.lines().filter(|l| l.starts_with('#')).map(|l| slug(l.trim_start_matches('#'))).collect()
}

/// Links of `doc`, a page in `dir`, that lead nowhere.
fn broken_links(doc: &str, dir: &Path) -> Vec<String> {
    let leads = |(file, heading): &(&str, &str)| {
        let page = if file.is_empty() { Ok(doc.to_string()) } else { fs::read_to_string(dir.join(file)) };
        page.is_ok_and(|page| heading.is_empty() || anchors(&page).iter().any(|a| a == heading))
    };
    links(doc).filter(|link| !leads(link)).map(|(file, heading)| format!("{file}#{heading}")).collect()
}

/// Whether `text` names this table or setting of `pulse.toml`.
fn names(text: &str, setting: &str) -> bool {
    [format!("`{setting}`"), format!("`[{setting}]`"), format!("`[{setting}.")].iter().any(|form| text.contains(form))
}

/// Every table and setting with the page that `readme` links to for it.
fn pages(readme: &str) -> Vec<(String, String)> {
    let features = table(readme, "Feature").into_iter().map(|row| (row[1], row[0]));
    let rows: Vec<_> = features.chain(table(readme, "Setting").into_iter().map(|row| (row[0], row[1]))).collect();
    let page = |name: &String| {
        let link = rows.iter().find(|(cell, _)| names(cell, name)).and_then(|(_, cell)| links(cell).next());
        link.unwrap_or_else(|| panic!("no table of README.md links to a page for {name}")).0.to_string()
    };
    // `[[pass]]` is for programs outside the hub.
    settings().into_iter().filter(|name| name != "pass").map(|name| (name.clone(), page(&name))).collect()
}

/// Pages of `docs/features/` that are about more than one feature.
fn shared(pages: &[(String, String)]) -> Vec<&str> {
    // `[cast]` turns nothing on. It is what the personas share.
    let features = || pages.iter().filter(|(name, page)| name != "cast" && page.starts_with("docs/features/"));
    let twice = |page: &str| features().filter(|(_, other)| other == page).count() > 1;
    features().map(|(_, page)| page.as_str()).filter(|page| twice(page)).collect()
}

#[test]
fn every_table_has_a_page_and_no_two_features_share_one() {
    let readme = fs::read_to_string(root().join("README.md")).unwrap();
    let pages = pages(&readme);
    assert!(pages.iter().any(|(name, _)| name == "twitch"), "{pages:?}");
    for (name, page) in &pages {
        let text = fs::read_to_string(root().join(page)).unwrap_or_default();
        assert!(names(&text, name), "{page} says nothing about {name}");
    }
    assert_eq!(shared(&pages), Vec::<&str>::new(), "two features on one page mean that the split is wrong");
}

#[test]
fn two_features_on_one_page_are_caught() {
    let readme = fs::read_to_string(root().join("README.md")).unwrap();
    let wrong = readme.replace("docs/features/hints.md", "docs/features/vote.md");
    assert_eq!(shared(&pages(&wrong)), ["docs/features/vote.md"; 2]);
}

#[test]
fn no_page_points_at_nothing() {
    let mut pages = vec![root().join("README.md")];
    files(&root().join("docs"), "md", &mut pages);
    files(&root().join("skills"), "md", &mut pages);
    for page in &pages {
        let doc = fs::read_to_string(page).unwrap();
        assert_eq!(broken_links(&doc, page.parent().unwrap()), Vec::<String>::new(), "{}", page.display());
    }
    // Pages are also named in messages, comments and scripts.
    let mut texts = pages;
    for ext in ["rs", "toml"] {
        files(&root().join("crates"), ext, &mut texts);
    }
    for entry in fs::read_dir(root()).unwrap().flatten() {
        let ext = entry.path().extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        // Not `pulse.toml`, which holds keys.
        if entry.file_name() == "pulse.example.toml" || ext == "ps1" {
            texts.push(entry.path());
        }
    }
    for path in &texts {
        let text = fs::read_to_string(path).unwrap();
        let words = text.split(|c: char| !c.is_ascii_alphanumeric() && !['/', '-', '_', '.'].contains(&c));
        let named = words.map(|w| w.trim_end_matches('.')).filter(|w| w.starts_with("docs/") && w.ends_with(".md"));
        for page in named {
            assert!(root().join(page).is_file(), "{} names {page}, which is not there", path.display());
        }
    }
}

#[test]
fn a_link_that_leads_nowhere_is_caught() {
    let docs = root().join("docs");
    let doc =
        "# Here\n[a](#here) [b](overlay.md#the-parts) [c](https://x.y/z) [d](gone.md) [e](overlay.md#gone) [f](#gone)";
    assert_eq!(broken_links(doc, &docs), ["gone.md#", "overlay.md#gone", "#gone"]);
}

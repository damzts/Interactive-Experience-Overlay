//! Fails when `DESIGN.md` and the code disagree about what exists.

use std::{fs, path::Path, path::PathBuf};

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
        return root.join("face/index.html").exists() || root.join("crates/hub/overlay.html").exists();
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
    fs::read_to_string(root().join("DESIGN.md")).unwrap()
}

#[test]
fn design_matches_the_code() {
    assert_eq!(problems(&design()), Vec::<String>::new());
}

#[test]
fn a_wrong_tag_is_caught() {
    let wrong = design().replace("| nothing visible | (built) |", "| nothing visible | (done) |");
    assert!(problems(&wrong).iter().any(|p| p.contains("unknown status")));
    let early = design().replace("persona is mute | (planned M2) |", "persona is mute | (built) |");
    assert!(problems(&early).iter().any(|p| p.contains("mouth is tagged built")));
    let gone = design().replace("| `twitch.chat` | twitch |", "| `twitch.gone` | twitch |");
    assert!(problems(&gone).iter().any(|p| p.contains("omits")));
}

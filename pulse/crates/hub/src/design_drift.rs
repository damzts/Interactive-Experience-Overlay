//! Writes the tables of the docs that are made from the code, and fails when they are old. Fails too when a table of
//! `pulse.toml` is on no page, when a page is not in the menu of the site, is too long or points at nothing, or when it uses a
//! word that is not used. `BLESS=1 cargo test -p pulse-hub made_from_the_code` writes the tables.

use super::{check::built_in, setup, start::start};
use pulse_hub::{Hub, Pass};
use pulse_settings::{components, config::Config};
use pulse_wire::{
    stage, topic, twitch,
    world::{self, By},
};
use serde_json::json;
use std::{fs, net::TcpListener, path::Path, path::PathBuf, sync::Arc};

/// The example with every setting on, except for what the test's own folder does not have.
fn everything() -> String {
    let on = |line: &'static str| line.strip_prefix('#').filter(|rest| !rest.starts_with(' ')).unwrap_or(line);
    let example = include_str!("../../../pulse.example.toml").lines().map(on);
    let does_nothing = if cfg!(windows) { "['cmd', '/c', 'exit']" } else { "['true']" };
    let lines = example.map(|line| match line.split(" = ").next() {
        Some("listen") => format!("listen = {does_nothing}"),
        // An engine starts a program at once, and only Windows has that.
        Some("engine") if !line.contains("= \"whisper\"") => format!("command = {does_nothing}"),
        Some("engine" | "device" | "voice" | "steps" | "threads") => String::new(),
        Some("model") if line.contains("= \"turbo\"") => String::new(),
        Some("command") if line.contains("= []") => String::new(),
        // There is no such folder where the test runs.
        Some("skills") => "skills = []".into(),
        _ => line.into(),
    });
    lines.collect::<Vec<String>>().join("\n")
}

/// Pulse with these arguments. Twitch is an address where nobody answers.
async fn started(home: &Path, args: &[&str]) -> Arc<Hub> {
    let file = home.join("pulse.toml");
    let args = args.iter().chain(&["--config", file.to_str().unwrap()]).map(|arg| arg.to_string()).collect::<Vec<_>>();
    let mut setup = setup(args.into_iter()).unwrap_or_else(|why| panic!("{why}"));
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap();
    setup.fake_twitch = Some(nobody.local_addr().unwrap());
    let hub = Hub::new(setup.passes.clone());
    start(&hub, Box::leak(Box::new(setup))).await.unwrap();
    hub
}

/// The passes of the nodes that it starts.
async fn starts(home: &Path, args: &[&str]) -> Vec<Pass> {
    started(home, args).await.bus().passes().to_vec()
}

/// Every built-in node with what its code says it may do, from the same start as the owner's.
async fn nodes(test: &str) -> Vec<Pass> {
    // Beside this program in `target`, because Windows deletes no folder that a program of the mic still runs in.
    let home = std::env::current_exe().unwrap().with_file_name(format!("drift-{test}"));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("pulse.toml"), everything()).unwrap();
    fs::write(home.join("phrasebook.toml"), "").unwrap();
    // For `flow` and `evening`, and for `viewer-gate`, which is there only if viewers may bring an effect.
    fs::write(home.join("world.toml"), "[components.flow]\n[components.street]\n[effects.rain]\nby = ['viewer']")
        .unwrap();
    let mut nodes = starts(&home, &[]).await;
    let demo = starts(&home, &["--demo"]).await;
    nodes.extend(demo.into_iter().filter(|pass| pass.who == "demo"));
    // What it hears and says is up to the owner, and here only from the example.
    let rules = nodes.iter_mut().find(|pass| pass.who == "rules").expect("the example has a rule");
    (rules.hear, rules.say) = (vec![], vec![]);
    nodes
}

/// The topics as a table cell.
fn cell(topics: &[String], peek: &[String]) -> String {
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

/// The name of every node in a crate of features, with the first sentence of its file.
fn written() -> Vec<(String, String)> {
    let mut sources = vec![];
    for name in ["twitch", "persona", "world", "agents"] {
        files(&root().join("crates").join(name).join("src"), "rs", &mut sources);
    }
    let node = |path: &PathBuf| {
        let text = fs::read_to_string(path).unwrap();
        let who = |line: &str| Some(line.trim().strip_prefix("const WHO: &str = \"")?.strip_suffix("\";")?.to_string());
        let about =
            text.lines().map_while(|line| line.strip_prefix("//!")).map(str::trim).collect::<Vec<_>>().join(" ");
        let first = about.split_once(". ").map_or(about.as_str(), |(first, _)| first).trim_end_matches('.');
        Some((text.lines().find_map(who)?, first.to_string()))
    };
    sources.iter().filter_map(node).collect()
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

const NODES: &str = "docs/nodes.md";
const SCREEN: &str = "docs/world/screen.md";

fn read(page: &str) -> String {
    let text = fs::read_to_string(root().join(page)).unwrap_or_else(|why| panic!("{page}: {why}"));
    text.replace("\r\n", "\n")
}

/// Every node with what it is, hears and says.
fn node_table(nodes: &[Pass], written: &[(String, String)]) -> String {
    let mut rows: Vec<String> = nodes
        .iter()
        .map(|node| {
            let about = written.iter().find(|(who, _)| *who == node.who).map_or("", |(_, about)| about);
            assert!(!about.is_empty(), "the file of {} does not say in its first line what it is", node.who);
            let (hears, says) = match node.who.as_str() {
                "rules" => ("what they name".into(), "what they name".into()),
                _ => (cell(&node.hear, &node.peek), cell(&node.say, &[])),
            };
            format!("| `{}` | {about} | {hears} | {says} |", node.who)
        })
        .collect();
    rows.sort();
    format!("| Node | What it is | Hears | Says |\n|---|---|---|---|\n{}", rows.join("\n"))
}

/// Every topic with who says it and who hears it.
fn topic_table(nodes: &[Pass]) -> String {
    let mut topics = wire_topics();
    topics.sort();
    let who = |topic: &str, of: fn(&Pass) -> Vec<String>| {
        // Whoever knows of everything is told once, in the other table.
        let those = nodes
            .iter()
            .filter(|node| !node.peek.iter().any(|all| all == "**"))
            .filter(|node| topic::matches_any(&of(node), topic));
        let mut names: Vec<String> = those.map(|node| node.who.clone()).collect();
        names.sort();
        cell(&names, &[])
    };
    let row = |topic: &String| {
        let (said, heard) = (who(topic, |n| n.say.clone()), who(topic, |n| [&n.hear[..], &n.peek].concat()));
        format!("| `{topic}` | {said} | {heard} |")
    };
    format!("| Topic | Said by | Heard by |\n|---|---|---|\n{}", topics.iter().map(row).collect::<Vec<_>>().join("\n"))
}

/// Where each component is, and how big that is on the usual canvas.
fn component_table() -> String {
    let row = |one: &components::Component| {
        let at = one.position.map_or([0.0, 0.0, 100.0, 100.0], |p| [p.x, p.y, p.width, p.height]);
        let needs: Vec<String> = one.needs.iter().map(|table| format!("`[{table}]`")).collect();
        let needs = if needs.is_empty() { "nothing".into() } else { needs.join(" or ") };
        let pixels = |percent: f64, of: f64| (percent * of / 100.0).round();
        let [x, y, width, height] = at;
        let (wide, high) = (pixels(width, 1920.0), pixels(height, 1080.0));
        format!("| `{}` | {needs} | {x}% | {y}% | {width}% | {height}% | {wide} x {high} |", one.name)
    };
    format!(
        "| Component | Needs | From the left | From the top | Width | Height | Pixels at 1920 x 1080 |\n\
         |---|---|---|---|---|---|---|\n{}",
        components::all().iter().map(row).collect::<Vec<_>>().join("\n")
    )
}

/// `doc` with this table in the place that is marked for it.
fn with_table(doc: &str, name: &str, table: &str) -> String {
    let mark = format!("<!-- made from the code: {name} -->\n");
    let (before, rest) = doc.split_once(&mark).unwrap_or_else(|| panic!("no page has a place for {name}"));
    let (_, after) = rest.split_once("<!-- end -->").expect("the place has an end");
    format!("{before}{mark}\n{table}\n\n<!-- end -->{after}")
}

#[tokio::test]
async fn tables_made_from_the_code_are_current() {
    let nodes = nodes("matches").await;
    let list = with_table(&read(NODES), "nodes", &node_table(&nodes, &written()));
    let list = with_table(&list, "topics", &topic_table(&nodes));
    let screen = with_table(&read(SCREEN), "components", &component_table());
    for (page, made) in [(NODES, list), (SCREEN, screen)] {
        if std::env::var_os("BLESS").is_some() {
            fs::write(root().join(page), &made).unwrap();
        }
        assert!(read(page) == made, "{page} is old, run `BLESS=1 cargo test -p pulse-hub made_from_the_code`");
    }
}

/// The hub knows no theme, so it checks one only because a feature asks it to.
#[tokio::test]
async fn a_theme_that_is_not_there_never_gets_on_stage() {
    let hub = Hub::new(Default::default());
    let setup = setup(["--dev-open".to_string()].into_iter()).unwrap_or_else(|why| panic!("{why}"));
    start(&hub, Box::leak(Box::new(setup))).await.unwrap();
    let wear = |name: &str| json!({"id": "look", "kind": "theme", "props": {"name": name}});
    assert!(hub.say("x", stage::PUT, wear("../world"), None).unwrap_err().why.contains("small letters"));
    assert_eq!(hub.say("x", stage::PUT, wear("neon"), None).unwrap_err().why, "\"neon\" is no theme");
    hub.say("x", stage::PUT, wear("plain"), None).unwrap();
}

#[tokio::test]
async fn every_node_that_is_written_starts_and_every_topic_is_used() {
    let nodes = nodes("starts").await;
    for (who, _) in written() {
        assert!(nodes.iter().any(|node| node.who == who), "nothing starts {who}, or not with every setting on");
    }
    for topic in wire_topics() {
        assert!(nodes.iter().any(|node| topic::matches_any(&node.say, &topic)), "no node may say {topic}");
    }
}

#[tokio::test]
async fn the_owners_pictures_are_there_without_a_persona() {
    let home = std::env::current_exe().unwrap().with_file_name("drift-pictures");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("pulse.toml"), "[cast]\nmedia = 'pics'").unwrap();
    assert_eq!(started(&home, &[]).await.media(), Some(home.join("pics").as_path()));
}

#[tokio::test]
async fn a_check_knows_which_nodes_start() {
    let home = std::env::current_exe().unwrap().with_file_name("drift-check");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("phrasebook.toml"), "").unwrap();
    let persona = "[persona.ene]\nname = 'Ene'\ncharacter = 'a tease'\n";
    let some = "[[pass]]\nwho = 'lamp'\nkey = 'k'\n".to_string();
    let rain = "[effects.rain]\nby = ['viewer']";
    for (toml, world) in [
        (everything(), rain),
        (everything(), ""),
        (
            format!("{some}[[when]]\nhear = 'a.b'\nsay = 'b.c'\n"),
            "[components.flow]\nalone = true\n[components.street]",
        ),
        (persona.into(), ""),
        (format!("{persona}[claude]\napi_key = 'k'\n[digest]\n[vote]\n"), rain),
    ] {
        fs::write(home.join("pulse.toml"), &toml).unwrap();
        fs::write(home.join("world.toml"), world).unwrap();
        let config = Config::read(&toml, Some(world)).unwrap();
        let sorted = |passes: Vec<Pass>| {
            let mut names: Vec<String> = passes.into_iter().map(|pass| pass.who).collect();
            names.sort();
            names
        };
        let told = [built_in(&config), config.passes().all().to_vec()].concat();
        assert_eq!(sorted(told), sorted(starts(&home, &[]).await), "add it to `built_in`");
    }
}

/// Those that read chat and keep none of its words: two gates that pass a command on at once, and two that count.
const KEEP_NO_CHAT: [&str; 4] = ["host-gate", "viewer-gate", "vote", "crowd"];

/// Nodes that read chat and would not learn that a moderator took some of it away.
fn never_forget(starts: &[Pass]) -> Vec<&str> {
    let hears = |node: &Pass, topic| topic::matches_any(&node.hear, topic);
    let deaf = |node: &&Pass| hears(node, twitch::CHAT) && !hears(node, twitch::REMOVED);
    let deaf = starts.iter().filter(deaf).map(|node| node.who.as_str());
    deaf.filter(|who| !KEEP_NO_CHAT.contains(who)).collect()
}

#[tokio::test]
async fn whoever_reads_chat_hears_what_was_removed() {
    let mut nodes = nodes("removed").await;
    assert_eq!(
        never_forget(&nodes),
        Vec::<&str>::new(),
        "hear `twitch.removed` and forget it, see docs/inside/trust.md"
    );
    for who in KEEP_NO_CHAT {
        assert!(nodes.iter().any(|node| node.who == who), "{who} is gone, so take it off the list");
    }
    nodes.push(Pass { who: "butler".into(), hear: vec!["twitch.chat".into()], ..Pass::default() });
    assert_eq!(never_forget(&nodes), ["butler"]);
}

#[tokio::test]
async fn every_node_that_asks_for_an_effect_is_believed_and_no_other() {
    let nodes = nodes("asks").await;
    let mut ask: Vec<_> = nodes.iter().filter(|node| topic::matches_any(&node.say, world::ASK)).collect();
    ask.sort_by(|a, b| a.who.cmp(&b.who));
    let ask: Vec<_> = ask.iter().map(|node| node.who.as_str()).collect();
    let all = [By::Vote, By::Host, By::Viewer, By::Persona, By::Follow, By::Raid];
    let mut believed: Vec<_> = all.into_iter().filter_map(By::node).collect();
    believed.sort_unstable();
    believed.dedup();
    assert_eq!(ask, believed);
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
    [format!("`{setting}`"), format!("`[{setting}]`"), format!("`[[{setting}]]`"), format!("`[{setting}.")]
        .iter()
        .any(|form| text.contains(form))
}

/// Those that no feature is turned on with: what features share, and `[[pass]]` for programs outside the hub.
const NO_FEATURE: [&str; 8] = ["bind", "origins", "cast", "host", "github", "agents", "context", "pass"];

/// Settings that `doc` says nothing about.
fn unnamed(doc: &str, settings: &[String]) -> Vec<String> {
    settings.iter().filter(|name| !names(doc, name)).cloned().collect()
}

#[test]
fn every_feature_can_be_found() {
    let settings = settings();
    let mut pages = vec![];
    PARTS.iter().for_each(|part| files(&root().join("docs").join(part), "md", &mut pages));
    let depth: String = pages.iter().map(|page| fs::read_to_string(page).unwrap()).collect();
    let tables: Vec<String> = settings.into_iter().filter(|name| name != "pass").collect();
    let explained: Vec<String> = tables.iter().filter(|name| *name != "host").cloned().collect();
    assert_eq!(unnamed(&depth, &explained), Vec::<String>::new(), "no page of the four parts is about these");
    assert!(names(&read("docs/rules/commands.md"), "host"));
    let list = read("docs/start.md");
    let features: Vec<String> = tables.into_iter().filter(|name| !NO_FEATURE.contains(&name.as_str())).collect();
    assert_eq!(unnamed(&list, &features), Vec::<String>::new(), "docs/start.md leaves these out");
    assert_eq!(unnamed(&list.replace("`[vote]`", ""), &features), ["vote"]);
}

/// Pages of `docs` that the menu leaves out, or has more than once.
fn not_once(menu: &str, pages: &[String]) -> Vec<String> {
    let times = |page: &str| links(menu).filter(|(file, _)| *file == page).count();
    pages.iter().filter(|page| times(page) != 1).cloned().collect()
}

#[test]
fn every_page_is_in_the_menu_once() {
    let mut found = vec![];
    let docs = root().join("docs");
    files(&docs, "md", &mut found);
    let name = |page: &PathBuf| page.strip_prefix(&docs).unwrap().to_string_lossy().replace('\\', "/");
    let pages: Vec<String> = found.iter().map(name).filter(|page| page != "SUMMARY.md").collect();
    let menu = read("docs/SUMMARY.md");
    assert_eq!(not_once(&menu, &pages), Vec::<String>::new());
    assert_eq!(not_once(&menu.replace("(rules/rules.md)", "(rules/commands.md)"), &pages).len(), 2);
}

/// Links that work in the repository and not on the site, which has only the folder `docs`.
fn leaving<'a>(doc: &'a str, page: &Path, docs: &Path) -> Vec<&'a str> {
    let docs = docs.canonicalize().unwrap();
    let inside = |file: &str| page.parent().unwrap().join(file).canonicalize().is_ok_and(|to| to.starts_with(&docs));
    links(doc).map(|(file, _)| file).filter(|file| !file.is_empty() && !inside(file)).collect()
}

#[test]
fn no_link_leaves_the_site() {
    let (docs, mut pages) = (root().join("docs"), vec![]);
    files(&docs, "md", &mut pages);
    for page in &pages {
        let doc = fs::read_to_string(page).unwrap();
        assert_eq!(leaving(&doc, page, &docs), Vec::<&str>::new(), "{}", page.display());
    }
    let doc = "[a](rules.md) [b](../README.md) [c](../../README.md) [d](#here)";
    assert_eq!(leaving(doc, &docs.join("rules/commands.md"), &docs), ["../../README.md"]);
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

/// The words that `design` says are not used.
fn unused_words(design: &str) -> Vec<&str> {
    let line = design.lines().find_map(|line| line.strip_prefix("Words that are not used: "));
    line.expect("the page on how it works lists the words that are not used").split('"').skip(1).step_by(2).collect()
}

/// Lines of `doc` with one of these words, alone or in the plural.
fn misnamed(doc: &str, unused: &[&str]) -> Vec<String> {
    // Marks of Markdown stand inside a phrase. Anything else, like the start of a link's address, ends it.
    let plain = |line: &str| {
        let unmarked = line.replace(['`', '*', '[', ']'], "").to_lowercase();
        let words = unmarked.replace(|c: char| !c.is_alphanumeric() && !c.is_whitespace(), " . ");
        format!(" {} ", words.split_whitespace().collect::<Vec<_>>().join(" "))
    };
    let has =
        |line: &str| unused.iter().any(|w| [format!(" {w} "), format!(" {w}s ")].iter().any(|w| line.contains(w)));
    let lines = doc.lines().filter(|line| !line.starts_with("Words that are not used: "));
    lines.filter(|line| has(&plain(line))).map(str::to_string).collect()
}

#[test]
fn no_page_uses_a_word_that_is_not_used() {
    let words = read("docs/inside/how-it-works.md");
    let unused = unused_words(&words);
    let mut pages = ["README.md", "task-routine.md", "pulse.example.toml"].map(|name| root().join(name)).to_vec();
    files(&root().join("docs"), "md", &mut pages);
    files(&root().join("skills"), "md", &mut pages);
    for page in &pages {
        let doc = fs::read_to_string(page).unwrap();
        assert_eq!(misnamed(&doc, &unused), Vec::<String>::new(), "{}", page.display());
    }
}

#[test]
fn a_word_that_is_not_used_is_caught() {
    let unused = unused_words("Words that are not used: \"scene\", \"world node\", \"world feature\".");
    assert_eq!(unused, ["scene", "world node", "world feature"]);
    let doc = "Short Scenes.\nA `world node`, here\n[`[world]`](features/world.md)\nobscene scenery\nWords that are not used: \"scene\".";
    assert_eq!(misnamed(doc, &unused), ["Short Scenes.", "A `world node`, here"]);
}

/// What Pulse is made of. Each has a folder in `docs`.
const PARTS: [&str; 4] = ["inputs", "rules", "claude", "world"];

/// The most words on a page in these folders, without a table made from the code, which grows with that.
const LENGTH: [(&str, usize); 5] =
    [("inputs", 900), ("rules", 1100), ("claude", 1600), ("world", 1100), ("inside", 900)];

/// Links from a page to others, so that each can be read by itself.
const MOST_LINKS: usize = 2;

#[test]
fn a_page_is_short_and_stands_by_itself() {
    for (part, most) in LENGTH {
        let mut pages = vec![];
        files(&root().join("docs").join(part), "md", &mut pages);
        assert!(!pages.is_empty(), "{part}");
        for page in &pages {
            let doc = fs::read_to_string(page).unwrap();
            let made = doc
                .split("<!-- made from the code")
                .skip(1)
                .filter_map(|rest| Some(rest.split_once("<!-- end -->")?.0));
            let words =
                doc.split_whitespace().count() - made.map(|table| table.split_whitespace().count()).sum::<usize>();
            assert!(words <= most, "{} has {words} words, and {most} is the most in {part}", page.display());
            let others = links(&doc).filter(|(file, _)| !file.is_empty()).count();
            assert!(others <= MOST_LINKS, "{} sends the reader to {others} other places", page.display());
        }
    }
}

#[test]
fn a_link_that_leads_nowhere_is_caught() {
    let docs = root().join("docs/world");
    let doc =
        "# Here\n[a](#here) [b](screen.md#components) [c](https://x.y/z) [d](gone.md) [e](screen.md#gone) [f](#gone)";
    assert_eq!(broken_links(doc, &docs), ["gone.md#", "screen.md#gone", "#gone"]);
}

#[test]
fn no_page_repeats_the_settings() {
    let mut pages = vec![];
    files(&root().join("docs"), "md", &mut pages);
    for page in &pages {
        let doc = fs::read_to_string(page).unwrap();
        assert!(!doc.contains("| Setting | Default"), "{}: explain it in the config file", page.display());
    }
}

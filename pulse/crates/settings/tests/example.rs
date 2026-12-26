//! `pulse.example.toml` has one rule: `#key = value`, without a space, is a setting at its default. These
//! tests turn all of them on, and look for each setting that `Config` knows.

use pulse_settings::{components, config::Config};
use std::collections::BTreeMap;

const EXAMPLE: &str = include_str!("../../../pulse.example.toml");
/// It has the same rule.
const WORLD: &str = include_str!("../../../world.toml");

/// A setting or a table that is turned off. `# text` is a comment.
fn is_off(line: &str) -> bool {
    line.strip_prefix('#').is_some_and(|rest| !rest.is_empty() && !rest.starts_with(' '))
}

fn all_on(example: &str) -> String {
    let on = |line| if is_off(line) { &line[1..] } else { line };
    example.lines().map(on).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_example_works_as_it_is_and_with_every_setting_on() {
    Config::parse(EXAMPLE).unwrap();
    Config::parse(&all_on(EXAMPLE)).unwrap();
    Config::read(EXAMPLE, Some(WORLD)).unwrap();
    Config::read(EXAMPLE, Some(&all_on(WORLD))).unwrap();
}

#[test]
fn a_mistake_in_a_setting_that_is_off_is_caught() {
    for (wrong, says) in [
        ("#lines = \"8\"", "expected usize"),
        ("#rows = 8", "unknown field `rows`"),
        ("#lines = 8\n#lines = 8", "duplicate key"),
    ] {
        let example = EXAMPLE.replace("#lines = 8", wrong);
        Config::parse(&example).unwrap();
        let why = Config::parse(&all_on(&example)).unwrap_err();
        assert!(why.contains(says), "{wrong}: {why}");
    }
}

fn on(config: &Config) -> Vec<&str> {
    config.features().iter().filter(|feature| feature.table.is_some()).map(|feature| feature.name).collect()
}

#[test]
fn a_demo_drops_every_feature_that_reaches_outside() {
    let owners = Config::parse(&all_on(EXAMPLE)).unwrap();
    assert_eq!(on(&owners).len(), owners.features().len(), "all are on, so that each could be caught");
    // Before you add one here, make sure that it reaches nothing outside and writes no file.
    let made_up = ["chat", "hints", "persona", "cast", "events", "vote", "backstage", "desk"];
    assert_eq!(on(&Config::demo(owners)), made_up);
}

/// Settings that are off with another value than Pulse uses without them, and that are not called an example.
fn not_defaults(example: &str, read: impl Fn(&str) -> Result<String, String>) -> Vec<&str> {
    // The pictures are kept in no order, so they cannot be compared. None of them is a default.
    let lines: Vec<&str> = example.lines().filter(|line| !line.contains("avatar = ")).collect();
    let config = |lines: &[&str]| read(&all_on(&lines.join("\n")));
    let all = config(&lines);
    let (mut found, mut table) = (vec![], "");
    for (n, line) in lines.iter().enumerate() {
        if line.trim_start_matches('#').starts_with('[') {
            table = line;
        } else if is_off(line) && !line.contains("example") && !table.contains("example") {
            let without = [&lines[..n], &lines[n + 1..]].concat();
            if config(&without) != all {
                found.push(*line);
            }
        }
    }
    found
}

#[test]
fn a_setting_that_is_off_shows_its_default_or_is_called_an_example() {
    let pulse = |text: &str| Config::parse(text).map(|config| format!("{config:?}"));
    assert_eq!(not_defaults(EXAMPLE, pulse), Vec::<&str>::new());
    let world = |text: &str| {
        Config::read("[chat]", Some(text)).map(|config| {
            let world = &config.world;
            format!("{:?}{:?}{}{:?}", world.shown(), world.theme, world.viewers_rest_seconds, config.effects())
        })
    };
    assert_eq!(not_defaults(WORLD, world), Vec::<&str>::new());
    assert_eq!(not_defaults(&WORLD.replace("#y = 8", "#y = 9"), world).len(), 1);
    let wrong = EXAMPLE.replace("#lines = 8", "#lines = 7").replace("# example. Without it the model decides", "#");
    let found = not_defaults(&wrong, pulse);
    assert!(found.len() == 2 && found[0].starts_with("#lines = 7") && found[1].starts_with("#effort"), "{found:?}");
}

/// A name that the owner chooses, like the id of a persona.
const ANY: &str = "\"*\"";

/// The places in the file for each setting of each struct.
type Settings = BTreeMap<(String, String), Vec<String>>;

/// What `Config` says about a number in this place.
fn refusal(place: &str) -> String {
    Config::parse(&format!("{place} = 1")).err().unwrap_or_default()
}

/// Adds the settings of a struct that `table` is for. The errors of `Config` name its settings and which
/// of them are tables, so there is no list to keep. Tables of one struct side by side, like the kinds of
/// `[events]`, count as one setting.
fn add_settings(of: &str, table: &str, found: &mut Settings) {
    let at = |name: &str| if table.is_empty() { name.into() } else { format!("{table}.{name}") };
    let why = refusal(&at("nope"));
    let (_, names) = why.split_once("unknown field `nope`").unwrap_or_else(|| panic!("[{table}] says: {why}"));
    for name in names.split('`').skip(1).step_by(2) {
        let place = at(name);
        let (mut inside, mut why) = (place.clone(), refusal(&place));
        if why.ends_with("expected a map") {
            inside = format!("{place}.{ANY}");
            why = refusal(&inside);
        }
        let inner = why.split_once("expected struct ").map(|(_, inner)| inner);
        found.entry((of.into(), inner.unwrap_or(name).into())).or_default().push(place);
        if let Some(inner) = inner {
            add_settings(inner, &inside, found);
        }
    }
}

/// Whether there is something at a path.
fn has(value: &toml::Value, path: &[&str]) -> bool {
    let [name, rest @ ..] = path else { return true };
    let mut inside = value.as_table().into_iter().flatten();
    inside.any(|(key, value)| (key == name || *name == ANY) && has(value, rest))
}

/// Settings that the example has in none of their places.
fn missing(example: &str) -> Vec<String> {
    let example = toml::Value::Table(all_on(example).parse().unwrap());
    let mut settings = Settings::new();
    add_settings("Config", "", &mut settings);
    // Only for a program outside the hub.
    settings.remove(&("Config".into(), "pass".into())).unwrap();
    // The old word for `heard_as`.
    settings.remove(&("Persona".into(), "names".into())).unwrap();
    let is_shown = |place: &String| has(&example, &place.split('.').collect::<Vec<_>>());
    settings.into_values().filter(|places| !places.iter().any(is_shown)).map(|places| places.join(" or ")).collect()
}

#[test]
fn every_setting_is_in_the_example() {
    assert_eq!(missing(EXAMPLE), Vec::<String>::new());
}

/// The errors name every setting of a table, so there is no list to keep.
#[test]
fn every_setting_and_component_is_in_the_world_file() {
    let world = toml::Value::Table(all_on(WORLD).parse().unwrap());
    for table in ["", "components.chat.", "effects.rain."] {
        let why = Config::read("[chat]", Some(&format!("{table}nope = 1"))).unwrap_err();
        let (_, names) = why.split_once("unknown field `nope`").unwrap();
        for name in names.split('`').skip(1).step_by(2) {
            let place = format!("{}{name}", table.replace("rain", ANY).replace("chat", ANY));
            assert!(has(&world, &place.split('.').collect::<Vec<_>>()), "{place}");
        }
    }
    for one in components::all() {
        assert!(has(&world, &["components", &one.name]), "{}", one.name);
    }
}

#[test]
fn a_setting_that_is_not_in_the_example_is_caught() {
    for (line, place) in [
        ("#bind", "bind"),
        ("#[backstage]", "backstage"),
        ("#needs_name", "mic.needs_name"),
        ("#languages", "persona.\"*\".languages"),
        ("#skills", "session.agents.\"*\".skills"),
        (
            "#least = 5",
            "events.follow.least or events.sub.least or events.resub.least or events.gift.least or \
             events.gifts.least or events.raid.least",
        ),
    ] {
        let others: Vec<&str> = EXAMPLE.lines().filter(|other| !other.starts_with(line)).collect();
        assert_eq!(missing(&others.join("\n")), [place]);
    }
}

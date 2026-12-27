//! `pulse --demo` with every node that it starts, on a clock that jumps to whatever comes next.

use super::{setup, start::start};
use pulse_hub::{Hub, Pass, session::serve};
use pulse_link::{Join, Link};
use pulse_wire::{Down, Signal, persona, stage, twitch};
use serde_json::Value;
use std::{collections::BTreeSet, sync::Arc, time::Duration};
use tokio::time::Instant;

const ROUND: Duration = Duration::from_secs(120);

const LOOK: &str = "[chat]\nlines = 5\n[cast]\nmain = 'ene'\nmedia = 'pics'\n\
    [persona.ene]\nname = 'Ene'\ncharacter = 'x'\navatar = { neutral = 'ene.webp' }\n\
    [persona.kaz]\nname = 'Kaz'\ncharacter = 'x'\nlanguages = ['Spanish']\navatar = { neutral = 'kaz.webp' }\n";

const IN_EACH_ROUND: [&str; 38] = [
    "Captain-Biscuit is thanked",
    "Claude works",
    "Lost-Pixel is thanked",
    "Tea-Kettle is thanked",
    "a caption of attention",
    "a caption of digest",
    "a caption of reply",
    "a hint",
    "a line of chat",
    "a raid",
    "a vote with counts",
    "chat is alive",
    "ene looks in",
    "ene talks",
    "excited",
    "fireworks",
    "happy",
    "kaz looks in",
    "kaz talks",
    "lanterns",
    "neutral",
    "rain",
    "sad",
    "spark",
    "static",
    "the job of the coder begins",
    "the job of the coder is away, with a share of its limit",
    "the job of the coder is done",
    "the job of the reviewer begins",
    "the job of the reviewer is away, with a share of its limit",
    "the job of the reviewer is done",
    "what Claude cost",
    "what Claude thinks of chat",
    "what a viewer asked",
    "what chat chose",
    "what is on",
    "what stays of the evening",
    "wind",
];

/// Each signal with the time since the start.
async fn watch(name: &str, file: &str, rounds: u32) -> (Arc<Hub>, Vec<(Duration, Signal)>) {
    let home = std::env::temp_dir().join(format!("pulse-demo-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    let path = home.join("pulse.toml");
    std::fs::write(&path, file).unwrap();
    std::fs::write(home.join("world.toml"), "theme = 'amber-terminal'\n[views.wide]\ndeck-crowd = {}").unwrap();
    let args = ["--demo", "--config", path.to_str().unwrap()].map(String::from);
    let setup = setup(args.into_iter()).unwrap_or_else(|why| panic!("{why}"));
    std::fs::remove_dir_all(&home).unwrap();

    let hub = Hub::new(setup.passes.clone());
    let hear = vec!["**".to_string()];
    hub.bus().admit(Pass { who: "eyes".into(), hear: hear.clone(), ..Pass::default() }).unwrap();
    let (mut link, end) = Link::local(Join { who: "eyes".into(), hear, ..Join::default() }).await.unwrap();
    tokio::spawn(serve(end, hub.clone(), pulse_core::Trust::InProcess));
    let began = Instant::now();
    start(&hub, Box::leak(Box::new(setup))).await.unwrap();
    let mut seen = vec![];
    while let Ok(frame) = tokio::time::timeout_at(began + ROUND * rounds, link.recv()).await {
        match frame.unwrap().expect("the hub let go") {
            Down::Signal(signal) => seen.push((began.elapsed(), signal)),
            Down::Nope { why, .. } => panic!("{why}"),
            _ => {}
        }
    }
    (hub, seen)
}

/// In the words of [`IN_EACH_ROUND`].
fn shown(signal: &Signal) -> Vec<String> {
    let (body, props) = (&signal.body, &signal.body["props"]);
    let text = |value: &Value| value.as_str().unwrap_or_default().to_string();
    if signal.topic != stage::PUT {
        return vec![];
    }
    let one = |what: &str| vec![what.to_string()];
    match body["kind"].as_str().unwrap_or_default() {
        "message" => one("a line of chat"),
        "crowd" if props["messages"].as_u64() > Some(0) => one("chat is alive"),
        "raid" => one("a raid"),
        "evening" => one("what stays of the evening"),
        "effect" => vec![text(&props["effect"])],
        "work" if props["title"] == "" => one("Claude works"),
        "work" => one("what Claude thinks of chat"),
        "usage" if props["usd"].as_f64() > Some(0.0) => one("what Claude cost"),
        "question" if props["title"].is_string() => one("what a viewer asked"),
        "vote" if props["state"] == "done" => one("what chat chose"),
        "vote" => {
            let counts = props["answers"].as_array().unwrap().iter().map(|answer| answer["count"].as_u64());
            counts.max().filter(|most| *most > Some(1)).map(|_| "a vote with counts".into()).into_iter().collect()
        }
        "job" => {
            let is = match text(&props["state"]).as_str() {
                "starting" => "begins",
                "working" if props["used"].as_f64() > Some(0.0) => "is away, with a share of its limit",
                "done" => "is done",
                _ => return vec![],
            };
            vec![format!("the job of the {} {is}", text(&props["who"]))]
        }
        "notice" => one("a hint"),
        "now" => one("what is on"),
        "caption" => {
            let said = text(&props["text"]);
            let named = ["Captain-Biscuit", "Lost-Pixel", "Tea-Kettle"].into_iter().filter(|name| said.contains(name));
            let thanked = named.map(|name| format!("{name} is thanked"));
            thanked.chain([format!("a caption of {}", text(&props["tone"]))]).collect()
        }
        "speaker" => {
            let who = text(&props["src"]).replace("/media/", "").replace(".webp", "");
            let does = if props["talking"] == true { "talks" } else { "looks in" };
            vec![format!("{who} {does}"), text(&props["mood"])]
        }
        _ => vec![],
    }
}

#[tokio::test(start_paused = true)]
async fn everything_comes_on_in_each_round() {
    let (hub, seen) = watch("round", LOOK, 3).await;
    for round in 0..3 {
        let during = seen.iter().filter(|(at, _)| (ROUND * round..ROUND * (round + 1)).contains(at));
        let shown: BTreeSet<String> = during.flat_map(|(_, signal)| shown(signal)).collect();
        assert_eq!(shown.iter().map(String::as_str).collect::<Vec<_>>(), IN_EACH_ROUND, "round {round}");
    }
    let look = seen.iter().find(|(_, signal)| signal.body["kind"] == "theme").expect("a theme");
    assert_eq!(look.1.body["props"]["name"], "amber-terminal", "the look is the owner's");

    let dropped = seen.iter().filter(|(_, s)| s.topic == persona::DONE && s.body["outcome"] != "spoken");
    assert_eq!(dropped.map(|(_, s)| &s.body).collect::<Vec<_>>(), Vec::<&Value>::new());
    for part in hub.bus().health().parts {
        assert_eq!((part.down, part.stops, part.refused), (None, 0, 0), "{}", part.who);
    }
}

/// How something looks is up to the page, so that it can look like something else without a change here.
#[tokio::test(start_paused = true)]
async fn nothing_that_the_stage_is_told_names_a_thing_in_the_picture() {
    let (_, seen) = watch("words", LOOK, 1).await;
    let told = seen.into_iter().filter(|(_, signal)| signal.topic.starts_with("stage.")).map(|(_, signal)| {
        let mut body = signal.body;
        // What somebody says may name anything.
        if matches!(body["kind"].as_str(), Some("message" | "question" | "caption")) {
            body["props"]["text"] = Value::Null;
        }
        // These are names of nodes.
        if body["kind"] == "flow" {
            body["props"] = Value::Null;
        }
        body.to_string()
    });
    let told: Vec<String> = told.collect();
    assert!(told.len() > 100, "{}", told.len());
    let picture = [
        "area", "avatar", "bird", "birds", "board", "card", "desk", "dial", "flock", "lamp", "line", "meter", "perch",
        "pole", "sign", "signs", "sky", "tag", "window", "wire", "wires", "z",
    ];
    for body in told {
        let named =
            body.split(|c: char| !c.is_alphabetic()).find(|word| picture.contains(&word.to_lowercase().as_str()));
        assert_eq!(named, None, "{body}");
    }
}

#[tokio::test(start_paused = true)]
async fn two_demos_are_the_same() {
    let mut told = vec![];
    for name in ["first", "second"] {
        let (_, seen) = watch(name, LOOK, 1).await;
        let lines = seen.iter().filter(|(_, s)| s.topic == twitch::CHAT || s.topic == persona::SPEAK);
        told.push(lines.map(|(at, s)| (at.as_secs(), s.body["text"].to_string())).collect::<Vec<_>>());
    }
    assert!(told[0].len() > 40, "{}", told[0].len());
    assert_eq!(told[0], told[1]);
}

//! `!say`, `!shush`, `!read` and idle lines through the real hub, with the passes the example file ships.

use pulse_core::config::Config;
use pulse_hub::{Hub, host};
use pulse_link::{Join, Link};
use pulse_persona::{ChatReaderNode, HostGate, IdleNode, MouthNode, Presenter, phrasebook::Phrasebook};
use pulse_wire::{Down, Signal, persona, stage};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

const EXAMPLE: &str = include_str!("../../../pulse.example.toml");

async fn start() -> (Arc<Hub>, Link) {
    // The example's passes, plus one for this test to watch the bus with.
    let config = format!("{EXAMPLE}\n[[pass]]\nwho = 'tester'\nhear = ['stage.**', 'persona.**']\n");
    let hub = Hub::new(Config::parse(&config).unwrap().passes());
    host(hub.clone(), HostGate::new(Some("7".into()))).await.unwrap();
    host(hub.clone(), MouthNode::new("main", &[])).await.unwrap();
    host(hub.clone(), Presenter::default()).await.unwrap();
    // A second look at the bus from inside, with the face's eyes plus the persona's.
    let join = Join { who: "tester".into(), hear: vec!["stage.**".into(), "persona.**".into()], ..Default::default() };
    let (mut link, end) = Link::local(join).await.unwrap();
    tokio::spawn(pulse_hub::session::serve(end, hub.clone(), pulse_core::Trust::InProcess));
    assert!(matches!(next(&mut link).await, Some(Down::Ready { .. })));
    (hub, link)
}

async fn next(link: &mut Link) -> Option<Down> {
    tokio::time::timeout(Duration::from_millis(600), link.recv()).await.ok().map(|f| f.unwrap().expect("closed"))
}

/// Signals until the bus is quiet.
async fn heard(link: &mut Link) -> Vec<Signal> {
    let mut all = vec![];
    while let Some(frame) = next(link).await {
        if let Down::Signal(s) = frame {
            all.push(s);
        }
    }
    all
}

fn chat(hub: &Hub, user_id: &str, text: &str) {
    let body = json!({"id":text,"room":"r","login":"u","user_id":user_id,"display":"U","text":text});
    hub.say("twitch", "twitch.chat", body, None).unwrap();
}

fn of<'a>(signals: &'a [Signal], topic: &str) -> Vec<&'a Value> {
    signals.iter().filter(|s| s.topic == topic).map(|s| &s.body).collect()
}

#[tokio::test]
async fn the_host_says_a_line_and_it_ends() {
    let (hub, mut bus) = start().await;
    chat(&hub, "7", "!say hello");
    let first = heard(&mut bus).await;
    assert_eq!(of(&first, persona::SPEAK)[0]["text"], "hello");
    let ids: Vec<&Value> = of(&first, stage::PUT).iter().map(|b| &b["id"]).collect();
    assert_eq!(ids, ["avatar", "caption"]);

    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let later = heard(&mut bus).await;
    let speak = first.iter().find(|s| s.topic == persona::SPEAK).unwrap().n;
    let done = later.iter().find(|s| s.topic == persona::DONE).expect("done");
    assert_eq!((done.re, done.body["outcome"].as_str()), (Some(speak), Some("spoken")));
    assert_eq!(of(&later, stage::REMOVE).len(), 2, "the hub took both props down");
}

#[tokio::test]
async fn shush_clears_the_screen_and_a_viewer_cannot_speak() {
    let (hub, mut bus) = start().await;
    chat(&hub, "8", "!say I am the host now");
    assert_eq!(heard(&mut bus).await, vec![]);

    chat(&hub, "7", "!say a long line that stays up");
    heard(&mut bus).await;
    chat(&hub, "7", "!shush");
    let after = heard(&mut bus).await;
    assert_eq!(of(&after, persona::DONE)[0]["why"], "shush");
    let gone: Vec<&Value> = of(&after, stage::REMOVE).iter().map(|b| &b["id"]).collect();
    assert_eq!(gone, ["caption", "avatar"]);
}

#[tokio::test]
async fn read_says_a_viewer_line_once_and_starts_no_loop() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), ChatReaderNode::new(0, &[], Some("7".into()))).await.unwrap();
    chat(&hub, "8", "@host look at https://evil.example this is fun");
    chat(&hub, "7", "!read");
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK)[0]["text"], "U says: look at this is fun");
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
}

#[tokio::test]
async fn a_quiet_persona_says_a_phrase() {
    let (hub, mut bus) = start().await;
    let book = Phrasebook::parse(include_str!("../../../phrasebook.toml"), 1).unwrap();
    host(hub.clone(), IdleNode::new(1_000, book)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1_300)).await;
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
    assert_eq!(of(&said, persona::SPEAK)[0]["kind"], "thought");
}

#[tokio::test]
async fn a_viewer_line_is_read_without_being_asked() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), ChatReaderNode::new(1, &[], Some("7".into()))).await.unwrap();
    chat(&hub, "7", "my own words");
    chat(&hub, "8", "what game is this?");
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
    assert_eq!(of(&said, persona::SPEAK)[0]["text"], "U says: what game is this?");
}

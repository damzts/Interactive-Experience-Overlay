//! A viewer's question at her desk, from chat to the closed window, through the real hub and the
//! passes the nodes bring. Only the API is a mock.

use anthropic::transport::mock::MockHttpClient;
use pulse_agents::{ResponderNode, budget::Budget};
use pulse_hub::{Hub, Pass, Passes, host::host};
use pulse_link::{Join, Link};
use pulse_persona::MouthNode;
use pulse_settings::{
    cast::{Cast, Persona, Shared},
    config::Responder,
};
use pulse_wire::{Down, Signal};
use pulse_world::DeskNode;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

fn answers(api: &MockHttpClient, text: &str) {
    let events = [
        json!({"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-opus-5-6",
            "stop_reason":null,"stop_sequence":null,"content":[],"usage":{"input_tokens":300,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":json!({"reply":text}).to_string()}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"input_tokens":300,"output_tokens":50}}),
        json!({"type":"message_stop"}),
    ];
    api.push_events(events.iter().map(|e| (e["type"].as_str().unwrap(), e)));
}

/// A hub with a desk, and a tester who hears it.
async fn desk(api: &MockHttpClient, name: &str) -> (Arc<Hub>, Link) {
    let hub = Hub::new(Passes::default());
    host(hub.clone(), || Ok(DeskNode::default())).await.unwrap();
    host(hub.clone(), || Ok(MouthNode::new("main", &[]))).await.unwrap();
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&home);
    let budget = Budget::open(0.5, &home, "test");
    let cast = Cast::new(Shared::default(), vec![Persona::new("ene", "Ene", "a tease.")]).unwrap();
    let client = api.client();
    let build =
        move || Ok(ResponderNode::new(Responder::default(), &cast, Some(client.clone()), budget.clone()).at_desk(true));
    host(hub.clone(), build).await.unwrap();
    let hear = vec!["stage.**".to_string(), "persona.**".to_string()];
    hub.bus().admit(Pass { who: "tester".into(), hear: hear.clone(), ..Default::default() }).unwrap();
    let (link, end) = Link::local(Join { who: "tester".into(), hear, ..Default::default() }).await.unwrap();
    tokio::spawn(pulse_hub::session::serve(end, hub.clone(), pulse_core::Trust::InProcess));
    (hub, link)
}

fn ask(hub: &Hub) {
    let body = json!({"id":"m","room":"r","login":"v","user_id":"1","display":"Vee","text":"ene do ducks dream?"});
    hub.say("twitch", "twitch.chat", body, None).unwrap();
}

/// The mouth tells on the stage whether anybody talks, whenever it gets to it. That is no window.
fn is_of_the_mouth(signal: &Signal) -> bool {
    signal.topic == "stage.put" && signal.body["kind"] == "voice"
}

/// What is heard until the window is gone.
async fn until_closed(link: &mut Link) -> Vec<(String, Value)> {
    let mut seen = vec![];
    while seen.last().is_none_or(|(topic, _)| topic != "stage.remove") {
        let frame = tokio::time::timeout(Duration::from_secs(10), link.recv()).await.expect("the window closes");
        if let Down::Signal(s) = frame.unwrap().expect("open")
            && !is_of_the_mouth(&s)
        {
            seen.push((s.topic, s.body));
        }
    }
    seen
}

#[tokio::test]
async fn the_window_is_open_from_the_question_to_the_end_of_the_line() {
    let api = MockHttpClient::new();
    answers(&api, "Yes.");
    let (hub, mut link) = desk(&api, "desk-line").await;
    ask(&hub);
    let seen = until_closed(&mut link).await;
    let at = |topic: &str| seen.iter().position(|(t, _)| t == topic).unwrap_or_else(|| panic!("no {topic}: {seen:?}"));
    let (_, put) = &seen[at("stage.put")];
    assert_eq!(put["kind"], "question");
    assert_eq!((&put["props"]["title"], &put["props"]["about"]), (&json!("Vee asked"), &json!("m")));
    assert_eq!(put["props"]["text"], "ene do ducks dream?");
    assert!(at("stage.put") < at("persona.speak") && at("persona.speak") < at("persona.done"), "{seen:?}");
    assert_eq!(seen.last().unwrap().1["id"], put["id"]);
}

#[tokio::test]
async fn a_failed_answer_closes_the_window() {
    let api = MockHttpClient::new();
    answers(&api, "");
    let (hub, mut link) = desk(&api, "desk-failed").await;
    ask(&hub);
    let seen = until_closed(&mut link).await;
    assert!(seen.iter().all(|(topic, _)| topic.starts_with("stage.")), "{seen:?}");
}

#[tokio::test]
async fn a_removed_question_leaves_at_once() {
    let api = MockHttpClient::new();
    answers(&api, "Yes.");
    let (hub, mut link) = desk(&api, "desk-removed").await;
    ask(&hub);
    hub.say("twitch", "twitch.removed", json!({"kind":"message","id":"m"}), None).unwrap();
    // Here the desk mostly hears of the removal first, and the window must close all the same.
    let seen = until_closed(&mut link).await;
    assert!(seen.iter().all(|(topic, _)| topic.starts_with("stage.")), "{seen:?}");

    // And when the window was open already, nobody reads it while it closes.
    answers(&api, "Yes.");
    let body = json!({"id":"m2","room":"r","login":"w","user_id":"2","display":"Wes","text":"ene hi"});
    drop((hub, link));
    let (hub, mut link) = desk(&api, "desk-removed-later").await;
    hub.say("twitch", "twitch.chat", body, None).unwrap();
    let mut open = false;
    while !open {
        let frame = tokio::time::timeout(Duration::from_secs(10), link.recv()).await.expect("a window opens");
        open =
            matches!(frame.unwrap().expect("open"), Down::Signal(s) if s.topic == "stage.put" && !is_of_the_mouth(&s));
    }
    hub.say("twitch", "twitch.removed", json!({"kind":"message","id":"m2"}), None).unwrap();
    let seen = until_closed(&mut link).await;
    let last_put = seen.iter().rfind(|(topic, _)| topic == "stage.put").expect("it is blanked");
    assert_eq!(last_put.1["props"]["text"], "", "{seen:?}");
}

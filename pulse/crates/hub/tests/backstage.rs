//! A reply that Claude makes, from the question to the cards, through the real hub and the
//! passes the nodes bring. Only the API is a mock.

use anthropic::transport::mock::MockHttpClient;
use pulse_agents::{ResponderNode, budget::Budget};
use pulse_core::{
    cast::{Cast, Persona, Shared},
    config::Responder,
};
use pulse_hub::{Hub, Pass, Passes, host::host, minds::backstage::Backstage};
use pulse_link::{Join, Link};
use pulse_wire::Down;
use serde_json::{Value, json};
use std::time::Duration;

fn thinks_then_answers(api: &MockHttpClient) {
    let usage = json!({"input_tokens":300,"output_tokens":50,"output_tokens_details":{"thinking_tokens":30}});
    let events = [
        json!({"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-opus-5-6",
            "stop_reason":null,"stop_sequence":null,"content":[],"usage":{"input_tokens":300,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"{\"reply\":\"Hi!\"}"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":usage}),
        json!({"type":"message_stop"}),
    ];
    api.push_events(events.iter().map(|e| (e["type"].as_str().unwrap(), e)));
}

#[tokio::test]
async fn a_reply_puts_up_its_card_and_leaves_what_it_used() {
    let api = MockHttpClient::new();
    thinks_then_answers(&api);
    let hub = Hub::new(Passes::default());
    host(hub.clone(), || Ok(Backstage::default())).await.unwrap();
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("backstage");
    let _ = std::fs::remove_dir_all(&home);
    let budget = Budget::open(0.5, &home, "test");
    let cast = Cast::new(Shared::default(), vec![Persona::new("ene", "Ene", "a tease.")]).unwrap();
    let build =
        move || Ok(ResponderNode::new(Responder::default(), &cast, Some(api.client()), budget.clone()).watched(true));
    host(hub.clone(), build).await.unwrap();
    let hear = vec!["stage.**".to_string(), "persona.**".to_string()];
    hub.bus().admit(Pass { who: "tester".into(), hear: hear.clone(), ..Default::default() }).unwrap();
    let (mut link, end) = Link::local(Join { who: "tester".into(), hear, ..Default::default() }).await.unwrap();
    tokio::spawn(pulse_hub::session::serve(end, hub.clone(), pulse_core::Trust::InProcess));

    let body = json!({"id":"m","room":"r","login":"v","user_id":"1","display":"Vee","text":"ene hello"});
    hub.say("twitch", "twitch.chat", body, None).unwrap();
    let mut seen: Vec<(String, Value)> = vec![];
    while let Ok(frame) = tokio::time::timeout(Duration::from_millis(600), link.recv()).await {
        if let Down::Signal(s) = frame.unwrap().expect("open") {
            seen.push((s.topic, s.body));
        }
    }
    let cards: Vec<(&str, &str)> = seen
        .iter()
        .filter(|(topic, _)| topic.starts_with("stage."))
        .map(|(topic, body)| (topic.as_str(), body["id"].as_str().unwrap()))
        .collect();
    let (put, remove) = ("stage.put", "stage.remove");
    let begins = [(put, "lamp-reply"), (put, "thinking-reply")];
    assert_eq!(cards, [&begins[..], &[(remove, "lamp-reply"), (remove, "thinking-reply"), (put, "usage")]].concat());
    let usage = &seen.iter().find(|(_, body)| body["id"] == "usage").unwrap().1["props"]["text"];
    assert_eq!(usage, "1 call · 350 tokens (30 thinking) · under $0.01");
    assert!(seen.iter().any(|(_, body)| body["text"] == "Vee, Hi!"), "{seen:?}");
}

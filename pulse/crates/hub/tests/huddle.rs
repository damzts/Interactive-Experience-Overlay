//! A huddle from the end of a job to its last word, through the real hub, the real mouth and the
//! passes the nodes bring. Only the API is a mock.

use anthropic::transport::mock::MockHttpClient;
use pulse_agents::{HuddleNode, Known, Past, budget::Budget};
use pulse_hub::{Hub, Pass, Passes, host::host};
use pulse_link::{Join, Link};
use pulse_persona::MouthNode;
use pulse_settings::{
    cast::{Cast, Persona, Shared},
    config::Huddle,
};
use pulse_wire::Down;
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn a_job_that_ends_is_talked_over_and_the_idea_is_remembered() {
    let api = MockHttpClient::new();
    let line = |who: &str, text: &str| json!({"who": who, "text": text, "mood": "neutral"});
    let script = json!({
        "from": [1],
        "talk": [line("Ene", "Chat asked for slower text."), line("Kaz", "Maybe it is gone too soon.")],
        "upshot": {"kind": "idea", "who": "Ene", "text": "Keep a caption until the next.", "mood": "happy"},
    });
    api.push_json(
        200,
        json!({"id":"msg_1","type":"message","role":"assistant","model":"claude-sonnet-5-6","stop_reason":"end_turn",
            "stop_sequence":null,"content":[{"type":"text","text":script.to_string()}],
            "usage":{"input_tokens":300,"output_tokens":50}})
        .to_string(),
    );
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("huddle");
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("cache/memory")).unwrap();
    std::fs::write(home.join("cache/memory/2026-12-22.md"), "20:31 [chat] Several people asked for slower text.\n")
        .unwrap();
    let past = Past::open(&home, &[]).at("2026-12-22 21:45");

    let hub = Hub::new(Passes::default());
    host(hub.clone(), || Ok(MouthNode::new("main", &[]))).await.unwrap();
    let cast = vec![Persona::new("ene", "Ene", "a tease."), Persona::new("kaz", "Kaz", "a robot.")];
    let cast = Cast::new(Shared { main: Some("ene".into()), ..Shared::default() }, cast).unwrap();
    let (client, budget, known) = (api.client(), Budget::open(0.5, &home, "test"), Known::new(Some(past.clone())));
    let build = move || {
        let node = HuddleNode::new(Huddle::default(), &cast, Some(client.clone()), budget.clone());
        Ok(node.knowing(known.clone()))
    };
    host(hub.clone(), build).await.unwrap();
    let hear = vec!["persona.speak".to_string()];
    hub.bus().admit(Pass { who: "tester".into(), hear: hear.clone(), ..Default::default() }).unwrap();
    let (mut link, end) = Link::local(Join { who: "tester".into(), hear, ..Default::default() }).await.unwrap();
    tokio::spawn(pulse_hub::session::serve(end, hub.clone(), pulse_core::Trust::InProcess));

    hub.say("task-runner", "task.done", json!({"id": "1"}), None).unwrap();
    let mut said = vec![];
    while said.len() < 3 {
        let frame = tokio::time::timeout(Duration::from_secs(15), link.recv()).await.expect("they go on");
        if let Down::Signal(s) = frame.unwrap().expect("open") {
            said.push(format!("{}: {}", s.body["persona"].as_str().unwrap(), s.body["text"].as_str().unwrap()));
        }
    }
    let idea = "Idea: Keep a caption until the next.";
    let talk = ["ene: Chat asked for slower text.", "kaz: Maybe it is gone too soon.", &format!("ene: {idea}")];
    assert_eq!(said, talk);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(past.block().contains(&format!("[idea] {idea}")), "{}", past.block());
}

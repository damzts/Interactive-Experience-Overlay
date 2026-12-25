use pulse_hub::{Hub, gate, host};
use pulse_link::{Join, Link};
use pulse_settings::config::Config;
use pulse_wire::{Code, Down};
use pulse_world::ChatWall;
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

const PASSES: &str = r#"
pass = [
  { who = "world", key = "f", role = "world", say = ["viewer.**"], hear = ["stage.**"] },
  { who = "twitch", key = "t", say = ["twitch.**"] },
  { who = "agent", key = "a", say = ["stage.**"], hear = ["viewer.**", "twitch.**"] },
]
"#;

fn pat(p: &[&str]) -> Vec<String> {
    p.iter().map(|s| s.to_string()).collect()
}

async fn serve(passes: &str) -> (Arc<Hub>, String) {
    let hub = Hub::new(Config::parse(passes).unwrap().passes());
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", l.local_addr().unwrap());
    let app = gate::router(hub.clone());
    tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
    (hub, url)
}

async fn node(url: &str, who: &str, key: &str, hear: &[&str], stage: bool) -> Link {
    let mut l = Link::join(url, Join { who: who.into(), key: Some(key.into()), hear: pat(hear), stage, resume: None })
        .await
        .unwrap();
    assert!(matches!(next(&mut l).await, Down::Ready { .. }));
    l
}

async fn next(l: &mut Link) -> Down {
    tokio::time::timeout(Duration::from_secs(2), l.recv()).await.expect("timeout").unwrap().expect("closed")
}

async fn next_signal(l: &mut Link) -> pulse_wire::Signal {
    match next(l).await {
        Down::Signal(s) => s,
        other => panic!("expected signal, got {other:?}"),
    }
}

#[tokio::test]
async fn agent_draws_viewer_clicks_agent_answers() {
    let (_hub, url) = serve(PASSES).await;
    let mut world = node(&url, "world", "f", &["stage.**"], false).await;
    let mut agent = node(&url, "agent", "a", &["viewer.**"], false).await;

    agent.say("stage.put", json!({"id":"hi","kind":"text","props":{"text":"hello"}})).await.unwrap();
    let put = next_signal(&mut world).await;
    assert_eq!((put.topic.as_str(), put.from.as_str()), ("stage.put", "agent"));

    world.say("viewer.click", json!({"id":"hi"})).await.unwrap();
    let click = next_signal(&mut agent).await;
    assert_eq!(click.from, "world");

    // Answer the click; the hub links the reply and acks it.
    agent.reply("stage.put", json!({"id":"hi","kind":"text","props":{"text":"thanks"}}), click.n, "r1").await.unwrap();
    let reply = next_signal(&mut world).await;
    assert_eq!(reply.re, Some(click.n));
    assert_eq!((reply.depth, reply.root), (1, click.root));
    assert!(matches!(next(&mut agent).await, Down::Ack { tag, .. } if tag == "r1"));
}

#[tokio::test]
async fn pass_is_enforced_both_ways() {
    let (_hub, url) = serve(PASSES).await;
    let mut world = node(&url, "world", "f", &["stage.**", "twitch.**"], false).await;

    // World asked to hear twitch.** but its pass doesn't allow it: the ask is dropped.
    let mut tw = node(&url, "twitch", "t", &[], false).await;
    tw.say("twitch.chat", json!({})).await.unwrap();
    world.reply("stage.clear", json!({}), 1, "x").await.unwrap();
    match next(&mut world).await {
        Down::Nope { tag, code, .. } => assert_eq!((tag.as_deref(), code), (Some("x"), Code::Denied)),
        other => panic!("{other:?}"),
    }

    let mut bad =
        Link::join(&url, Join { who: "world".into(), key: Some("wrong".into()), ..Default::default() }).await.unwrap();
    assert!(matches!(next(&mut bad).await, Down::Nope { code: Code::Denied, .. }));
}

#[tokio::test]
async fn late_page_gets_stage_without_replaying_removed_props() {
    let (hub, url) = serve(PASSES).await;
    hub.say("agent", "stage.put", json!({"id":"a","kind":"text"}), None).unwrap();
    hub.say("agent", "stage.put", json!({"id":"b","kind":"text"}), None).unwrap();
    hub.say("agent", "stage.remove", json!({"id":"a"}), None).unwrap();

    let mut l = Link::join(
        &url,
        Join { who: "world".into(), key: Some("f".into()), hear: pat(&["stage.**"]), resume: None, stage: true },
    )
    .await
    .unwrap();
    assert!(matches!(next(&mut l).await, Down::Ready { n: 3, .. }));
    let Down::Stage { n, props } = next(&mut l).await else { panic!() };
    assert_eq!(n, 3);
    assert_eq!(props.as_array().unwrap().len(), 1);
    assert_eq!(props[0]["id"], "b");
}

#[tokio::test]
async fn resume_replays_missed_signals() {
    let (hub, url) = serve(PASSES).await;
    for i in 0..3 {
        hub.say("agent", "stage.put", json!({"id":format!("e{i}"),"kind":"text"}), None).unwrap();
    }
    let mut l = Link::join(
        &url,
        Join { who: "world".into(), key: Some("f".into()), hear: pat(&["stage.**"]), resume: None, stage: false },
    )
    .await
    .unwrap();
    let Down::Ready { epoch, .. } = next(&mut l).await else { panic!("not ready") };
    let resume = Some(pulse_link::Resume { epoch, n: 1 });
    let mut l = Link::join(
        &url,
        Join { who: "world#2".into(), key: Some("f".into()), hear: pat(&["stage.**"]), resume, stage: false },
    )
    .await
    .unwrap();
    assert!(matches!(next(&mut l).await, Down::Ready { .. }));
    assert_eq!(next_signal(&mut l).await.n, 2);
    assert_eq!(next_signal(&mut l).await.n, 3);
}

#[tokio::test]
async fn twitch_chat_becomes_a_prop_and_the_hub_expires_props() {
    let (hub, url) = serve(PASSES).await;
    host(hub.clone(), || Ok(ChatWall::default())).await.unwrap();
    let mut world = node(&url, "world", "f", &["stage.**"], false).await;

    hub.say(
        "twitch",
        "twitch.chat",
        json!({"id":"1","room":"r","login":"u","user_id":"1","display":"U","text":"hi"}),
        None,
    )
    .unwrap();
    let put = next_signal(&mut world).await;
    assert_eq!(put.topic, "stage.put");
    assert_eq!(put.from, "chat-wall");
    assert_eq!(put.re, None, "the wall draws on a timer, which starts a new cause");
    assert_eq!((&put.body["props"]["name"], &put.body["props"]["text"]), (&json!("U"), &json!("hi")));
    let id: Value = put.body["id"].clone();

    // ttl is 8s in ChatWall; shorten the wait by putting our own short-lived prop.
    hub.say("agent", "stage.put", json!({"id":"blink","kind":"text","ttl_ms":40}), None).unwrap();
    assert_eq!(next_signal(&mut world).await.body["id"], "blink");
    let gone = next_signal(&mut world).await;
    assert_eq!((gone.topic.as_str(), gone.from.as_str()), ("stage.remove", "hub"));
    assert_eq!(gone.body["id"], "blink");
    assert_ne!(gone.body["id"], id);
}

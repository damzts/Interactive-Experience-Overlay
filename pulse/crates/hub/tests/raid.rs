//! A raid: chat far above the usual rate, from Twitch's side of the socket to the stage.

use futures_util::{SinkExt, StreamExt};
use pulse_agents::{DigestNode, ResponderNode, budget::Budget};
use pulse_core::Limits;
use pulse_hub::{Hub, Pass, Passes, gate, host::host};
use pulse_link::{Join, Link, Node};
use pulse_persona::{ChatReaderNode, HostGate, MouthNode};
use pulse_settings::config::Config;
use pulse_twitch::{Reader, TwitchNode};
use pulse_wire::{Down, Signal, stage, twitch};
use pulse_world::{ChatWall, CrowdNode, WorldKeeper};
use std::{collections::BTreeMap, time::Duration};
use tokio::{
    net::TcpListener,
    time::{Instant, sleep_until, timeout},
};
use tokio_tungstenite::{accept_async, tungstenite::Message};

const PER_SECOND: u64 = 100;
const SECONDS: u64 = 3;
const MESSAGES: u64 = PER_SECOND * SECONDS;
/// What the wall has room for.
const LINES: usize = 8;

fn text(i: u64) -> String {
    format!("ene raid {i}")
}

/// A Twitch that confirms the join, then sends the raid and stays connected.
async fn fake_twitch() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(stream).await.unwrap();
        let mut nick = String::new();
        while let Some(Ok(Message::Text(line))) = ws.next().await {
            if let Some(n) = line.strip_prefix("NICK ") {
                nick = n.into();
            }
            if let Some(room) = line.strip_prefix("JOIN ") {
                ws.send(Message::text(format!(":{nick}!{nick}@x JOIN {room}\r\n"))).await.unwrap();
                break;
            }
        }
        let start = Instant::now();
        for i in 0..MESSAGES {
            sleep_until(start + Duration::from_millis(i * 1_000 / PER_SECOND)).await;
            let line = format!("@id=m{i};user-id={i};display-name=V :v!v@x PRIVMSG #chan :{}\r\n", text(i));
            ws.send(Message::text(line)).await.unwrap();
        }
        while ws.next().await.is_some() {}
    });
    url
}

/// The whole hub, with every node that hears chat.
async fn hub() -> (std::sync::Arc<Hub>, String) {
    let hub = Hub::new(Passes::default());
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    let app = gate::router(hub.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    // The key only satisfies the config. The nodes get no client, so no model is called.
    let config = "claude = { api_key = 'none' }\npersona = { ene = { name = 'Ene', character = 'a tease' } }\ndigest = {}\nresponder = {}";
    let config = Config::parse(config).unwrap();
    let cast = config.cast().unwrap().unwrap();
    let (digest, responder) = (config.digest.unwrap(), config.responder.unwrap());
    let home = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("raid");
    host(hub.clone(), move || Ok(ChatWall::default())).await.unwrap();
    host(hub.clone(), || Ok(WorldKeeper::new(vec![]))).await.unwrap();
    host(hub.clone(), || Ok(CrowdNode::default())).await.unwrap();
    host(hub.clone(), move || Ok(MouthNode::new("main", &[]))).await.unwrap();
    let reads = cast.clone();
    host(hub.clone(), move || Ok(ChatReaderNode::new(20_000, &reads, None))).await.unwrap();
    let budget = Budget::open(0.0, &home, "raid");
    let spent = budget.clone();
    let (chatters, gate) = (cast.clone(), cast.clone());
    host(hub.clone(), move || Ok(DigestNode::new(digest.clone(), &chatters, None, spent.clone()))).await.unwrap();
    host(hub.clone(), move || Ok(ResponderNode::new(responder.clone(), &cast, None, budget.clone()))).await.unwrap();
    host(hub.clone(), move || Ok(HostGate::new(None, gate.clone(), false))).await.unwrap();
    (hub, url)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_raid_reaches_every_listener_and_the_newest_message_ends_on_stage() {
    let (hub, url) = hub().await;
    let pass = |who: &str, hear: &[&str]| Pass {
        who: who.into(),
        key: Some("k".to_string().into()),
        hear: hear.iter().map(|t| t.to_string()).collect(),
        ..Default::default()
    };
    hub.bus().admit(pass("tail", &["**"])).unwrap();
    let join = Join { who: "tail".into(), key: Some("k".into()), hear: vec!["**".into()], ..Default::default() };
    let mut tail = Link::join(&url, join).await.unwrap();
    assert!(matches!(tail.recv().await.unwrap(), Some(Down::Ready { .. })));
    let joined = hub.bus().health().nodes.len();

    let irc_url = fake_twitch().await;
    let twitch = pulse_twitch::Config {
        channel: "chan".into(),
        irc_url,
        ignored: Default::default(),
        follows: None,
        timing: Default::default(),
    };
    let reader = Reader::new(twitch);
    host(hub.clone(), move || Ok(TwitchNode::start(reader.clone()))).await.unwrap();

    let (mut heard, mut drawn, mut most) = (vec![], 0, 0);
    let mut wall: BTreeMap<String, String> = BTreeMap::new();
    let mut said: BTreeMap<String, u64> = BTreeMap::new();
    let newest = text(MESSAGES - 1);
    let end = Instant::now() + Duration::from_millis(SECONDS * 1_000 + 1_000);
    while !(heard.len() as u64 == MESSAGES && wall.values().any(|t| *t == newest)) {
        let Ok(frame) = timeout(end.saturating_duration_since(Instant::now()), tail.recv()).await else { break };
        let Some(Down::Signal(Signal { topic, from, body, .. })) = frame.unwrap() else {
            panic!("the tail was closed")
        };
        *said.entry(from.clone()).or_default() += 1;
        let id = body["id"].as_str().unwrap_or_default().to_string();
        if topic == twitch::CHAT {
            heard.push(id);
        } else if topic == stage::PUT && from == "chat-wall" {
            wall.insert(id, body["props"]["text"].as_str().unwrap().into());
            drawn += 1;
        } else if topic == stage::REMOVE {
            wall.remove(&id);
        }
        most = most.max(wall.len());
    }
    println!("sent {MESSAGES}, delivered {}, drawn {drawn}, most on stage {most}, said {said:?}", heard.len());

    let sent: Vec<String> = (0..MESSAGES).map(|i| format!("m{i}")).collect();
    assert!(heard == sent, "{} of {MESSAGES} messages were delivered", heard.len());
    assert!(wall.values().any(|t| *t == newest), "the newest message is not on stage: {wall:?}");
    assert!(most <= LINES, "{most} lines were on the wall at once");
    assert_eq!(hub.bus().health().nodes.len(), joined + 1, "a node fell behind and was closed");
    // A node at its rate for the whole raid has been refused.
    let rate = u64::from(Limits::default().rate.0) * SECONDS;
    said.remove(TwitchNode::WHO);
    assert!(said.values().all(|n| *n < rate), "a node said more than its rate allows: {said:?}");
}

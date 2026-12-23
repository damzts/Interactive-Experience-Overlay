//! Kill either side and chat resumes without restarting the node. Events reach her mouth.

use futures_util::{SinkExt, StreamExt};
use pulse_core::{
    cast::{Cast, Persona, Shared},
    config::{Config as HubConfig, Events},
};
use pulse_hub::{Hub, Pass, gate, host};
use pulse_link::{Join, Link};
use pulse_persona::{MouthNode, ThanksNode, phrasebook::Phrasebook};
use pulse_twitch::{Config, Timing, run};
use pulse_wire::Down;
use std::time::Duration;
use tokio::{net::TcpListener, sync::mpsc, time::timeout};
use tokio_tungstenite::{accept_async, tungstenite::Message};

const PASSES: &str =
    "pass = [{ who = 'twitch', key = 't', say = ['twitch.**'] }, { who = 'tail', key = 'x', hear = ['twitch.**'] }]";

/// What the test tells the fake Twitch to do on its current connection.
enum Irc {
    Say(&'static str),
    /// A whole line, as it is.
    Line(String),
    Drop,
    Restarting,
    /// Stops answering, and keeps the connection open.
    Hang,
}

/// A Twitch that confirms joins and answers a `PING`. Reports each join on `joins`.
async fn fake_twitch() -> (String, mpsc::Sender<Irc>, mpsc::Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (orders, mut taken) = mpsc::channel(16);
    let (joined, joins) = mpsc::channel(16);
    tokio::spawn(async move {
        let mut hanging = vec![];
        loop {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = accept_async(stream).await.unwrap();
            let mut nick = String::new();
            loop {
                let Some(Ok(Message::Text(line))) = ws.next().await else { break };
                if let Some(n) = line.strip_prefix("NICK ") {
                    nick = n.into();
                }
                if let Some(room) = line.strip_prefix("JOIN ") {
                    ws.send(Message::text(format!(":{nick}!{nick}@x JOIN {room}\r\n"))).await.unwrap();
                    joined.send(()).await.unwrap();
                    break;
                }
            }
            loop {
                let order = tokio::select! {
                    order = taken.recv() => match order { Some(order) => order, None => return },
                    heard = ws.next() => match heard {
                        Some(Ok(Message::Text(line))) if line.starts_with("PING ") => {
                            ws.send(Message::text(":tmi.twitch.tv PONG tmi.twitch.tv :pulse\r\n")).await.unwrap();
                            continue;
                        }
                        Some(Ok(_)) => continue,
                        _ => break,
                    },
                };
                match order {
                    Irc::Say(id) => {
                        let line = format!("@id={id};user-id=1 :v!v@x PRIVMSG #chan :{id}\r\n");
                        ws.send(Message::text(line)).await.unwrap();
                    }
                    Irc::Line(line) => ws.send(Message::text(line + "\r\n")).await.unwrap(),
                    Irc::Restarting => {
                        ws.send(Message::text(":tmi.twitch.tv RECONNECT\r\n")).await.unwrap();
                        break;
                    }
                    Irc::Drop => break,
                    Irc::Hang => {
                        hanging.push(ws);
                        break;
                    }
                }
            }
        }
    });
    (url, orders, joins)
}

/// A hub on its own runtime, so that stopping it really does kill every connection.
struct HubProcess(Option<tokio::runtime::Runtime>);

impl HubProcess {
    fn start(listener: std::net::TcpListener) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        runtime.spawn(async move {
            let hub = Hub::new(HubConfig::parse(PASSES).unwrap().passes());
            let listener = TcpListener::from_std(listener).unwrap();
            axum::serve(listener, gate::router(hub)).await.unwrap();
        });
        Self(Some(runtime))
    }
}

impl Drop for HubProcess {
    fn drop(&mut self) {
        self.0.take().unwrap().shutdown_background();
    }
}

fn bind(addr: &str) -> std::net::TcpListener {
    let listener = std::net::TcpListener::bind(addr).unwrap();
    listener.set_nonblocking(true).unwrap();
    listener
}

async fn tail(url: &str) -> Link {
    let join = Join { who: "tail".into(), key: Some("x".into()), hear: vec!["twitch.**".into()], ..Default::default() };
    let mut link = Link::join(url, join).await.unwrap();
    assert!(matches!(link.recv().await.unwrap(), Some(Down::Ready { .. })));
    link
}

async fn chat_id(link: &mut Link) -> String {
    let frame = timeout(Duration::from_secs(5), link.recv()).await.expect("no chat").unwrap();
    let Some(Down::Signal(s)) = frame else { panic!("expected chat, got {frame:?}") };
    s.body["id"].as_str().unwrap().into()
}

async fn joined(joins: &mut mpsc::Receiver<()>) {
    timeout(Duration::from_secs(5), joins.recv()).await.expect("twitch node never joined").unwrap();
}

#[tokio::test]
async fn chat_survives_either_side_going_away() {
    let listener = bind("127.0.0.1:0");
    let addr = listener.local_addr().unwrap().to_string();
    let url = format!("ws://{addr}/ws");
    let hub = HubProcess::start(listener);
    let (irc_url, irc, mut joins) = fake_twitch().await;

    let mut watching = tail(&url).await;
    let timing = Timing { retry: Duration::from_millis(20), max: Duration::from_millis(100), ..Timing::default() };
    let node = Config {
        hub_url: url.clone(),
        hub_key: Some("t".into()),
        channel: "Chan".into(),
        irc_url,
        follows: None,
        timing,
    };
    tokio::spawn(run(node));
    joined(&mut joins).await;
    // Give the hub link a moment to be accepted before the first message.
    tokio::time::sleep(Duration::from_millis(100)).await;
    irc.send(Irc::Say("one")).await.unwrap();
    assert_eq!(chat_id(&mut watching).await, "one");

    // Twitch drops the line, then asks for a reconnect. A redelivery is not repeated.
    irc.send(Irc::Drop).await.ok().unwrap();
    joined(&mut joins).await;
    irc.send(Irc::Say("one")).await.ok().unwrap();
    irc.send(Irc::Say("two")).await.ok().unwrap();
    assert_eq!(chat_id(&mut watching).await, "two");
    irc.send(Irc::Restarting).await.ok().unwrap();
    joined(&mut joins).await;
    irc.send(Irc::Say("three")).await.ok().unwrap();
    assert_eq!(chat_id(&mut watching).await, "three");

    // The hub dies. Chat said meanwhile is held and delivered to the new one.
    drop(hub);
    tokio::time::sleep(Duration::from_millis(100)).await;
    let _hub = HubProcess::start(bind(&addr));
    let mut watching = tail(&url).await;
    irc.send(Irc::Say("four")).await.ok().unwrap();
    assert_eq!(chat_id(&mut watching).await, "four");
}

#[tokio::test]
async fn a_connection_that_stops_answering_is_replaced_and_a_quiet_one_is_kept() {
    let (irc_url, irc, mut joins) = fake_twitch().await;
    let timing = Timing {
        retry: Duration::from_millis(20),
        silence: Duration::from_millis(100),
        answer: Duration::from_millis(500),
        ..Timing::default()
    };
    // Its hub is not there, which does not matter to the Twitch side.
    let node = Config {
        hub_url: "ws://127.0.0.1:9/ws".into(),
        hub_key: None,
        channel: "chan".into(),
        irc_url,
        follows: None,
        timing,
    };
    tokio::spawn(run(node));
    joined(&mut joins).await;
    let again = timeout(Duration::from_millis(1_500), joins.recv()).await;
    assert!(again.is_err(), "nobody wrote, and the connection was fine");
    irc.send(Irc::Hang).await.ok().unwrap();
    joined(&mut joins).await;
}

#[tokio::test]
async fn a_gift_bomb_ends_in_one_line_from_her() {
    let hub = Hub::new(HubConfig::parse(PASSES).unwrap().passes());
    let cast = Cast::new(Shared::default(), vec![Persona::new("main", "Ene", "a tease")]).unwrap();
    let lines = "line = [{ event = 'gifts', text = '{name} gave {count}!' }, { event = 'also', text = 'Hi {names}!' }]";
    let book = Phrasebook::parse(lines, &cast, 1).unwrap();
    host(hub.clone(), move || Ok(MouthNode::new("main", &[]))).await.unwrap();
    host(hub.clone(), move || Ok(ThanksNode::new(Events::default(), book.clone(), &[]))).await.unwrap();
    let hear = vec!["twitch.event".to_string(), "persona.speak".into()];
    let pass = Pass { who: "ears".into(), key: Some("e".to_string().into()), hear: hear.clone(), ..Default::default() };
    hub.bus().admit(pass).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, gate::router(hub)).await.unwrap() });
    let join = Join { who: "ears".into(), key: Some("e".into()), hear, ..Default::default() };
    let mut ears = Link::join(&url, join).await.unwrap();
    assert!(matches!(ears.recv().await.unwrap(), Some(Down::Ready { .. })));

    let (irc_url, irc, mut joins) = fake_twitch().await;
    let node = Config {
        hub_url: url,
        hub_key: Some("t".into()),
        channel: "chan".into(),
        irc_url,
        follows: None,
        timing: Timing::default(),
    };
    tokio::spawn(run(node));
    joined(&mut joins).await;
    let notice = |tags: String| Irc::Line(format!("@{tags} :tmi.twitch.tv USERNOTICE #chan"));
    let bomb = "msg-id=submysterygift;id=b;login=cy;display-name=Cy;user-id=9;msg-param-mass-gift-count=60";
    irc.send(notice(bomb.into())).await.ok().unwrap();
    // More than the hub takes from one node in a second.
    for i in 0..60 {
        let gift = "msg-id=subgift;login=cy;display-name=Cy;user-id=9;msg-param-community-gift-id=1";
        let to = format!("msg-param-recipient-id={i};msg-param-recipient-display-name=V{i}");
        irc.send(notice(format!("{gift};id=g{i};{to}"))).await.ok().unwrap();
    }
    irc.send(notice(bomb.into())).await.ok().unwrap();
    irc.send(notice("msg-id=sub;id=s;login=ana;display-name=Ana;user-id=7".into())).await.ok().unwrap();

    let mut kinds = vec![];
    let speak = loop {
        let frame = timeout(Duration::from_secs(10), ears.recv()).await.expect("she said nothing").unwrap();
        let Some(Down::Signal(s)) = frame else { panic!("expected a signal, got {frame:?}") };
        if s.topic == "persona.speak" {
            break s;
        }
        kinds.push(s.body["kind"].as_str().unwrap().to_string());
    };
    assert_eq!(kinds, ["gift_bomb", "sub"], "a redelivered bomb is told once");
    assert_eq!(
        (speak.body["text"].as_str(), speak.body["mood"].as_str()),
        (Some("Cy gave 60! Hi Ana!"), Some("excited"))
    );
}

#[tokio::test]
async fn the_host_can_see_that_twitch_is_away_and_that_it_is_back() {
    let hub = Hub::new(Default::default());
    hub.bus().admit(pulse_twitch::pass("t")).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    let app = gate::router(hub.clone());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    // It takes the connection and never confirms the channel, as for a name that does not exist.
    let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = silent.local_addr().unwrap();
    let mute = tokio::spawn(async move {
        let mut open = vec![];
        while let Ok((stream, _)) = silent.accept().await {
            open.push(accept_async(stream).await);
        }
    });
    let timing = Timing {
        retry: Duration::from_millis(20),
        max: Duration::from_millis(50),
        join: Duration::from_millis(200),
        ..Timing::default()
    };
    let irc_url = format!("ws://{addr}");
    let node =
        Config { hub_url: url, hub_key: Some("t".into()), channel: "Typo".into(), irc_url, follows: None, timing };
    tokio::spawn(run(node));
    let down = || hub.bus().health().parts.into_iter().find(|p| p.who == "twitch").and_then(|p| p.down);
    let until = async |what: &str, holds: &dyn Fn() -> bool| {
        for _ in 0..250 {
            if holds() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{what}: {:?}", down());
    };
    until("the channel is named", &|| down().is_some_and(|why| why.contains("#typo"))).await;

    mute.abort();
    until("unreachable", &|| down().is_some_and(|why| why.contains("cannot reach Twitch"))).await;

    let back = TcpListener::bind(addr).await.unwrap();
    tokio::spawn(async move {
        let mut open = vec![];
        while let Ok((stream, _)) = back.accept().await {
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
            open.push(ws);
        }
    });
    until("back", &|| down().is_none()).await;
}

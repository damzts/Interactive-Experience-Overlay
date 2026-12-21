//! Kill either side and chat resumes without restarting the node.

use futures_util::{SinkExt, StreamExt};
use pulse_core::config::Config as HubConfig;
use pulse_hub::{Hub, gate};
use pulse_link::{Join, Link};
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
    Drop,
    Restarting,
}

/// A Twitch that confirms joins. Reports each join on `joins`.
async fn fake_twitch() -> (String, mpsc::Sender<Irc>, mpsc::Receiver<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (orders, mut taken) = mpsc::channel(16);
    let (joined, joins) = mpsc::channel(16);
    tokio::spawn(async move {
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
            while let Some(order) = taken.recv().await {
                match order {
                    Irc::Say(id) => {
                        let line = format!("@id={id};user-id=1 :v!v@x PRIVMSG #chan :{id}\r\n");
                        ws.send(Message::text(line)).await.unwrap();
                    }
                    Irc::Restarting => {
                        ws.send(Message::text(":tmi.twitch.tv RECONNECT\r\n")).await.unwrap();
                        break;
                    }
                    Irc::Drop => break,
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
    let node = Config { hub_url: url.clone(), hub_key: Some("t".into()), channel: "Chan".into(), irc_url, timing };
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

//! Misbehaving sockets: the hub lets go of them and keeps serving everyone else.

use futures_util::{SinkExt, StreamExt};
use pulse_core::{Limits, config::Config};
use pulse_hub::{Hub, gate};
use std::time::Duration;
use tokio::{net::TcpStream, time::timeout};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

const JOIN: &str = r#"{"t":"join","v":1,"who":"node","key":"k"}"#;

async fn serve(limits: Limits) -> String {
    let config = Config::parse("pass = [{ who = 'node', key = 'k', say = ['**'] }]").unwrap();
    let hub = Hub::with_limits(config.passes(), limits);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}/ws", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, gate::router(hub)).await.unwrap() });
    url
}

async fn open(url: &str) -> Socket {
    connect_async(url).await.unwrap().0
}

/// The next text frame, or `None` once the hub has dropped the connection.
async fn next(ws: &mut Socket) -> Option<String> {
    loop {
        match timeout(Duration::from_secs(3), ws.next()).await.expect("hub kept the socket open")? {
            Ok(Message::Text(t)) => return Some(t.as_str().into()),
            Ok(Message::Close(_)) | Err(_) => return None,
            Ok(_) => {}
        }
    }
}

#[tokio::test]
async fn a_connection_that_never_joins_is_dropped() {
    let url = serve(Limits { join_ms: 50, ..Limits::default() }).await;
    let mut ws = open(&url).await;
    assert_eq!(next(&mut ws).await, None);
}

#[tokio::test]
async fn a_peer_that_stops_answering_frees_its_name() {
    let url = serve(Limits { ping_ms: 20, idle_ms: 100, ..Limits::default() }).await;
    let mut dead = open(&url).await;
    dead.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut dead).await.unwrap().contains("ready"));
    // Not reading means pings go unanswered.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let mut again = open(&url).await;
    again.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut again).await.unwrap().contains("ready"));
}

#[tokio::test]
async fn a_quiet_but_healthy_peer_is_kept() {
    let url = serve(Limits { ping_ms: 20, idle_ms: 100, ..Limits::default() }).await;
    let mut ws = open(&url).await;
    ws.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut ws).await.unwrap().contains("ready"));
    // Reading answers pings; after four idle periods it is still there.
    assert!(timeout(Duration::from_millis(400), ws.next_text()).await.is_err());
}

trait NextText {
    async fn next_text(&mut self);
}

impl NextText for Socket {
    async fn next_text(&mut self) {
        while let Some(Ok(m)) = self.next().await {
            if m.is_text() || m.is_close() {
                return;
            }
        }
    }
}

#[tokio::test]
async fn an_oversize_message_is_cut_off() {
    let url = serve(Limits::default()).await;
    let mut ws = open(&url).await;
    ws.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut ws).await.unwrap().contains("ready"));
    let _ = ws.send(Message::text("x".repeat(200 * 1024))).await;
    assert_eq!(next(&mut ws).await, None);
}

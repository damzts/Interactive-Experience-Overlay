//! Misbehaving sockets: the hub lets go of them and keeps serving everyone else.

use futures_util::{SinkExt, StreamExt};
use pulse_core::{Limits, config::Config};
use pulse_hub::{Hub, gate};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
    time::timeout,
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async,
    tungstenite::{Message, client::IntoClientRequest},
};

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

/// Whether an upgrade with these headers is accepted.
async fn upgrades(url: &str, origin: Option<&str>, host: Option<&str>) -> bool {
    let mut request = url.into_client_request().unwrap();
    if let Some(origin) = origin {
        request.headers_mut().insert("origin", origin.parse().unwrap());
    }
    if let Some(host) = host {
        request.headers_mut().insert("host", host.parse().unwrap());
    }
    connect_async(request).await.is_ok()
}

#[tokio::test]
async fn only_the_hubs_own_pages_may_open_a_socket_from_a_browser() {
    let url = serve(Limits::default()).await;
    let port = url.split(':').nth(2).unwrap().trim_end_matches("/ws");
    let own = format!("http://127.0.0.1:{port}");
    assert!(upgrades(&url, None, None).await, "native nodes send no Origin");
    assert!(upgrades(&url, Some(&own), None).await);
    let local = format!("localhost:{port}");
    assert!(upgrades(&url, Some(&format!("http://{local}")), Some(&local)).await);
    for other in ["https://evil.example", "null", "http://127.0.0.1:1"] {
        assert!(!upgrades(&url, Some(other), None).await, "{other}");
    }
    // DNS rebinding: a foreign name that resolves here agrees with itself.
    assert!(!upgrades(&url, Some("http://evil.example"), Some("evil.example")).await);
}

#[tokio::test]
async fn health_lists_who_is_connected() {
    let url = serve(Limits::default()).await;
    let mut ws = open(&url).await;
    ws.send(Message::text(JOIN)).await.unwrap();
    assert!(next(&mut ws).await.unwrap().contains("ready"));
    let addr = url.trim_start_matches("ws://").trim_end_matches("/ws");
    let mut http = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET /healthz HTTP/1.1\r\nhost: {addr}\r\nconnection: close\r\n\r\n");
    http.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    http.read_to_string(&mut response).await.unwrap();
    assert!(response.contains(r#""nodes":[{"who":"node","queued":0}]"#), "{response}");
}

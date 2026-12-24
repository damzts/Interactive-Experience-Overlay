//! A Twitch on this PC: chat, the login and EventSub, with the rules that Twitch's documentation
//! gives. A refresh token works once, only a subscribed socket is told of follows, and a client
//! that writes to the socket is thrown out.
#![allow(dead_code)]

use axum::{
    Form, Json, Router,
    extract::{
        Query, State, WebSocketUpgrade,
        ws::{CloseFrame, Message, WebSocket},
    },
    http::{HeaderMap, StatusCode},
    response::Response,
    routing::{get, post},
};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    net::SocketAddr,
    sync::{Arc, Mutex, MutexGuard},
    time::Duration,
};
use tokio::{net::TcpListener, sync::mpsc};

pub const CLIENT_ID: &str = "fakeclient";
pub const CHANNEL: &str = "chan";
/// Part of every token, so that a test can look for one where none may be.
pub const TOKEN: &str = "FAKE-TOKEN";

type Answer = (StatusCode, Json<Value>);
type Fields = HashMap<String, String>;

enum Order {
    Say(String),
    Close(u16),
    /// Says nothing more, and keeps the connection open.
    Hang,
}

#[derive(Default)]
struct Twitch {
    made: u64,
    /// Who approved the code that is open.
    approved: Option<String>,
    /// Access tokens that are good, and whose they are.
    access: HashMap<String, String>,
    /// Refresh tokens that were not used yet.
    refresh: HashMap<String, String>,
    /// No answers for now, as when Twitch has a problem.
    away: bool,
    sockets: HashMap<String, mpsc::UnboundedSender<Order>>,
    /// Everybody who reads chat.
    readers: Vec<mpsc::UnboundedSender<String>>,
    subscribed: HashSet<String>,
    codes: u64,
    renewals: u64,
}

impl Twitch {
    fn number(&mut self) -> u64 {
        self.made += 1;
        self.made
    }

    fn grant(&mut self, login: String) -> Answer {
        let n = self.number();
        let (access, refresh) = (format!("{TOKEN}-a{n}"), format!("{TOKEN}-r{n}+/%&="));
        self.access.insert(access.clone(), login.clone());
        self.refresh.insert(refresh.clone(), login);
        let body = json!({"access_token": access, "expires_in": 14_400, "refresh_token": refresh,
            "scope": ["moderator:read:followers"], "token_type": "bearer"});
        (StatusCode::OK, Json(body))
    }

    /// Whose request it is.
    fn whose(&self, headers: &HeaderMap) -> Option<&String> {
        let token = headers.get("authorization")?.to_str().ok()?;
        self.access.get(token.strip_prefix("Bearer ").or(token.strip_prefix("OAuth "))?)
    }

    fn tell(&self, order: impl Fn() -> Order) {
        for session in &self.subscribed {
            let _ = self.sockets[session].send(order());
        }
    }
}

fn no(status: u16, message: &str) -> Answer {
    (StatusCode::from_u16(status).unwrap(), Json(json!({"status": status, "message": message})))
}

fn frame(id: &str, kind: &str, payload: Value) -> String {
    let metadata = json!({"message_id": id, "message_type": kind, "message_timestamp": "2026-12-22T10:11:12.634234626Z",
        "subscription_type": "channel.follow", "subscription_version": "2"});
    json!({"metadata": metadata, "payload": payload}).to_string()
}

fn follow(id: &str, name: &str) -> String {
    let event = json!({"user_id": format!("id-{name}"), "user_login": name.to_lowercase(), "user_name": name,
        "broadcaster_user_id": "1", "broadcaster_user_login": CHANNEL, "broadcaster_user_name": "Chan",
        "followed_at": "2026-12-22T10:11:12.17106713Z"});
    frame(id, "notification", json!({"subscription": {"type": "channel.follow", "status": "enabled"}, "event": event}))
}

#[derive(Clone)]
pub struct Fake {
    pub addr: SocketAddr,
    twitch: Arc<Mutex<Twitch>>,
}

impl Fake {
    pub async fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let fake = Self { addr: listener.local_addr().unwrap(), twitch: Arc::default() };
        let app = Router::new()
            .route("/oauth2/device", post(device))
            .route("/oauth2/token", post(token))
            .route("/oauth2/validate", get(validate))
            .route("/helix/eventsub/subscriptions", post(subscribe))
            .route("/ws", get(events))
            .route("/irc", get(irc))
            .with_state(fake.clone());
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        fake
    }

    fn twitch(&self) -> MutexGuard<'_, Twitch> {
        self.twitch.lock().unwrap()
    }

    /// Somebody approves the code on Twitch's page.
    pub fn approve(&self, login: &str) {
        self.twitch().approved = Some(login.into());
    }

    /// How many codes were asked for, and how many logins were renewed.
    pub fn asked(&self) -> (u64, u64) {
        let twitch = self.twitch();
        (twitch.codes, twitch.renewals)
    }

    /// Sockets that are told of follows.
    pub fn told(&self) -> usize {
        self.twitch().subscribed.len()
    }

    /// Four hours have passed.
    pub fn expire(&self) {
        self.twitch().access.clear();
    }

    /// The owner disconnected the app.
    pub fn withdraw(&self) {
        let mut twitch = self.twitch();
        twitch.access.clear();
        twitch.refresh.clear();
        twitch.tell(|| {
            Order::Say(frame("rev", "revocation", json!({"subscription": {"status": "authorization_revoked"}})))
        });
    }

    pub fn away(&self, away: bool) {
        self.twitch().away = away;
    }

    pub fn follow(&self, id: &str, name: &str) {
        self.twitch().tell(|| Order::Say(follow(id, name)));
    }

    /// Something in chat, as Twitch writes it: its tags, who it is from, and the rest.
    fn write(&self, tags: &str, from: &str, rest: &str) {
        let line = format!("@{tags} :{from} {rest}\r\n");
        self.twitch().readers.retain(|reader| reader.send(line.clone()).is_ok());
    }

    pub fn raid(&self, id: &str, name: &str, viewers: u32) {
        let login = name.to_lowercase();
        let tags = format!("id={id};login={login};display-name={name};user-id=id-{name};msg-id=raid");
        let tags = format!("{tags};msg-param-viewerCount={viewers}");
        self.write(&tags, "tmi.twitch.tv", &format!("USERNOTICE #{CHANNEL}"));
    }

    /// A message. The one from the channel's own name is the host's.
    pub fn chat(&self, id: &str, name: &str, text: &str) {
        let badge = if name == CHANNEL { "broadcaster/1" } else { "" };
        let tags = format!("badges={badge};id={id};display-name={name};user-id=id-{name}");
        let login = name.to_lowercase();
        self.write(&tags, &format!("{login}!{login}@{login}.tmi.twitch.tv"), &format!("PRIVMSG #{CHANNEL} :{text}"));
    }

    pub fn close(&self) {
        self.twitch().tell(|| Order::Close(4000));
    }

    pub fn hang(&self) {
        self.twitch().tell(|| Order::Hang);
    }

    /// Twitch is about to restart the server of the socket. `late` follows after the client has
    /// connected to the new one and before it is welcome there.
    pub fn move_on(&self, late: &str) {
        let twitch = self.twitch();
        for from in &twitch.subscribed {
            let url = format!("ws://{}/ws?from={from}&late={late}", self.addr);
            let payload = json!({"session": {"id": from, "status": "reconnecting", "reconnect_url": url}});
            let _ = twitch.sockets[from].send(Order::Say(frame("move", "session_reconnect", payload)));
        }
    }
}

async fn device(State(fake): State<Fake>, Form(form): Form<Fields>) -> Answer {
    let mut twitch = fake.twitch();
    if twitch.away {
        return no(503, "away");
    }
    if form.get("client_id").map(String::as_str) != Some(CLIENT_ID) {
        return no(400, "invalid client");
    }
    assert_eq!(form["scopes"], "moderator:read:followers");
    twitch.codes += 1;
    twitch.approved = None;
    let body = json!({"device_code": format!("{TOKEN}-device"), "expires_in": 1800, "interval": 1,
        "user_code": "ABCDEFGH",
        "verification_uri": "https://www.twitch.tv/activate?public=true&device-code=ABCDEFGH"});
    (StatusCode::OK, Json(body))
}

async fn token(State(fake): State<Fake>, Form(form): Form<Fields>) -> Answer {
    let mut twitch = fake.twitch();
    if twitch.away {
        return no(503, "away");
    }
    assert_eq!(form["client_id"], CLIENT_ID);
    match form["grant_type"].as_str() {
        "refresh_token" => match twitch.refresh.remove(&form["refresh_token"]) {
            Some(login) => {
                twitch.renewals += 1;
                twitch.grant(login)
            }
            None => no(400, "Invalid refresh token"),
        },
        "urn:ietf:params:oauth:grant-type:device_code" => {
            assert_eq!(form["device_code"], format!("{TOKEN}-device"));
            match twitch.approved.take() {
                Some(login) => twitch.grant(login),
                None => no(400, "authorization_pending"),
            }
        }
        other => no(400, other),
    }
}

async fn validate(State(fake): State<Fake>, headers: HeaderMap) -> Answer {
    let twitch = fake.twitch();
    if twitch.away {
        return no(503, "away");
    }
    match twitch.whose(&headers) {
        Some(login) => {
            let body = json!({"client_id": CLIENT_ID, "login": login, "user_id": "1", "expires_in": 14_400,
                "scopes": ["moderator:read:followers"]});
            (StatusCode::OK, Json(body))
        }
        None => no(401, "invalid access token"),
    }
}

async fn subscribe(State(fake): State<Fake>, headers: HeaderMap, Json(wanted): Json<Value>) -> Answer {
    let mut twitch = fake.twitch();
    if twitch.whose(&headers).is_none() || headers["client-id"] != CLIENT_ID {
        return no(401, "Invalid OAuth token");
    }
    assert_eq!((&wanted["type"], &wanted["version"]), (&json!("channel.follow"), &json!("2")));
    assert_eq!(wanted["condition"], json!({"broadcaster_user_id": "1", "moderator_user_id": "1"}));
    let session = wanted["transport"]["session_id"].as_str().unwrap();
    if !twitch.sockets.contains_key(session) {
        return no(400, "session does not exist or has already disconnected");
    }
    twitch.subscribed.insert(session.into());
    (StatusCode::ACCEPTED, Json(json!({"data": [], "total": 1})))
}

async fn events(State(fake): State<Fake>, Query(asked): Query<Fields>, up: WebSocketUpgrade) -> Response {
    up.on_upgrade(move |socket| serve_events(fake, asked, socket))
}

async fn serve_events(fake: Fake, asked: Fields, mut socket: WebSocket) {
    let (orders, mut taken) = mpsc::unbounded_channel();
    let session = {
        let mut twitch = fake.twitch();
        let session = format!("session-{}", twitch.number());
        if let Some(from) = asked.get("from") {
            let _ = twitch.sockets[from].send(Order::Say(follow("late", &asked["late"])));
            twitch.subscribed.remove(from);
            twitch.subscribed.insert(session.clone());
        }
        twitch.sockets.insert(session.clone(), orders);
        session
    };
    let welcome = json!({"session": {"id": session, "status": "connected", "keepalive_timeout_seconds": 1}});
    let _ = socket.send(Message::text(frame("hi", "session_welcome", welcome))).await;
    let mut hangs = false;
    loop {
        tokio::select! {
            order = taken.recv() => match order {
                Some(Order::Say(text)) if !hangs => {
                    if socket.send(Message::text(text)).await.is_err() {
                        break;
                    }
                }
                Some(Order::Close(code)) => {
                    let _ = socket.send(Message::Close(Some(CloseFrame { code, reason: "".into() }))).await;
                    break;
                }
                Some(Order::Hang) => hangs = true,
                Some(Order::Say(_)) => {}
                None => break,
            },
            heard = socket.recv() => match heard {
                Some(Ok(Message::Text(_) | Message::Binary(_))) => {
                    let _ = socket.send(Message::Close(Some(CloseFrame { code: 4001, reason: "".into() }))).await;
                    break;
                }
                Some(Ok(_)) => {}
                _ => break,
            },
            () = tokio::time::sleep(Duration::from_millis(700)) => {
                // A ping goes on when nothing else does, and is no sign of life.
                let sign = match hangs {
                    true => Message::Ping(Default::default()),
                    false => Message::text(frame("alive", "session_keepalive", json!({}))),
                };
                if socket.send(sign).await.is_err() {
                    break;
                }
            }
        }
    }
    let mut twitch = fake.twitch();
    twitch.sockets.remove(&session);
    twitch.subscribed.remove(&session);
}

/// Chat that lets everybody in.
async fn irc(State(fake): State<Fake>, up: WebSocketUpgrade) -> Response {
    up.on_upgrade(async move |mut socket: WebSocket| {
        let (reader, mut written) = mpsc::unbounded_channel();
        let mut nick = String::new();
        loop {
            let answer = tokio::select! {
                Some(line) = written.recv() => line,
                heard = socket.recv() => {
                    let Some(Ok(message)) = heard else { break };
                    let Message::Text(line) = message else { continue };
                    if let Some(name) = line.strip_prefix("NICK ") {
                        nick = name.into();
                        continue;
                    } else if let Some(room) = line.strip_prefix("JOIN ") {
                        fake.twitch().readers.push(reader.clone());
                        format!(":{nick}!{nick}@x JOIN {room}\r\n")
                    } else if line.starts_with("PING ") {
                        ":tmi.twitch.tv PONG tmi.twitch.tv :pulse\r\n".into()
                    } else {
                        continue;
                    }
                }
            };
            let _ = socket.send(Message::text(answer)).await;
        }
    })
}

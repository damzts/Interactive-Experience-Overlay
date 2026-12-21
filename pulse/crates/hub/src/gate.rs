//! The gate: one WebSocket endpoint speaking `pulse_wire` frames. Browsers,
//! agents and adapters all come in the same way.

use crate::hub::Hub;
use axum::{
    Router,
    extract::{
        State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    response::{Html, IntoResponse},
    routing::get,
};
use pulse_wire::{Code, Down, PROTOCOL, Up, topic};
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

pub fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/ws", get(upgrade))
        .route("/", get(|| async { Html(include_str!("../overlay.html")) }))
        .with_state(hub)
}

async fn upgrade(ws: WebSocketUpgrade, State(hub): State<Arc<Hub>>) -> impl IntoResponse {
    ws.on_upgrade(move |s| session(s, hub))
}

async fn send(ws: &mut WebSocket, f: &Down) -> bool {
    match serde_json::to_string(f) {
        Ok(s) => ws.send(Message::text(s)).await.is_ok(),
        Err(_) => false,
    }
}

fn nope(tag: Option<String>, code: Code, why: &str) -> Down {
    Down::Nope { tag, code, why: why.into() }
}

async fn session(mut ws: WebSocket, hub: Arc<Hub>) {
    let Some(Ok(Message::Text(first))) = ws.recv().await else { return };
    let (who, key, hear, resume, want_stage) = match serde_json::from_str(&first) {
        Ok(Up::Join { v, who, key, hear, resume, stage }) => {
            if v != PROTOCOL {
                send(&mut ws, &nope(None, Code::Version, &format!("this hub speaks v{PROTOCOL}"))).await;
                return;
            }
            (who, key, hear, resume, stage)
        }
        _ => {
            send(&mut ws, &nope(None, Code::Protocol, "first frame must be join")).await;
            return;
        }
    };
    let Some(pass) = hub.passes.check(&who, key.as_deref()) else {
        send(&mut ws, &nope(None, Code::Denied, "unknown node or wrong key")).await;
        return;
    };
    // Hear only what both the node asked for and its pass allows.
    let hear: Vec<String> = hear.into_iter().filter(|p| pass.hear.iter().any(|g| topic::covers(g, p))).collect();

    let mut at = hub.attach(resume, want_stage, &hear);
    if !send(&mut ws, &Down::Ready { who: who.clone(), n: at.n }).await {
        return;
    }
    if let Some(props) = at.stage.take() {
        if !send(&mut ws, &Down::Stage { n: at.n, props }).await {
            return;
        }
    }
    for sig in at.replay {
        if !send(&mut ws, &Down::Signal(sig)).await {
            return;
        }
    }

    loop {
        tokio::select! {
            sig = at.live.recv() => match sig {
                Ok(sig) => {
                    if topic::matches_any(&hear, &sig.topic) && !send(&mut ws, &Down::Signal(sig)).await {
                        return;
                    }
                }
                Err(RecvError::Lagged(_)) => {
                    send(&mut ws, &nope(None, Code::Lagged, "fell behind; rejoin with resume")).await;
                    return;
                }
                Err(RecvError::Closed) => return,
            },
            msg = ws.recv() => match msg {
                Some(Ok(Message::Text(t))) => {
                    let reply = match serde_json::from_str(&t) {
                        Ok(Up::Say { topic: tp, body, re, tag }) => {
                            if !topic::matches_any(&pass.say, &tp) {
                                Some(nope(tag, Code::Denied, &format!("pass does not cover {tp}")))
                            } else {
                                match hub.say(&who, &tp, body, re) {
                                    Ok(sig) => tag.map(|tag| Down::Ack { tag, n: sig.n }),
                                    Err(r) => Some(Down::Nope { tag, code: r.code, why: r.why }),
                                }
                            }
                        }
                        _ => Some(nope(None, Code::Protocol, "expected say")),
                    };
                    if let Some(r) = reply {
                        if !send(&mut ws, &r).await { return; }
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                _ => {}
            },
        }
    }
}

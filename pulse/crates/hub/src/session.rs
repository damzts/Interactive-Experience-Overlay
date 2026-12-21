//! The one frame loop: join, catch up, then relay both ways.

use crate::{conn::Conn, hub::Hub};
use pulse_core::Session;
use pulse_wire::{Code, Down, PROTOCOL, Up};
use std::sync::Arc;
use tokio::sync::broadcast::error::RecvError;

/// How a connection proved who it is.
pub enum Trust {
    /// Over the network: the join must carry the key of a pass.
    Key,
    /// Started by the hub itself: the pass is looked up by name.
    InProcess,
}

async fn send<C: Conn>(conn: &mut C, f: &Down) -> bool {
    match serde_json::to_string(f) {
        Ok(s) => conn.send(s.into()).await,
        Err(_) => false,
    }
}

fn nope(tag: Option<String>, code: Code, why: &str) -> Down {
    Down::Nope { tag, code, why: why.into() }
}

pub async fn serve<C: Conn>(mut conn: C, hub: Arc<Hub>, trust: Trust) {
    let Some(first) = conn.recv().await else { return };
    let (who, key, hear, resume, want_stage) = match serde_json::from_str(&first) {
        Ok(Up::Join { v, who, key, hear, resume, stage }) => {
            if v != PROTOCOL {
                send(&mut conn, &nope(None, Code::Version, &format!("this hub speaks v{PROTOCOL}"))).await;
                return;
            }
            (who, key, hear, resume, stage)
        }
        _ => {
            send(&mut conn, &nope(None, Code::Protocol, "first frame must be join")).await;
            return;
        }
    };
    let pass = match trust {
        Trust::Key => hub.passes.check(&who, key.as_deref()),
        Trust::InProcess => hub.passes.named(&who),
    };
    let Some(pass) = pass else {
        send(&mut conn, &nope(None, Code::Denied, "unknown node or wrong key")).await;
        return;
    };
    let session = Session::new(who, pass, hear);

    let mut at = hub.attach(resume, want_stage, &session.hear);
    if !send(&mut conn, &Down::Ready { who: session.who.clone(), n: at.n }).await {
        return;
    }
    if let Some(props) = at.stage.take()
        && !send(&mut conn, &Down::Stage { n: at.n, props }).await
    {
        return;
    }
    for sig in at.replay {
        if !send(&mut conn, &Down::Signal(sig)).await {
            return;
        }
    }

    loop {
        tokio::select! {
            sig = at.live.recv() => match sig {
                Ok(sig) => {
                    if session.hears(&sig.topic) && !send(&mut conn, &Down::Signal(sig)).await {
                        return;
                    }
                }
                Err(RecvError::Lagged(_)) => {
                    send(&mut conn, &nope(None, Code::Lagged, "fell behind; rejoin with resume")).await;
                    return;
                }
                Err(RecvError::Closed) => return,
            },
            msg = conn.recv() => {
                let Some(text) = msg else { return };
                let reply = match serde_json::from_str(&text) {
                    Ok(Up::Say { topic, body, re, tag }) => {
                        let said = session.may_say(&topic).and_then(|()| hub.say(&session.who, &topic, body, re));
                        match said {
                            Ok(sig) => tag.map(|tag| Down::Ack { tag, n: sig.n }),
                            Err(r) => Some(Down::Nope { tag, code: r.code, why: r.why }),
                        }
                    }
                    _ => Some(nope(None, Code::Protocol, "expected say")),
                };
                if let Some(r) = reply
                    && !send(&mut conn, &r).await
                {
                    return;
                }
            }
        }
    }
}

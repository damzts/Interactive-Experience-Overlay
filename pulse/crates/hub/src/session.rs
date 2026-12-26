//! The one frame loop: every connection, socket or in-process, is served here.

use crate::{
    conn::{Conn, Incoming},
    hub::{Hub, now},
};
use pulse_core::{Limits, Next, SessionId, Trust};
use pulse_wire::{Down, Up};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::Notify,
    time::{Instant, interval, timeout},
};
use tracing::Instrument;

/// Leaves the bus however the loop ends.
struct Seat {
    hub: Arc<Hub>,
    id: SessionId,
}

impl Drop for Seat {
    fn drop(&mut self) {
        tracing::info!("left");
        self.hub.bus().leave(self.id, now());
    }
}

/// Tells the owner what this frame refuses. The program knows it too, but may not say so.
fn tell(hub: &Hub, who: &str, frame: &str) {
    // The hub writes the kind of a frame first.
    if !["{\"t\":\"nope\"", "{\"t\":\"ready\""].iter().any(|kind| frame.starts_with(kind)) {
        return;
    }
    match serde_json::from_str(frame) {
        Ok(Down::Nope { why, .. }) => {
            hub.refused(who, &why);
        }
        Ok(Down::Ready { denied, .. }) if !denied.is_empty() => {
            hub.refused(who, &format!("its pass does not let it hear {}", denied.join(", ")));
        }
        _ => {}
    }
}

/// Who wants to join. A page does so again with an old key after the hub was started again, and that is no news.
fn who_calls(join: &str) -> Option<String> {
    match serde_json::from_str(join) {
        Ok(Up::Join { who, .. }) if who.starts_with("world#") => None,
        Ok(Up::Join { who, .. }) => Some(who),
        _ => Some("a program".into()),
    }
}

pub async fn serve<C: Conn>(mut conn: C, hub: Arc<Hub>, trust: Trust) {
    let limits: Limits = hub.bus().limits();
    let write = Duration::from_millis(limits.write_ms);
    let first = timeout(Duration::from_millis(limits.join_ms), async {
        loop {
            match conn.recv().await? {
                Incoming::Frame(text) => return Some(text),
                Incoming::Alive => {}
            }
        }
    });
    let Ok(Some(first)) = first.await else { return };

    let ready = Arc::new(Notify::new());
    let wake = ready.clone();
    let joined = hub.bus().join(&first, trust, Arc::new(move || wake.notify_one()), now());
    let id = match joined {
        Ok(id) => id,
        Err(refusal) => {
            if let Some(who) = who_calls(&first) {
                tell(&hub, &who, &refusal);
            }
            let _ = timeout(write, conn.send(refusal)).await;
            return;
        }
    };
    let who = hub.bus().who(id).unwrap_or_default().to_string();
    let seat = Seat { hub, id };
    relay(conn, seat, ready, limits).instrument(tracing::info_span!("session", %who)).await;
}

async fn relay<C: Conn>(mut conn: C, seat: Seat, ready: Arc<Notify>, limits: Limits) {
    tracing::info!("joined");
    let write = Duration::from_millis(limits.write_ms);
    let who = seat.hub.bus().who(seat.id).unwrap_or_default().to_string();

    let mut ping = interval(Duration::from_millis(limits.ping_ms));
    let idle = Duration::from_millis(limits.idle_ms);
    let mut heard = Instant::now();
    loop {
        loop {
            let next = seat.hub.bus().next(seat.id);
            match next {
                Next::Send(frame) => {
                    tell(&seat.hub, &who, &frame);
                    if !matches!(timeout(write, conn.send(frame)).await, Ok(true)) {
                        return;
                    }
                }
                Next::Wait => break,
                Next::Close => return,
            }
        }
        tokio::select! {
            () = ready.notified() => {}
            msg = conn.recv() => {
                heard = Instant::now();
                match msg {
                    Some(Incoming::Frame(text)) => seat.hub.bus().frame(seat.id, &text, now()),
                    Some(Incoming::Alive) => {}
                    None => return,
                }
            }
            _ = ping.tick(), if C::CAN_VANISH => {
                if heard.elapsed() >= idle || !matches!(timeout(write, conn.ping()).await, Ok(true)) {
                    return;
                }
            }
        }
    }
}

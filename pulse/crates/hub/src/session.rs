//! The one frame loop: every connection, socket or in-process, is served here.

use crate::{
    conn::{Conn, Incoming},
    hub::{Hub, now},
};
use pulse_core::{Limits, Next, SessionId, Trust};
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::Notify,
    time::{Instant, interval, timeout},
};

/// Leaves the bus however the loop ends.
struct Seat {
    hub: Arc<Hub>,
    id: SessionId,
}

impl Drop for Seat {
    fn drop(&mut self) {
        self.hub.bus().leave(self.id);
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
            let _ = timeout(write, conn.send(refusal)).await;
            return;
        }
    };
    let seat = Seat { hub, id };

    let mut ping = interval(Duration::from_millis(limits.ping_ms));
    let idle = Duration::from_millis(limits.idle_ms);
    let mut heard = Instant::now();
    loop {
        loop {
            let next = seat.hub.bus().next(seat.id);
            match next {
                Next::Send(frame) => {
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

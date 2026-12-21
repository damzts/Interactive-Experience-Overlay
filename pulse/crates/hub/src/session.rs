//! The one frame loop: every connection, socket or in-process, is served here.

use crate::{
    conn::Conn,
    hub::{Hub, now},
};
use pulse_core::{Next, SessionId, Trust};
use std::sync::Arc;
use tokio::sync::Notify;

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
    let Some(first) = conn.recv().await else { return };
    let ready = Arc::new(Notify::new());
    let wake = ready.clone();
    let joined = hub.bus().join(&first, trust, Arc::new(move || wake.notify_one()), now());
    let id = match joined {
        Ok(id) => id,
        Err(refusal) => {
            conn.send(refusal).await;
            return;
        }
    };
    let seat = Seat { hub, id };

    loop {
        loop {
            let next = seat.hub.bus().next(seat.id);
            match next {
                Next::Send(frame) => {
                    if !conn.send(frame).await {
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
                let Some(text) = msg else { return };
                seat.hub.bus().frame(seat.id, &text, now());
            }
        }
    }
}

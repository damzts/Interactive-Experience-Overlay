//! The gate: one WebSocket endpoint speaking `pulse_wire` frames. Browsers,
//! agents and adapters all come in the same way.

use crate::{hub::Hub, session::serve};
use axum::{
    Router,
    extract::{State, WebSocketUpgrade},
    response::{Html, IntoResponse},
    routing::get,
};
use pulse_core::Trust;
use std::sync::Arc;

pub fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/ws", get(upgrade))
        .route("/", get(|| async { Html(include_str!("../overlay.html")) }))
        .with_state(hub)
}

async fn upgrade(ws: WebSocketUpgrade, State(hub): State<Arc<Hub>>) -> impl IntoResponse {
    let max = hub.bus().limits().frame;
    // The socket refuses anything far over the limit before buffering it; the bus
    // enforces the exact figure and says why.
    ws.max_message_size(max * 2).max_frame_size(max * 2).on_upgrade(move |socket| serve(socket, hub, Trust::Key))
}

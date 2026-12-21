//! The gate: one WebSocket endpoint speaking `pulse_wire` frames. Browsers,
//! agents and adapters all come in the same way.

use crate::{hub::Hub, session::serve};
use axum::{
    Json, Router,
    extract::{State, WebSocketUpgrade},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Response},
    routing::get,
};
use pulse_core::Trust;
use std::sync::Arc;

pub fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/ws", get(upgrade))
        .route("/healthz", get(healthz))
        .route("/", get(|| async { Html(include_str!("../overlay.html")) }))
        .with_state(hub)
}

/// Browsers always name the page that is connecting, so a foreign page can be refused.
/// Comparing with `Host` alone is not enough: a rebound DNS name agrees with itself.
fn own_origin(headers: &HeaderMap, extra: &[String]) -> bool {
    let text = |name| headers.get(name).map(|v: &header::HeaderValue| v.to_str().unwrap_or(""));
    let Some(origin) = text(header::ORIGIN) else { return true };
    if extra.iter().any(|e| e == origin) {
        return true;
    }
    let host = text(header::HOST).unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    matches!(name, "127.0.0.1" | "localhost" | "[::1]") && origin == format!("http://{host}")
}

async fn healthz(State(hub): State<Arc<Hub>>) -> Response {
    let health = hub.bus().health();
    Json(health).into_response()
}

async fn upgrade(ws: WebSocketUpgrade, headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    if !own_origin(&headers, hub.origins()) {
        return (StatusCode::FORBIDDEN, "origin not allowed").into_response();
    }
    let max = hub.bus().limits().frame;
    // The socket refuses anything far over the limit before buffering it; the bus
    // enforces the exact figure and says why.
    ws.max_message_size(max * 2).max_frame_size(max * 2).on_upgrade(move |socket| serve(socket, hub, Trust::Key))
}

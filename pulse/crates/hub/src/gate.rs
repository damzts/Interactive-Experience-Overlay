//! The gate: one WebSocket endpoint speaking `pulse_wire` frames. Browsers,
//! agents and adapters all come in the same way.

use crate::{
    hub::{Hub, now, random_hex},
    session::serve,
};
use axum::{
    Json, Router,
    extract::{Path, State, WebSocketUpgrade},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use pulse_core::Trust;
use std::sync::Arc;

pub fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/ws", get(upgrade))
        .route("/healthz", get(healthz))
        .route("/face/pass", get(face_pass))
        .route("/", get(page))
        .route("/{*path}", get(asset))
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

/// The face: read from disk in debug builds, embedded in release.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../face/"]
#[exclude = "*.test.mjs"]
struct Face;

const POLICY: &str = "default-src 'self'; connect-src 'self' ws:";

/// Refuses requests addressed to a name that is not this hub, which is what a rebound
/// DNS name looks like.
fn own_host(headers: &HeaderMap, extra: &[String]) -> bool {
    let host = headers.get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
        || extra.iter().any(|o| o.split_once("://").is_some_and(|(_, allowed)| allowed == host))
}

fn file(path: &str, headers: &HeaderMap, hub: &Hub) -> Response {
    if !own_host(headers, hub.origins()) {
        return (StatusCode::FORBIDDEN, "unknown host").into_response();
    }
    let kind = match path.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    // Reject traversal here: debug builds read straight from disk.
    match <Face as rust_embed::RustEmbed>::get(path).filter(|_| !path.contains("..") && !path.contains('\\')) {
        Some(f) => {
            let policy = (header::CONTENT_SECURITY_POLICY, POLICY);
            ([(header::CONTENT_TYPE, kind), policy], f.data.into_owned()).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn page(headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    file("index.html", &headers, &hub)
}

async fn asset(Path(path): Path<String>, headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    file(&path, &headers, &hub)
}

#[derive(serde::Serialize)]
struct FacePass {
    who: String,
    key: String,
}

async fn face_pass(headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    if !own_host(&headers, hub.origins()) {
        return (StatusCode::FORBIDDEN, "unknown host").into_response();
    }
    let key = random_hex();
    let who = format!("face#{}", &random_hex()[..8]);
    hub.bus().issue_face_key(key.clone(), now());
    ([(header::CACHE_CONTROL, "no-store")], Json(FacePass { who, key })).into_response()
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

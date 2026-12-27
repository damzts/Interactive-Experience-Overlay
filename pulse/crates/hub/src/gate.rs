//! The gate: one WebSocket endpoint speaking `pulse_wire` frames. Browsers,
//! agents and adapters all come in the same way.

use crate::{
    hub::{Hub, now, random_hex},
    layout::Unsaved,
    session::serve,
};
use axum::{
    Json, Router,
    extract::{ConnectInfo, Path, State, WebSocketUpgrade},
    http::{Extensions, HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::get,
};
use pulse_core::Trust;
use pulse_settings::config::Edit;
use serde_json::Value;
use std::{net::SocketAddr, path::Path as FsPath, sync::Arc};

pub fn router(hub: Arc<Hub>) -> Router {
    Router::new()
        .route("/ws", get(upgrade))
        .route("/healthz", get(healthz))
        .route("/world/pass", get(world_pass))
        .route("/world/layout", get(world_layout).post(save_layout))
        .route("/", get(page))
        .route("/edit", get(editor))
        .route("/media/{*path}", get(media))
        .route("/cue/{*path}", get(cue))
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

/// The page: read from disk in debug builds, embedded in release.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../world/"]
#[exclude = "*.test.mjs"]
struct World;

/// No other page may show this one inside of it, so nobody is made to click in the editor without seeing it.
const POLICY: &str = "default-src 'self'; connect-src 'self' ws:; frame-ancestors 'self'";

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
    match <World as rust_embed::RustEmbed>::get(path).filter(|_| !path.contains("..") && !path.contains('\\')) {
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

/// The editor of the views.
async fn editor(headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    file("edit/index.html", &headers, &hub)
}

async fn asset(Path(path): Path<String>, headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    let page = file(&path, &headers, &hub);
    let is_own = ["components/", "effects/", "themes/"].iter().any(|part| path.starts_with(part));
    if page.status() != StatusCode::NOT_FOUND || !is_own {
        return page;
    }
    let kind = match path.rsplit_once('.') {
        Some((_, "js")) => Some("text/javascript"),
        Some((_, "css")) => Some("text/css"),
        _ => picture(&path),
    };
    served(&path, kind, hub.own(), &headers, &hub).await
}

/// Whether the overlay's page is in this program, or beside its code in a debug build.
pub fn has_page() -> bool {
    <World as rust_embed::RustEmbed>::get("index.html").is_some()
}

/// The type of a picture, if `/media/` serves a file of this name.
pub fn picture(path: &str) -> Option<&'static str> {
    let kind = match path.rsplit_once('.').map(|(_, ext)| ext) {
        Some("webp") => Some("image/webp"),
        Some("png") => Some("image/png"),
        Some("jpg" | "jpeg") => Some("image/jpeg"),
        Some("gif") => Some("image/gif"),
        _ => None,
    };
    kind.filter(|_| plain(path))
}

/// A picture from the media folder.
async fn media(Path(path): Path<String>, headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    served(&path, picture(&path), hub.media(), &headers, &hub).await
}

/// A generated clip.
async fn cue(Path(path): Path<String>, headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    let kind = path.ends_with(".wav").then_some("audio/wav");
    served(&path, kind, hub.cues(), &headers, &hub).await
}

/// A backslash or drive letter would let Windows step outside the folder.
fn plain(path: &str) -> bool {
    !path.contains(['\\', ':']) && path.split('/').all(|part| !part.is_empty() && !part.starts_with('.'))
}

/// Only plain names below `dir`, and only the types the route names.
async fn served(path: &str, kind: Option<&str>, dir: Option<&FsPath>, headers: &HeaderMap, hub: &Hub) -> Response {
    if !own_host(headers, hub.origins()) {
        return (StatusCode::FORBIDDEN, "unknown host").into_response();
    }
    let (Some(kind), Some(dir), true) = (kind, dir, plain(path)) else { return StatusCode::NOT_FOUND.into_response() };
    match tokio::fs::read(dir.join(path)).await {
        Ok(bytes) => ([(header::CONTENT_TYPE, kind)], bytes).into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

#[derive(serde::Serialize)]
struct WorldPass<'a> {
    who: String,
    key: String,
    world: String,
    layout: Value,
    looks: &'a Value,
    effects: &'a Value,
}

/// Changes whenever any world file does, or how somebody looks. A page loads each module once, so without this it would keep drawing
/// with the old code after the hub is upgraded. What is on a view may change at any time, and needs no new page.
fn world_build(told: [&Value; 2], own: u64) -> String {
    let mut names: Vec<_> = <World as rust_embed::RustEmbed>::iter().collect();
    names.sort();
    let mut build = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |bytes: &[u8]| {
        for byte in bytes {
            build = (build ^ u64::from(*byte)).wrapping_mul(0x100_0000_01b3);
        }
    };
    told.iter().for_each(|told| add(told.to_string().as_bytes()));
    add(&own.to_le_bytes());
    for name in names {
        let Some(file) = <World as rust_embed::RustEmbed>::get(&name) else { continue };
        add(name.as_bytes());
        add(&file.metadata.sha256_hash());
    }
    format!("{build:016x}")
}

async fn world_pass(headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    if !own_host(&headers, hub.origins()) {
        return (StatusCode::FORBIDDEN, "unknown host").into_response();
    }
    let (layout, looks, effects) = (laid_out(&hub), hub.looks(), hub.effects());
    let world = world_build([looks, effects], hub.own_build());
    let key = random_hex();
    let who = format!("world#{}", &random_hex()[..8]);
    hub.bus().issue_world_key(key.clone(), now());
    ([(header::CACHE_CONTROL, "no-store")], Json(WorldPass { who, key, world, layout, looks, effects })).into_response()
}

fn laid_out(hub: &Hub) -> Value {
    hub.layout().map_or(Value::Null, |layout| layout.told())
}

async fn world_layout(headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    if !own_host(&headers, hub.origins()) {
        return (StatusCode::FORBIDDEN, "unknown host").into_response();
    }
    ([(header::CACHE_CONTROL, "no-store")], Json(laid_out(&hub))).into_response()
}

/// Whether it comes from a page of this hub, in a browser on this PC. The origins that the owner lets in may look, and not change
/// anything, and neither may another PC, whatever it says that it is.
fn is_own_editor(headers: &HeaderMap, about: &Extensions) -> bool {
    let is_here = about.get::<ConnectInfo<SocketAddr>>().is_some_and(|ConnectInfo(from)| from.ip().is_loopback());
    is_here && headers.contains_key(header::ORIGIN) && own_host(headers, &[]) && own_origin(headers, &[])
}

#[derive(serde::Deserialize)]
struct Save {
    /// Of the layout that was edited.
    build: String,
    edit: Edit,
}

/// The one thing that a page can change: `world.toml`, from the editor. The answer is what is true then.
async fn save_layout(
    headers: HeaderMap,
    about: Extensions,
    State(hub): State<Arc<Hub>>,
    Json(save): Json<Save>,
) -> Response {
    if !is_own_editor(&headers, &about) {
        return (StatusCode::FORBIDDEN, "only the editor on this PC may do that").into_response();
    }
    let Some(layout) = hub.layout() else { return StatusCode::NOT_FOUND.into_response() };
    match layout.save(&save.build, &save.edit, &hub) {
        Ok(()) => Json(layout.told()).into_response(),
        Err(Unsaved::Changed) => (StatusCode::CONFLICT, "world.toml has changed").into_response(),
        Err(Unsaved::Wrong(why)) => (StatusCode::UNPROCESSABLE_ENTITY, why).into_response(),
    }
}

async fn healthz(headers: HeaderMap, State(hub): State<Arc<Hub>>) -> Response {
    if !own_host(&headers, hub.origins()) {
        return (StatusCode::FORBIDDEN, "unknown host").into_response();
    }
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

//! The hub serves the page and hands it a key that can only read the stage.

use pulse_core::Limits;
use pulse_hub::{Hub, Layout, gate};
use pulse_link::{Join, Link};
use pulse_settings::{config::Config, effects, look::looks, themes};
use pulse_wire::{Code, Down};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

async fn serve(limits: Limits) -> String {
    let config = Config::parse("pass = [{ who = 'twitch', key = 'k', say = ['twitch.**'] }]").unwrap();
    let hub = Hub::with_limits(config.passes(), limits);
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    tokio::spawn(async move { axum::serve(l, gate::router(hub)).await.unwrap() });
    addr
}

/// The raw response to a GET, naming the server as `host`.
async fn get(addr: &str, path: &str, host: &str) -> String {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nhost: {host}\r\nconnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

async fn pass(addr: &str) -> (String, String) {
    let response = get(addr, "/world/pass", addr).await;
    let body = response.split("\r\n\r\n").nth(1).unwrap();
    let pass: serde_json::Value = serde_json::from_str(body).unwrap();
    (pass["who"].as_str().unwrap().into(), pass["key"].as_str().unwrap().into())
}

async fn join(addr: &str, (who, key): &(String, String)) -> (Link, Down) {
    let join = Join {
        who: who.clone(),
        key: Some(key.clone()),
        hear: vec!["stage.**".into()],
        stage: true,
        ..Default::default()
    };
    let mut link = Link::join(&format!("ws://{addr}/ws"), join).await.unwrap();
    let first = link.recv().await.unwrap().unwrap();
    (link, first)
}

#[tokio::test]
async fn the_page_and_its_modules_are_served_with_a_strict_policy() {
    let addr = serve(Limits::default()).await;
    let page = get(&addr, "/", &addr).await;
    assert!(page.contains("200 OK") && page.contains("/world.js"));
    assert!(page.contains("content-security-policy: default-src 'self'; connect-src 'self' ws:"));
    let module = get(&addr, "/kinds/text.js", &addr).await;
    assert!(module.contains("200 OK") && module.contains("content-type: text/javascript"));
    for hidden in ["/world.test.mjs", "/../Cargo.toml", "/kinds/../../pulse.example.toml", "/nope.js"] {
        assert!(get(&addr, hidden, &addr).await.contains("404"), "{hidden}");
    }
}

/// A hub whose `world.toml` has this text, and its address.
async fn with_layout(test: &str, world: &str) -> (String, std::path::PathBuf) {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("layout-{test}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("world.toml");
    std::fs::write(&file, world).unwrap();
    let config: &'static Config = Box::leak(Box::new(Config::read("[chat]", Some(world)).unwrap()));
    let hub = Hub::new(config.passes());
    hub.lay_out(Layout::new(file.clone(), config));
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap().to_string();
    let service = gate::router(hub).into_make_service_with_connect_info::<std::net::SocketAddr>();
    tokio::spawn(async move { axum::serve(l, service).await.unwrap() });
    (addr, file)
}

fn body(response: &str) -> serde_json::Value {
    serde_json::from_str(response.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

#[tokio::test]
async fn a_page_is_told_what_is_on_each_view_and_needs_no_reload_when_that_changes() {
    let mut builds = vec![];
    for x in [4, 5] {
        let world =
            format!("[views.wide]\ndeck-crowd = {{}}\nchat = {{ x = {x} }}\n[views.phone]\ncanvas = [1080, 1920]");
        let (addr, _) = with_layout(&format!("told-{x}"), &world).await;
        let told = body(&get(&addr, "/world/pass", &addr).await);
        let views = &told["layout"]["views"];
        assert_eq!(views[0]["components"][0]["name"], "deck-crowd");
        assert_eq!(views[0]["components"][1]["at"]["x"], f64::from(x));
        assert_eq!((&views[1]["name"], &views[1]["canvas"][1]), (&"phone".into(), &1920.into()));
        assert_eq!(body(&get(&addr, "/world/layout", &addr).await), told["layout"]);
        for file in
            ["components/deck-crowd/deck-crowd.js", "components/deck-crowd/deck-crowd.css", "kinds/deck/look.css"]
        {
            assert!(get(&addr, &format!("/{file}"), &addr).await.contains("200 OK"), "{file}");
        }
        builds.push(told["world"].clone());
    }
    assert_eq!(builds[0], builds[1]);
}

/// The raw response to what the editor sends, with this `host` and `origin`.
async fn save(addr: &str, build: &str, host: &str, origin: Option<&str>) -> String {
    let view = serde_json::json!({
        "name": "wide", "canvas": [1920, 1080], "sound": true, "components": [{"name": "chat", "at": {"x": 9}}]
    });
    let body = serde_json::json!({"build": build, "edit": {"theme": "plain", "views": [view]}}).to_string();
    let origin = origin.map(|origin| format!("origin: {origin}\r\n")).unwrap_or_default();
    let head = format!("POST /world/layout HTTP/1.1\r\nhost: {host}\r\n{origin}content-type: application/json");
    let request = format!("{head}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    response
}

#[tokio::test]
async fn only_the_editor_of_this_hub_changes_the_file() {
    let before = "[views.wide]\nchat = { x = 1 }\n";
    let (addr, file) = with_layout("save", before).await;
    let build = body(&get(&addr, "/world/layout", &addr).await)["build"].as_str().unwrap().to_string();
    let own = format!("http://{addr}");
    for (host, origin) in [
        (addr.as_str(), None),
        (addr.as_str(), Some("https://example.com")),
        (addr.as_str(), Some("http://127.0.0.1:1")),
        ("example.com", Some("http://example.com")),
    ] {
        assert!(save(&addr, &build, host, origin).await.contains("403"), "{host} {origin:?}");
    }
    assert!(save(&addr, "older", &addr, Some(&own)).await.contains("409"));
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    let told = body(&save(&addr, &build, &addr, Some(&own)).await);
    assert_eq!(told["views"][0]["components"][0]["at"]["x"], 9.0);
    assert!(std::fs::read_to_string(&file).unwrap().contains("chat = { x = 9 }"));
}

#[tokio::test]
async fn a_page_is_told_how_each_persona_looks_and_reloads_when_that_changes() {
    let mut builds = vec![];
    for color in ["#ff5a5a", "#5aff5a"] {
        let ene = format!("[persona.ene]\nname = 'Ene'\ncharacter = 'x'\n[persona.ene.look]\ncolor = '{color}'");
        let config = Config::parse(&ene).unwrap();
        let hub = Hub::new(config.passes());
        hub.dress(&looks(&config.cast().unwrap().unwrap()));
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        tokio::spawn(async move { axum::serve(l, gate::router(hub)).await.unwrap() });
        let response = get(&addr, "/world/pass", &addr).await;
        let told: serde_json::Value = serde_json::from_str(response.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!((&told["looks"]["ene"]["color"], &told["looks"]["ene"]["moves"]), (&color.into(), &"bob".into()));
        builds.push(told["world"].clone());
    }
    assert_ne!(builds[0], builds[1]);
}

#[tokio::test]
async fn a_page_is_told_of_the_effects_made_of_pictures_and_reloads_when_one_changes() {
    let mut builds = vec![];
    for moves in ["falls", "rises"] {
        let hub = Hub::new(Config::parse("[chat]").unwrap().passes());
        hub.picture(&serde_json::json!({ "hearts": { "moves": moves } }));
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        tokio::spawn(async move { axum::serve(l, gate::router(hub)).await.unwrap() });
        let response = get(&addr, "/world/pass", &addr).await;
        let told: serde_json::Value = serde_json::from_str(response.split("\r\n\r\n").nth(1).unwrap()).unwrap();
        assert_eq!(told["effects"]["hearts"]["moves"], moves);
        builds.push(told["world"].clone());
    }
    assert_ne!(builds[0], builds[1]);
}

#[tokio::test]
async fn what_the_owner_adds_is_served_beside_the_page_and_nothing_else_of_the_folder() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("my-world");
    let _ = std::fs::remove_dir_all(&dir);
    let files = [
        ("components/clock/clock.js", "own clock"),
        ("components/chat/chat.js", "not this chat"),
        ("themes/night.css", "own night"),
        ("effects/snow.js", "own snow"),
        ("components/clock/component.toml", "hidden"),
        ("notes.js", "hidden"),
    ];
    for (file, text) in files {
        std::fs::create_dir_all(dir.join(file).parent().unwrap()).unwrap();
        std::fs::write(dir.join(file), text).unwrap();
    }
    let mut builds = vec![];
    for change in ["own clock", "another clock"] {
        std::fs::write(dir.join(files[0].0), change).unwrap();
        let hub = Hub::new(Config::parse("[chat]").unwrap().passes());
        hub.serve_own(dir.clone());
        builds.push(hub.own_build());
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap().to_string();
        tokio::spawn(async move { axum::serve(l, gate::router(hub)).await.unwrap() });
        for (path, says) in [(files[0].0, change), (files[2].0, "own night"), (files[3].0, "own snow")] {
            assert!(get(&addr, &format!("/{path}"), &addr).await.ends_with(says), "{path}");
        }
        assert!(!get(&addr, "/components/chat/chat.js", &addr).await.contains("not this"), "that of Pulse stays");
        for hidden in
            ["/components/clock/component.toml", "/notes.js", "/components/../notes.js", "/themes/..\\notes.js"]
        {
            assert!(get(&addr, hidden, &addr).await.contains("404"), "{hidden}");
        }
        assert!(get(&addr, "/themes/night.css", "evil.example").await.contains("403"));
    }
    assert_ne!(builds[0], builds[1], "a page reloads when a file is another after a restart");
}

#[tokio::test]
async fn every_theme_but_plain_has_a_stylesheet_and_no_stylesheet_lacks_a_theme() {
    let addr = serve(Limits::default()).await;
    for theme in themes::all().iter().filter(|theme| theme.name() != "plain") {
        assert_eq!(serde_json::json!(theme), theme.name(), "one name on the wire, in the config and in the address");
        let sheet = get(&addr, &format!("/themes/{}.css", theme.name()), &addr).await;
        assert!(sheet.contains("200 OK") && sheet.contains("content-type: text/css"), "{theme:?}");
    }
    let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../world/themes")).unwrap();
    assert_eq!(files.count(), themes::all().len() - 1);
}

/// Every `"kind": "name"` in the code of the nodes below `dir`.
fn kinds_named_in(dir: &std::path::Path) -> Vec<String> {
    let mut kinds = vec![];
    for path in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if path.is_dir() {
            kinds.extend(kinds_named_in(&path));
        } else {
            let code = std::fs::read_to_string(&path).unwrap();
            let named = code.split("\"kind\": \"").skip(1).filter_map(|rest| rest.split('"').next());
            kinds.extend(named.map(String::from));
        }
    }
    kinds
}

/// The page's own test compares the same list with what it can show.
#[test]
fn every_kind_that_a_node_names_is_a_fact_of_the_contract() {
    let schema: serde_json::Value = serde_json::from_str(include_str!("../../../fixtures/schema.json")).unwrap();
    let mut kinds = vec![];
    for part in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/..")).unwrap().flatten() {
        kinds.extend(kinds_named_in(&part.path().join("src")));
    }
    assert!(["crowd", "job", "question"].iter().all(|kind| kinds.iter().any(|k| k == kind)), "{kinds:?}");
    for kind in kinds {
        assert!(schema["props"][&kind].is_object(), "{kind}");
    }
}

#[tokio::test]
async fn every_effect_has_its_file_and_every_file_its_effect() {
    let addr = serve(Limits::default()).await;
    let mut listed: Vec<String> = effects::all().iter().map(|effect| format!("{}.js", effect.name)).collect();
    for file in &listed {
        assert!(get(&addr, &format!("/effects/{file}"), &addr).await.contains("200 OK"), "{file}");
    }
    let files = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../world/effects")).unwrap();
    let mut files: Vec<String> = files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    listed.sort();
    files.sort();
    assert_eq!(files, listed);
}

#[tokio::test]
async fn a_fetched_pass_reads_the_stage_once_and_can_say_nothing() {
    let addr = serve(Limits::default()).await;
    let first = pass(&addr).await;
    let (mut world, ready) = join(&addr, &first).await;
    let Down::Ready { hear, .. } = ready else { panic!("{ready:?}") };
    assert_eq!(hear, ["stage.**"]);
    assert!(matches!(world.recv().await.unwrap(), Some(Down::Stage { .. })));
    world.say("stage.clear", serde_json::json!({})).await.unwrap();
    assert!(matches!(world.recv().await.unwrap(), Some(Down::Nope { code: Code::Denied, .. })));
    let (_reuse, refused) = join(&addr, &("world#again".into(), first.1.clone())).await;
    assert!(matches!(refused, Down::Nope { code: Code::Denied, .. }), "{refused:?}");
    // A second browser source gets its own.
    let (_second, ready) = join(&addr, &pass(&addr).await).await;
    assert!(matches!(ready, Down::Ready { .. }));
}

#[tokio::test]
async fn a_pass_expires() {
    let addr = serve(Limits { world_key_ms: 30, ..Limits::default() }).await;
    let late = pass(&addr).await;
    tokio::time::sleep(Duration::from_millis(80)).await;
    let (_link, refused) = join(&addr, &late).await;
    assert!(matches!(refused, Down::Nope { code: Code::Denied, .. }));
}

#[tokio::test]
async fn a_foreign_host_name_gets_nothing() {
    let addr = serve(Limits::default()).await;
    assert!(get(&addr, "/world/pass", "evil.example").await.contains("403"));
    assert!(get(&addr, "/", "evil.example").await.contains("403"));
}

#[tokio::test]
async fn a_pass_names_the_world_build_so_a_stale_page_can_reload() {
    let addr = serve(Limits::default()).await;
    let build = |response: String| {
        let body = response.split("\r\n\r\n").nth(1).unwrap().to_string();
        serde_json::from_str::<serde_json::Value>(&body).unwrap()["world"].as_str().unwrap().to_string()
    };
    let first = build(get(&addr, "/world/pass", &addr).await);
    assert_eq!(first.len(), 16);
    assert_eq!(first, build(get(&addr, "/world/pass", &addr).await), "the same files, the same build");
}

//! The host's pictures are served from one folder, and nothing outside it.

use pulse_hub::{Hub, Passes, gate};
use std::path::PathBuf;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn get(addr: std::net::SocketAddr, path: &str, host: &str) -> String {
    let mut s = tokio::net::TcpStream::connect(addr).await.unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = vec![];
    s.read_to_end(&mut out).await.unwrap();
    String::from_utf8_lossy(&out).into_owned()
}

#[tokio::test]
async fn pictures_are_served_and_nothing_else_is() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("media-test");
    let media = root.join("media");
    std::fs::create_dir_all(media.join("ene")).unwrap();
    std::fs::write(media.join("ene/a.webp"), "PICTURE").unwrap();
    std::fs::write(media.join("notes.toml"), "SECRET").unwrap();
    std::fs::write(root.join("outside.webp"), "SECRET").unwrap();

    let hub = Hub::new(Passes::open());
    hub.serve_media(media);
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = l.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(l, gate::router(hub)).await.unwrap() });
    let host = addr.to_string();

    let ok = get(addr, "/media/ene/a.webp", &host).await;
    assert!(ok.starts_with("HTTP/1.1 200") && ok.contains("image/webp") && ok.ends_with("PICTURE"), "{ok}");
    for path in [
        "/media/notes.toml",
        "/media/../outside.webp",
        "/media/%2e%2e/outside.webp",
        "/media/..%5Coutside.webp",
        "/media/C:%5Cwindows%5Cx.png",
        "/media/ene/missing.webp",
    ] {
        let refused = get(addr, path, &host).await;
        assert!(!refused.starts_with("HTTP/1.1 200") && !refused.contains("SECRET"), "{path}: {refused}");
    }
    assert!(get(addr, "/media/ene/a.webp", "evil.example").await.starts_with("HTTP/1.1 403"));
}

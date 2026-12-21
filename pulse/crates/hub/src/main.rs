use pulse_hub::{
    Hub, Passes, gate, host,
    minds::{chat_wall::ChatWall, reaper::Reaper},
};
use std::{sync::Arc, time::Duration};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let passes = match std::env::var("PULSE_PASSES") {
        Ok(path) => Passes::from_json(&std::fs::read_to_string(path).expect("read passes")).expect("parse passes"),
        Err(_) => {
            tracing::warn!("PULSE_PASSES unset: open dev mode");
            Passes::open()
        }
    };
    let hub = Arc::new(Hub::new(passes));
    host(hub.clone(), Reaper::new(Duration::from_millis(250))).await.expect("start reaper");
    host(hub.clone(), ChatWall::default()).await.expect("start chat-wall");

    let addr = std::env::var("PULSE_ADDR").unwrap_or_else(|_| "127.0.0.1:7777".into());
    let listener = tokio::net::TcpListener::bind(&addr).await.expect("bind");
    tracing::info!("hub up on http://{addr}");
    axum::serve(listener, gate::router(hub)).await.expect("serve");
}

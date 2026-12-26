//! A node that runs as its own program: it survives a lost link and a restarted hub.

use pulse_core::Limits;
use pulse_hub::{Hub, gate};
use pulse_link::{Grant, Node, Out, node::remote};
use pulse_settings::config::Config;
use pulse_wire::Signal;
use serde_json::json;
use std::{sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
    task::JoinHandle,
    time::timeout,
};

/// Reports what it is told, and says that it is there after a reset.
struct Ear(UnboundedSender<String>);

impl Node for Ear {
    const WHO: &str = "ear";
    const MAY: Grant = Grant { say: &["ear.back"], hear: &["news.*"], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, _out: &mut Out) {
        self.0.send(sig.body.as_str().unwrap().into()).unwrap();
    }

    fn on_reset(&mut self, out: &mut Out) {
        self.0.send("reset".into()).unwrap();
        out.say("ear.back", json!({}));
    }
}

fn serve(listener: TcpListener) -> (Arc<Hub>, JoinHandle<()>) {
    let passes = Config::parse("pass = [{ who = 'ear', key = 'k', say = ['ear.**'], hear = ['news.*'] }]").unwrap();
    // A quick ping, so that a dropped session closes its socket at once.
    let hub = Hub::with_limits(passes.passes(), Limits { ping_ms: 20, ..Limits::default() });
    let router = gate::router(hub.clone());
    (hub, tokio::spawn(async move { axum::serve(listener, router).await.unwrap() }))
}

async fn joined(hub: &Hub) {
    let there = async {
        while hub.bus().health().nodes.is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    timeout(Duration::from_secs(5), there).await.expect("the node joins");
}

fn cut(hub: &Hub) {
    (0..10).for_each(|session| hub.bus().leave(session, pulse_hub::hub::now()));
}

fn tell(hub: &Hub, news: &str) {
    hub.say("test", "news.x", json!(news), None).unwrap();
}

async fn hears(ear: &mut UnboundedReceiver<String>, want: &str) {
    let got = timeout(Duration::from_secs(5), ear.recv()).await;
    assert_eq!(got.expect("it hears something").as_deref(), Some(want));
}

#[tokio::test]
async fn a_lost_link_is_made_up_for_and_a_new_hub_is_noticed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (first, serving) = serve(listener);
    tell(&first, "before it came");
    let (said, mut ear) = unbounded_channel();
    tokio::spawn(async move { remote(&format!("ws://{addr}/ws"), Some("k".into()), Ear(said)).await });
    joined(&first).await;
    tell(&first, "one");
    hears(&mut ear, "one").await;

    cut(&first);
    tell(&first, "two");
    tell(&first, "three");
    for news in ["two", "three"] {
        hears(&mut ear, news).await;
    }

    serving.abort();
    let _ = serving.await;
    let (second, _serving) = serve(TcpListener::bind(addr).await.unwrap());
    cut(&first);
    hears(&mut ear, "reset").await;
    tell(&second, "four");
    hears(&mut ear, "four").await;
    assert!(second.bus().recent().any(|s| s.topic == "ear.back"), "it may speak when it is told");
}

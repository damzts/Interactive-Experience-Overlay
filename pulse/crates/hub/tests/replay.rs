//! A recorded stream replays to the same stage.

use pulse_core::{Limits, config::Config, rate::Rate};
use pulse_hub::{Hub, host, minds::recorder::Recorder, replay::replay};
use pulse_link::{Join, Link};
use pulse_wire::Down;
use serde_json::{Value, json};
use std::{path::PathBuf, sync::Arc, time::Duration};

const PASSES: &str = "pass = [
  { who = 'recorder', hear = ['**'] }, { who = 'a', say = ['stage.**'] }, { who = 'b', say = ['stage.**'] },
  { who = 'eye', hear = ['stage.**'] },
]";

/// What a face joining now would be shown, without the clock-dependent deadlines.
async fn stage(hub: &Arc<Hub>) -> Vec<Value> {
    let join = Join { who: "eye".into(), hear: vec!["stage.**".into()], stage: true, ..Default::default() };
    let (mut link, end) = Link::local(join).await.unwrap();
    tokio::spawn(pulse_hub::session::serve(end, hub.clone(), pulse_core::Trust::InProcess));
    loop {
        if let Some(Down::Stage { props, .. }) = link.recv().await.unwrap() {
            let props = props.as_array().unwrap().iter();
            return props.map(|p| json!([p["id"], p["kind"], p["props"], p["z"], p["owner"]])).collect();
        }
    }
}

#[tokio::test]
async fn a_recording_replays_to_the_same_stage() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("replay-test");
    let _ = std::fs::remove_dir_all(&dir);
    let hub = Hub::new(Config::parse(PASSES).unwrap().passes());
    host(hub.clone(), Recorder::create(&dir, 1).unwrap()).await.unwrap();

    let put = |who: &str, body: Value| hub.say(who, "stage.put", body, None).unwrap();
    put("a", json!({"id":"one","kind":"text","props":{"text":"first"},"z":2}));
    put("b", json!({"id":"two","kind":"text","props":{"text":"second"}}));
    put("a", json!({"id":"gone","kind":"text","ttl_ms":20}));
    put("b", json!({"id":"cleared","kind":"text"}));
    hub.say("b", "stage.remove", json!({"id":"cleared"}), None).unwrap();
    put("a", json!({"id":"one","kind":"text","props":{"color":"#f00"}}));
    tokio::time::sleep(Duration::from_millis(300)).await;

    let recording = std::fs::read_to_string(dir.join("1.ndjson")).unwrap();
    let fast = Limits { rate: Rate(10_000), ..Default::default() };
    let fresh = Hub::with_limits(Config::parse(PASSES).unwrap().passes(), fast);
    assert_eq!(replay(&fresh, &recording, false).await.unwrap(), 6);
    tokio::time::sleep(Duration::from_millis(300)).await;

    let shown = stage(&hub).await;
    assert_eq!(shown.len(), 2);
    assert_eq!(stage(&fresh).await, shown);
}

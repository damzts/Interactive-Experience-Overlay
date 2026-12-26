//! The frames in `fixtures/` are the contract. The page's tests replay the same file.

use pulse_wire::{Down, Up, twitch, vote, world};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;

fn round_trips<T: Serialize + DeserializeOwned>(frames: &Value) {
    for frame in frames.as_array().unwrap() {
        let parsed: T = serde_json::from_value(frame.clone()).unwrap_or_else(|e| panic!("{e}: {frame}"));
        assert_eq!(&serde_json::to_value(parsed).unwrap(), frame);
    }
}

#[test]
fn golden_frames_round_trip() {
    let golden: Value = serde_json::from_str(include_str!("../../../fixtures/frames.json")).unwrap();
    round_trips::<Up>(&golden["up"]);
    round_trips::<Down>(&golden["down"]);
}

#[test]
fn a_chat_body_round_trips() {
    let chat = serde_json::json!({"id":"i","room":"r","login":"l","user_id":"7","display":"L","text":"hi",
        "at":1,"color":"#000000","badges":["broadcaster"],"action":false});
    round_trips::<twitch::Chat>(&Value::Array(vec![chat]));
}

#[test]
fn vote_results_round_trip() {
    round_trips::<vote::Outcome>(&serde_json::json!([
        {"about":"weather","pick":"rain","votes":5,"voters":8},
        {"about":"theme","pick":"signal-ghost","votes":2,"voters":3},
    ]));
    round_trips::<world::Ask>(
        &serde_json::json!([{"effect":"rain","by":"vote"},{"effect":"lanterns","by":"gifts","size":20}]),
    );
    round_trips::<vote::Open>(&serde_json::json!([{"about":"theme","for_ms":60_000}]));
    round_trips::<vote::Soon>(&serde_json::json!([{"about":"weather","in_ms":120_000}]));
}

#[test]
fn event_bodies_round_trip() {
    let user = serde_json::json!({"user_id":"7","login":"l","display":"L"});
    round_trips::<twitch::Event>(&serde_json::json!([
        {"id":"i","room":"r","at":1,"kind":"sub","who":user},
        {"id":"i","room":"r","at":1,"kind":"resub","who":user,"months":6},
        {"id":"i","room":"r","at":1,"kind":"gift","from":user,"to":user},
        {"id":"i","room":"r","at":1,"kind":"gift","to":user},
        {"id":"i","room":"r","at":1,"kind":"gift_bomb","from":user,"count":5},
        {"id":"i","room":"r","at":1,"kind":"raid","from":user,"viewers":15},
        {"id":"i","room":"r","at":1,"kind":"follow","who":user},
        {"id":"i","room":"r","at":1,"kind":"follows","count":300},
    ]));
}

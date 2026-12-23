//! The bodies a non-Rust node must produce, spelled out.

use pulse_wire::{digest, host, persona, responder};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

fn round_trips<T: Serialize + DeserializeOwned>(body: Value) {
    let parsed: T = serde_json::from_value(body.clone()).unwrap_or_else(|e| panic!("{e}: {body}"));
    assert_eq!(serde_json::to_value(parsed).unwrap(), body);
}

#[test]
fn persona_and_host_bodies_round_trip() {
    round_trips::<host::Cmd>(json!({"cmd":"say","args":"hello there"}));
    round_trips::<host::Cmd>(json!({"cmd":"lurk","args":"no such command"}));
    round_trips::<digest::Ready>(
        json!({"summary":"s","questions":[{"text":"Why?","viewer":"Vee"},{"text":"When?"}],"covers":2}),
    );
    round_trips::<host::Now>(json!({"text":"Elden Ring"}));
    round_trips::<responder::Asked>(
        json!({"line_id":"reply-1","viewer":"Vee","text":"why?","about":{"id":"m","user_id":"7"}}),
    );
    round_trips::<persona::Offer>(json!({"line_id":"a","text":"hi","mood":"happy"}));
    round_trips::<persona::Speak>(
        json!({"persona":"main","line_id":"a","text":"hi","kind":"attention","mood":"neutral","est_ms":2000}),
    );
    round_trips::<persona::Done>(json!({"persona":"main","line_id":"a","outcome":"spoken"}));
    round_trips::<persona::Done>(json!({"persona":"main","line_id":"a","outcome":"dropped","why":"shush"}));
}

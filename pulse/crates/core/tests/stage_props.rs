//! Invariants that must hold after any sequence of stage changes. The limit on props has a test of
//! its own in `bus_tests.rs`, because a random walk never gets near it.

use proptest::{
    prelude::*,
    test_runner::{Config, TestRunner},
};
use pulse_core::{
    clock::Now,
    stage::{By, Stage},
};
use pulse_wire::stage;
use serde_json::{Value, json};
use std::cell::Cell;

/// Few, so that owners often reach for each other's props.
const IDS: u16 = 8;

#[derive(Debug, Clone)]
enum Op {
    Put { id: u16, z: Option<i32>, ttl_ms: Option<u64> },
    Remove { id: u16 },
    Clear,
    Wait { ms: u64 },
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        8 => (0..IDS, prop::option::of(-2..3i32), prop::option::of(1..50u64))
            .prop_map(|(id, z, ttl_ms)| Op::Put { id, z, ttl_ms }),
        2 => (0..IDS).prop_map(|id| Op::Remove { id }),
        1 => Just(Op::Clear),
        1 => (1..30u64).prop_map(|ms| Op::Wait { ms }),
    ]
}

fn owned_by_others(snapshot: &Value, who: &str) -> Vec<Value> {
    snapshot.as_array().unwrap().iter().filter(|p| p["owner"] != who).cloned().collect()
}

#[test]
fn nobody_touches_another_owners_prop_and_refusals_change_nothing() {
    let steps = prop::collection::vec((prop::sample::select(&["a", "b"][..]), op()), 0..100);
    let (total, on_others) = (Cell::new(0), Cell::new(0));
    let walk = |steps: Vec<(&'static str, Op)>| {
        let mut stage_ = Stage::default();
        let mut now = Now { mono_ms: 0, unix_ms: 0 };
        for (n, (who, op)) in steps.into_iter().enumerate() {
            total.set(total.get() + 1);
            let before = stage_.snapshot(now);
            let others = owned_by_others(&before, who);
            let (topic, body) = match op {
                Op::Wait { ms } => {
                    now = Now { mono_ms: now.mono_ms + ms, unix_ms: now.unix_ms + ms };
                    stage_.expire(now);
                    continue;
                }
                Op::Put { id, z, ttl_ms } => {
                    let mut body = json!({"id": id.to_string(), "kind": "text"});
                    if let Some(z) = z {
                        body["z"] = json!(z);
                    }
                    if let Some(ttl) = ttl_ms {
                        body["ttl_ms"] = json!(ttl);
                    }
                    (stage::PUT, body)
                }
                Op::Remove { id } => (stage::REMOVE, json!({"id": id.to_string()})),
                Op::Clear => (stage::CLEAR, json!({})),
            };
            let theirs = others.iter().any(|p| p["id"] == body["id"]);
            on_others.set(on_others.get() + u32::from(theirs));
            let applied = stage_.apply(topic, body, By { who, admin: false }, now, n as u64);
            let after = stage_.snapshot(now);
            prop_assert!(!theirs || applied.is_err());
            if applied.is_err() {
                prop_assert_eq!(&before, &after);
            }
            prop_assert_eq!(others, owned_by_others(&after, who));
            prop_assert!(after.as_array().unwrap().is_sorted_by_key(|p| p["z"].as_i64()));
        }
        Ok(())
    };
    TestRunner::new(Config { failure_persistence: None, ..Config::default() }).run(&steps, walk).unwrap();
    let (total, on_others) = (total.get(), on_others.get());
    assert!(on_others * 10 >= total, "only {on_others} of {total} steps were on another owner's prop");
}

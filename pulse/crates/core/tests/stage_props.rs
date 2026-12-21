//! Invariants that must hold after any sequence of stage changes.

use proptest::prelude::*;
use pulse_core::{
    clock::Now,
    stage::{By, MAX_PROPS, Stage},
};
use pulse_wire::stage;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
enum Op {
    Put { id: u16, z: Option<i32>, ttl_ms: Option<u64> },
    Remove { id: u16 },
    Clear,
    Wait { ms: u64 },
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        8 => (0..300u16, prop::option::of(-2..3i32), prop::option::of(1..50u64))
            .prop_map(|(id, z, ttl_ms)| Op::Put { id, z, ttl_ms }),
        2 => (0..300u16).prop_map(|id| Op::Remove { id }),
        1 => Just(Op::Clear),
        1 => (1..30u64).prop_map(|ms| Op::Wait { ms }),
    ]
}

fn owned_by_others(snapshot: &Value, who: &str) -> Vec<Value> {
    snapshot.as_array().unwrap().iter().filter(|p| p["owner"] != who).cloned().collect()
}

proptest! {
    #[test]
    fn nobody_touches_another_owners_prop_and_refusals_change_nothing(
        ops in prop::collection::vec((prop::sample::select(&["a", "b"][..]), op()), 0..600)
    ) {
        let mut stage_ = Stage::default();
        let mut now = Now { mono_ms: 0, unix_ms: 0 };
        for (n, (who, op)) in ops.into_iter().enumerate() {
            let before = stage_.snapshot(now);
            let (topic, body) = match op {
                Op::Wait { ms } => {
                    now = Now { mono_ms: now.mono_ms + ms, unix_ms: now.unix_ms + ms };
                    stage_.expire(now);
                    continue;
                }
                Op::Put { id, z, ttl_ms } => {
                    let mut body = json!({"id": id.to_string(), "kind": "text"});
                    if let Some(z) = z { body["z"] = json!(z); }
                    if let Some(ttl) = ttl_ms { body["ttl_ms"] = json!(ttl); }
                    (stage::PUT, body)
                }
                Op::Remove { id } => (stage::REMOVE, json!({"id": id.to_string()})),
                Op::Clear => (stage::CLEAR, json!({})),
            };
            let applied = stage_.apply(topic, body, By { who, admin: false }, now, n as u64);
            let after = stage_.snapshot(now);
            if applied.is_err() {
                prop_assert_eq!(&before, &after);
            }
            prop_assert_eq!(owned_by_others(&before, who), owned_by_others(&after, who));
            let props = after.as_array().unwrap();
            prop_assert!(props.len() <= MAX_PROPS);
            prop_assert!(props.is_sorted_by_key(|p| p["z"].as_i64()));
        }
    }
}

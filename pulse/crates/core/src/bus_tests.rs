//! Protocol rules, driven through frames exactly as a node would send them.

use crate::bus::{Bus, Limits, Next, SessionId, Trust};
use crate::{clock::Now, config::Config, rate::Rate};
use serde_json::{Value, json};
use std::sync::Arc;

const PASSES: &str = r#"
pass = [
  { who = "face", key = "k", role = "face", hear = ["stage.**"] },
  { who = "node", key = "k", say = ["**"], hear = ["**"] },
  { who = "quiet", key = "k", rate = "3/s", say = ["quiet.**"], hear = ["quiet.**"] },
]
"#;

fn bus(limits: Limits) -> Bus {
    Bus::new(Config::parse(PASSES).unwrap().passes(), limits, "boot-1".into())
}

fn join(bus: &mut Bus, who: &str, extra: Value) -> SessionId {
    try_join(bus, who, extra).unwrap_or_else(|f| panic!("refused: {f}"))
}

fn try_join(bus: &mut Bus, who: &str, extra: Value) -> Result<SessionId, Value> {
    let mut j = json!({"t":"join","v":1,"who":who,"key":"k"});
    j.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    bus.join(&j.to_string(), Trust::Key, Arc::new(|| {})).map_err(|f| serde_json::from_str(&f).unwrap())
}

fn say(bus: &mut Bus, id: SessionId, topic: &str, body: Value) {
    bus.frame(id, &json!({"t":"say","topic":topic,"body":body}).to_string(), Now::at(0));
}

/// Everything queued for a session, and whether it is then told to close.
fn drain(bus: &mut Bus, id: SessionId) -> (Vec<Value>, bool) {
    let mut out = vec![];
    loop {
        match bus.next(id) {
            Next::Send(f) => out.push(serde_json::from_str(&f).unwrap()),
            Next::Wait => return (out, false),
            Next::Close => return (out, true),
        }
    }
}

const SMALL: Limits = Limits { queue: 4, rate: Rate(1000) };

#[test]
fn a_slow_node_is_told_it_lagged_and_closed() {
    let mut bus = bus(SMALL);
    let talker = join(&mut bus, "node", json!({}));
    let slow = join(&mut bus, "quiet", json!({"hear":["quiet.**"]}));
    drain(&mut bus, slow);
    for _ in 0..5 {
        say(&mut bus, talker, "quiet.x", json!({}));
    }
    let (frames, closed) = drain(&mut bus, slow);
    assert!(closed);
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0]["code"], "lagged");
}

#[test]
fn a_burst_nobody_asked_for_does_not_lag_a_quiet_node() {
    let mut bus = bus(SMALL);
    let talker = join(&mut bus, "node", json!({}));
    let quiet = join(&mut bus, "quiet", json!({"hear":["quiet.**"]}));
    drain(&mut bus, quiet);
    for _ in 0..100 {
        say(&mut bus, talker, "noisy.x", json!({}));
    }
    assert_eq!(drain(&mut bus, quiet), (vec![], false));
}

#[test]
fn a_slow_face_gets_a_fresh_picture_instead_of_the_backlog() {
    let mut bus = bus(SMALL);
    let talker = join(&mut bus, "node", json!({}));
    let face = join(&mut bus, "face", json!({"hear":["stage.**"]}));
    drain(&mut bus, face);
    for i in 0..5 {
        say(&mut bus, talker, "stage.put", json!({"id":format!("p{i}"),"kind":"text"}));
    }
    let (frames, closed) = drain(&mut bus, face);
    assert!(!closed);
    assert_eq!([&frames[0]["t"], &frames[1]["t"]], ["reset", "stage"]);
    assert_eq!(frames[1]["n"], 5);
}

#[test]
fn join_catch_up_does_not_count_as_lag() {
    let mut bus = bus(SMALL);
    let talker = join(&mut bus, "node", json!({}));
    for _ in 0..10 {
        say(&mut bus, talker, "quiet.x", json!({}));
    }
    let late = join(&mut bus, "quiet", json!({"hear":["quiet.**"],"resume":{"epoch":"boot-1","n":0}}));
    say(&mut bus, talker, "quiet.x", json!({}));
    let (frames, closed) = drain(&mut bus, late);
    assert!(!closed);
    assert_eq!(frames.len(), 12, "ready, ten replayed, one live");
}

#[test]
fn ready_names_the_boot_and_what_was_refused() {
    let mut bus = bus(SMALL);
    let id = join(&mut bus, "quiet", json!({"hear":["quiet.**","other.x"]}));
    let ready = &drain(&mut bus, id).0[0];
    assert_eq!(ready["epoch"], "boot-1");
    assert_eq!(ready["oldest"], 1);
    assert_eq!(ready["hear"], json!(["quiet.**"]));
    assert_eq!(ready["denied"], json!(["other.x"]));
}

fn resumed(epoch: &str, n: u64) -> Vec<Value> {
    let mut bus = bus(Limits::default());
    let talker = join(&mut bus, "node", json!({}));
    for i in 0..3 {
        say(&mut bus, talker, "stage.put", json!({"id":format!("p{i}"),"kind":"text"}));
    }
    let id = join(&mut bus, "face", json!({"hear":["stage.**"],"resume":{"epoch":epoch,"n":n}}));
    drain(&mut bus, id).0
}

fn types(frames: &[Value]) -> Vec<&str> {
    frames.iter().map(|f| f["t"].as_str().unwrap()).collect()
}

#[test]
fn resume_replays_only_within_the_same_boot() {
    assert_eq!(types(&resumed("boot-1", 1)), ["ready", "signal", "signal"]);
    assert_eq!(types(&resumed("boot-0", 1)), ["ready", "reset", "stage"]);
}

#[test]
fn resume_from_the_future_or_the_maximum_resets() {
    assert_eq!(types(&resumed("boot-1", 4)), ["ready", "reset", "stage"]);
    assert_eq!(types(&resumed("boot-1", u64::MAX)), ["ready", "reset", "stage"]);
}

#[test]
fn a_snapshot_needs_a_pass_that_hears_the_stage() {
    let mut bus = bus(SMALL);
    let refused = try_join(&mut bus, "quiet", json!({"stage":true})).unwrap_err();
    assert_eq!(refused["code"], "denied");
}

#[test]
fn replay_never_contains_cues_and_a_snapshot_only_replaces_the_stage() {
    let mut bus = bus(Limits::default());
    let talker = join(&mut bus, "node", json!({}));
    say(&mut bus, talker, "stage.put", json!({"id":"a","kind":"text"}));
    say(&mut bus, talker, "cue.audio", json!({}));
    say(&mut bus, talker, "quiet.x", json!({}));
    let id = join(&mut bus, "node", json!({"hear":["**"],"stage":true,"resume":{"epoch":"boot-1","n":0}}));
    let frames = drain(&mut bus, id).0;
    assert_eq!(types(&frames), ["ready", "stage", "signal"]);
    assert_eq!(frames[2]["topic"], "quiet.x");
}

/// Says `quiet.x` answering `re`, and returns the hub's reply.
fn answer(bus: &mut Bus, id: SessionId, re: u64, at: u64) -> Value {
    bus.frame(id, &json!({"t":"say","topic":"quiet.x","re":re,"ref":"r"}).to_string(), Now::at(at));
    drain(bus, id).0.pop().unwrap()
}

fn talker(bus: &mut Bus) -> SessionId {
    let id = join(bus, "node", json!({}));
    say(bus, id, "quiet.x", json!({}));
    drain(bus, id);
    id
}

#[test]
fn an_unknown_cause_is_refused_not_ignored() {
    let mut bus = bus(Limits::default());
    let id = talker(&mut bus);
    assert_eq!(answer(&mut bus, id, 99, 0)["code"], "bad_ref");
    assert_eq!(answer(&mut bus, id, 0, 0)["code"], "bad_ref");
    assert_eq!(bus.n(), 1);
}

#[test]
fn an_echo_chain_is_cut_after_eight_replies() {
    let mut bus = bus(Limits::default());
    let id = talker(&mut bus);
    for re in 1..=8 {
        assert_eq!(answer(&mut bus, id, re, 0)["t"], "ack");
    }
    assert_eq!(answer(&mut bus, id, 9, 0)["code"], "loop");
}

#[test]
fn one_cause_cannot_fan_out_without_limit() {
    let mut bus = bus(Limits { rate: Rate(1000), ..Limits::default() });
    let id = talker(&mut bus);
    for i in 0..64 {
        assert_eq!(answer(&mut bus, id, 1, i)["t"], "ack");
    }
    assert_eq!(answer(&mut bus, id, 1, 9_000)["code"], "loop");
    // The window is ten seconds.
    assert_eq!(answer(&mut bus, id, 1, 20_000)["t"], "ack");
}

fn ask(bus: &mut Bus, id: SessionId, at: u64) -> Value {
    bus.frame(id, &json!({"t":"say","topic":"quiet.x","ref":"r"}).to_string(), Now::at(at));
    drain(bus, id).0.pop().unwrap()
}

#[test]
fn a_flooding_node_is_throttled_and_nobody_else_is() {
    let mut bus = bus(Limits::default());
    let flood = join(&mut bus, "quiet", json!({}));
    let calm = join(&mut bus, "node", json!({}));
    drain(&mut bus, flood);
    drain(&mut bus, calm);
    for _ in 0..3 {
        assert_eq!(ask(&mut bus, flood, 0)["t"], "ack");
    }
    assert_eq!(ask(&mut bus, flood, 0)["code"], "throttled");
    assert_eq!(ask(&mut bus, calm, 0)["t"], "ack");
    // A third of a second earns one more at 3/s.
    assert_eq!(ask(&mut bus, flood, 334)["t"], "ack");
    assert_eq!(ask(&mut bus, flood, 334)["code"], "throttled");
}

#[test]
fn rejoining_does_not_refill_the_budget() {
    let mut bus = bus(Limits::default());
    let first = join(&mut bus, "quiet", json!({}));
    drain(&mut bus, first);
    for _ in 0..3 {
        ask(&mut bus, first, 0);
    }
    bus.leave(first);
    let again = join(&mut bus, "quiet", json!({}));
    drain(&mut bus, again);
    assert_eq!(ask(&mut bus, again, 0)["code"], "throttled");
}

#[test]
fn a_refused_signal_leaves_the_stage_alone() {
    let mut bus = bus(Limits { rate: Rate(1000), ..Limits::default() });
    let id = talker(&mut bus);
    for _ in 0..64 {
        answer(&mut bus, id, 1, 0);
    }
    let put = json!({"t":"say","topic":"stage.put","re":1,"body":{"id":"ghost","kind":"text"}});
    bus.frame(id, &put.to_string(), Now::at(0));
    assert_eq!(drain(&mut bus, id).0.pop().unwrap()["code"], "loop");
    let face = join(&mut bus, "face", json!({"hear":["stage.**"],"stage":true}));
    assert!(!drain(&mut bus, face).0[1]["props"].to_string().contains("ghost"));
}

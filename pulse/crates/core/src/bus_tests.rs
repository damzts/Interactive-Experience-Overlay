//! Protocol rules, driven through frames exactly as a node would send them.

use crate::bus::{Bus, Limits, Next, SessionId, Trust};
use crate::{
    clock::Now,
    pass::{Pass, Passes},
    rate::Rate,
};
use serde_json::{Value, json};
use std::sync::Arc;

const PASSES: &str = r#"
pass = [
  { who = "world", key = "k", role = "world", hear = ["stage.**"] },
  { who = "node", key = "k", say = ["**"], hear = ["**"] },
  { who = "reader", key = "k", hear = ["**"] },
  { who = "other", key = "k", say = ["stage.**"] },
  { who = "admin", key = "k", say = ["stage.**"], stage_admin = true },
  { who = "quiet", key = "k", rate = "3/s", say = ["quiet.**"], hear = ["quiet.**"] },
]
"#;

fn passes_of(text: &str) -> Passes {
    #[derive(serde::Deserialize)]
    struct File {
        pass: Vec<Pass>,
    }
    Passes::new(toml::from_str::<File>(text).unwrap().pass)
}

fn bus(limits: Limits) -> Bus {
    bus_with(PASSES, limits)
}

fn bus_with(passes: &str, limits: Limits) -> Bus {
    Bus::new(passes_of(passes), limits, "boot-1".into())
}

fn join(bus: &mut Bus, who: &str, extra: Value) -> SessionId {
    try_join(bus, who, extra).unwrap_or_else(|f| panic!("refused: {f}"))
}

fn try_join(bus: &mut Bus, who: &str, extra: Value) -> Result<SessionId, Value> {
    let mut j = json!({"t":"join","v":1,"who":who,"key":"k"});
    j.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    bus.join(&j.to_string(), Trust::Key, Arc::new(|| {}), Now::at(0)).map_err(|f| serde_json::from_str(&f).unwrap())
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

fn small() -> Limits {
    Limits { queue: 4, rate: Rate(1000), ..Limits::default() }
}

#[test]
fn a_slow_node_is_told_it_lagged_and_closed() {
    let mut bus = bus(small());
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
    let mut bus = bus(small());
    let talker = join(&mut bus, "node", json!({}));
    let quiet = join(&mut bus, "quiet", json!({"hear":["quiet.**"]}));
    drain(&mut bus, quiet);
    for _ in 0..100 {
        say(&mut bus, talker, "noisy.x", json!({}));
    }
    assert_eq!(drain(&mut bus, quiet), (vec![], false));
}

#[test]
fn a_slow_page_gets_a_fresh_picture_instead_of_the_backlog() {
    let mut bus = bus(small());
    let talker = join(&mut bus, "node", json!({}));
    let world = join(&mut bus, "world", json!({"hear":["stage.**"]}));
    drain(&mut bus, world);
    for i in 0..5 {
        say(&mut bus, talker, "stage.put", json!({"id":format!("p{i}"),"kind":"text"}));
    }
    let (frames, closed) = drain(&mut bus, world);
    assert!(!closed);
    assert_eq!([&frames[0]["t"], &frames[1]["t"]], ["reset", "stage"]);
    assert_eq!(frames[1]["n"], 5);
}

#[test]
fn join_catch_up_does_not_count_as_lag() {
    let mut bus = bus(small());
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
    let mut bus = bus(small());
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
    let id = join(&mut bus, "world", json!({"hear":["stage.**"],"resume":{"epoch":epoch,"n":n}}));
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
    let mut bus = bus(small());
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
    let id = join(&mut bus, "reader", json!({"hear":["**"],"stage":true,"resume":{"epoch":"boot-1","n":0}}));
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

/// Signals enough to push every body before them out of the log.
fn flood(bus: &mut Bus, id: SessionId, count: usize) {
    for _ in 0..count {
        say(bus, id, "other.x", json!({}));
    }
    drain(bus, id);
}

fn fast() -> Limits {
    Limits { rate: Rate(1_000_000), ..Limits::default() }
}

#[test]
fn an_answer_to_a_signal_that_left_the_log_keeps_its_root_and_depth() {
    let mut bus = bus(fast());
    let id = talker(&mut bus);
    assert_eq!(answer(&mut bus, id, 1, 0)["t"], "ack");
    let ear = join(&mut bus, "quiet", json!({"hear":["quiet.**"]}));
    // Two minutes at 1,000 a second: a model call that waited for another one.
    flood(&mut bus, id, 120_000);
    drain(&mut bus, ear);
    assert_eq!(answer(&mut bus, id, 2, 120_000)["t"], "ack");
    let late = &drain(&mut bus, ear).0[0];
    assert_eq!((&late["re"], &late["root"], &late["depth"]), (&json!(2), &json!(1), &json!(2)));
}

#[test]
fn the_loop_limits_hold_for_a_cause_that_left_the_log() {
    let mut deep = bus(fast());
    let id = talker(&mut deep);
    for re in 1..=8 {
        answer(&mut deep, id, re, 0);
    }
    flood(&mut deep, id, 5_000);
    assert_eq!(answer(&mut deep, id, 9, 0)["code"], "loop");

    let mut wide = bus(fast());
    let id = talker(&mut wide);
    flood(&mut wide, id, 5_000);
    for _ in 0..64 {
        assert_eq!(answer(&mut wide, id, 1, 0)["t"], "ack");
    }
    assert_eq!(answer(&mut wide, id, 1, 0)["code"], "loop");
}

#[test]
fn what_is_remembered_of_a_cause_is_bounded_and_resume_needs_the_body() {
    let mut bus = bus(fast());
    let id = talker(&mut bus);
    flood(&mut bus, id, 5_000);
    let late = join(&mut bus, "quiet", json!({"hear":["quiet.**"],"resume":{"epoch":"boot-1","n":0}}));
    assert_eq!(types(&drain(&mut bus, late).0), ["ready", "reset"]);
    flood(&mut bus, id, 135_000);
    assert_eq!(answer(&mut bus, id, 1, 0)["code"], "bad_ref");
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
    bus.leave(first, Now::at(0));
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
    let world = join(&mut bus, "world", json!({"hear":["stage.**"],"stage":true}));
    assert!(!drain(&mut bus, world).0[1]["props"].to_string().contains("ghost"));
}

fn put(bus: &mut Bus, id: SessionId, body: Value) -> Value {
    bus.frame(id, &json!({"t":"say","topic":"stage.put","body":body,"ref":"r"}).to_string(), Now::at(0));
    drain(bus, id).0.pop().unwrap()
}

/// The stage as a page joining now would see it.
fn picture(bus: &mut Bus) -> Vec<Value> {
    let id = join(bus, "world#look", json!({"hear":["stage.**"],"stage":true}));
    let props = drain(bus, id).0[1]["props"].as_array().unwrap().clone();
    bus.leave(id, Now::at(0));
    props
}

fn ids(props: &[Value]) -> Vec<&str> {
    props.iter().map(|p| p["id"].as_str().unwrap()).collect()
}

fn writers(bus: &mut Bus) -> [SessionId; 3] {
    ["node", "other", "admin"].map(|who| {
        let id = join(bus, who, json!({}));
        drain(bus, id);
        id
    })
}

#[test]
fn only_the_owner_or_an_admin_may_touch_a_prop() {
    let mut bus = bus(Limits::default());
    let [node, other, admin] = writers(&mut bus);
    put(&mut bus, node, json!({"id":"a","kind":"text"}));
    assert_eq!(picture(&mut bus)[0]["owner"], "node");
    assert_eq!(put(&mut bus, other, json!({"id":"a","kind":"text"}))["code"], "denied");
    say(&mut bus, other, "stage.remove", json!({"id":"a"}));
    assert_eq!(drain(&mut bus, other).0.pop().unwrap()["code"], "denied");
    assert_eq!(put(&mut bus, admin, json!({"id":"a","kind":"text","props":{"text":"x"}}))["t"], "ack");
    assert_eq!(picture(&mut bus)[0]["owner"], "node", "an edit does not take ownership");
}

#[test]
fn clear_removes_only_what_the_sender_owns_and_says_which() {
    let mut bus = bus(Limits::default());
    let [node, other, admin] = writers(&mut bus);
    put(&mut bus, node, json!({"id":"a","kind":"text"}));
    put(&mut bus, other, json!({"id":"b","kind":"text"}));
    let world = join(&mut bus, "world", json!({"hear":["stage.**"]}));
    drain(&mut bus, world);
    say(&mut bus, node, "stage.clear", json!({}));
    assert_eq!(drain(&mut bus, world).0[0]["body"], json!({"ids":["a"]}));
    assert_eq!(ids(&picture(&mut bus)), ["b"]);
    say(&mut bus, admin, "stage.clear", json!({}));
    assert!(picture(&mut bus).is_empty());
}

#[test]
fn null_unsets_a_key() {
    let mut bus = bus(Limits::default());
    let [node, ..] = writers(&mut bus);
    put(&mut bus, node, json!({"id":"a","kind":"text","props":{"x":1,"color":"#fff"}}));
    put(&mut bus, node, json!({"id":"a","kind":"text","props":{"color":null}}));
    assert_eq!(picture(&mut bus)[0]["props"], json!({"x":1}));
}

#[test]
fn the_snapshot_is_in_the_order_of_the_first_put() {
    let mut bus = bus(Limits::default());
    let [node, ..] = writers(&mut bus);
    for id in ["b", "c", "a"] {
        put(&mut bus, node, json!({"id":id,"kind":"text"}));
    }
    put(&mut bus, node, json!({"id":"b","kind":"text","props":{"x":2}}));
    assert_eq!(ids(&picture(&mut bus)), ["b", "c", "a"]);
}

#[test]
fn the_stage_is_bounded() {
    let mut bus = bus(Limits { rate: Rate(1000), ..Limits::default() });
    let [node, ..] = writers(&mut bus);
    let big = "x".repeat(16 * 1024);
    assert_eq!(put(&mut bus, node, json!({"id":"a","kind":"text","props":{"text":big}}))["code"], "bad_body");
    for i in 0..256 {
        assert_eq!(put(&mut bus, node, json!({"id":format!("p{i}"),"kind":"text"}))["t"], "ack");
    }
    assert_eq!(put(&mut bus, node, json!({"id":"one-more","kind":"text"}))["code"], "bad_body");
    assert_eq!(put(&mut bus, node, json!({"id":"p0","kind":"text"}))["t"], "ack", "editing is still fine");
}

#[test]
fn images_only_load_from_the_hub() {
    let mut bus = bus(Limits::default());
    let [node, ..] = writers(&mut bus);
    let mut src = |s: &str| put(&mut bus, node, json!({"id":"i","kind":"anything","props":{"src":s}}));
    for bad in ["https://evil.example/x.png", "//evil.example/x.png", "/media/../secret", "/ws", "data:,x"] {
        assert_eq!(src(bad)["code"], "bad_body", "{bad}");
    }
    assert_eq!(src("/media/cat.png")["t"], "ack");
    assert_eq!(src("/cue/abc.png")["t"], "ack");
}

#[test]
fn a_kind_with_a_vet_is_on_stage_only_if_that_agrees() {
    let mut bus = bus(Limits::default());
    bus.vet("lamp", |props| props.contains_key("lit").then_some(()).ok_or("is it lit?".into()));
    let [node, ..] = writers(&mut bus);
    let mut lamp = |kind: &str, props: Value| put(&mut bus, node, json!({"id":kind,"kind":kind,"props":props}));
    let refused = lamp("lamp", json!({}));
    assert_eq!((&refused["code"], &refused["why"]), (&json!("bad_body"), &json!("is it lit?")));
    assert_eq!(lamp("lamp", json!({"lit": true}))["t"], "ack");
    assert_eq!(lamp("lamp", json!({"lit": null}))["code"], "bad_body", "what is left counts, not what was sent");
    assert_eq!(lamp("other", json!({}))["t"], "ack");
}

#[test]
fn the_hub_expires_props_even_when_every_node_is_behind() {
    let mut bus = bus(small());
    let node = join(&mut bus, "node", json!({"hear":["stage.**"]}));
    say(&mut bus, node, "stage.put", json!({"id":"a","kind":"text","ttl_ms":100}));
    assert_eq!(picture(&mut bus)[0]["expires_at"], 100);
    // Never drained: the node is as far behind as it can be.
    for _ in 0..20 {
        say(&mut bus, node, "stage.put", json!({"id":"b","kind":"text"}));
    }
    bus.expire(Now::at(99));
    assert_eq!(ids(&picture(&mut bus)), ["a", "b"]);
    bus.expire(Now::at(100));
    assert_eq!(ids(&picture(&mut bus)), ["b"]);
}

#[test]
fn expiry_is_a_signal_from_the_hub_and_null_cancels_it() {
    let mut bus = bus(Limits::default());
    let [node, ..] = writers(&mut bus);
    put(&mut bus, node, json!({"id":"a","kind":"text","ttl_ms":100}));
    put(&mut bus, node, json!({"id":"keep","kind":"text","ttl_ms":100}));
    put(&mut bus, node, json!({"id":"keep","kind":"text","ttl_ms":null}));
    let world = join(&mut bus, "world", json!({"hear":["stage.**"]}));
    drain(&mut bus, world);
    bus.expire(Now::at(100));
    let frames = drain(&mut bus, world).0;
    assert_eq!(
        (&frames[0]["topic"], &frames[0]["from"], &frames[0]["body"]["id"]),
        (&json!("stage.remove"), &json!("hub"), &json!("a"))
    );
    assert_eq!(frames.len(), 1);
}

#[test]
fn a_name_is_connected_once() {
    let mut bus = bus(Limits::default());
    let first = join(&mut bus, "node", json!({}));
    assert_eq!(try_join(&mut bus, "node", json!({})).unwrap_err()["code"], "denied");
    bus.leave(first, Now::at(0));
    join(&mut bus, "node", json!({}));
}

#[test]
fn only_pages_may_run_extra_instances() {
    let mut bus = bus(Limits::default());
    join(&mut bus, "world", json!({}));
    join(&mut bus, "world#2", json!({}));
    assert!(try_join(&mut bus, "world#2", json!({})).is_err());
    assert!(try_join(&mut bus, "node#2", json!({})).is_err());
}

#[test]
fn names_are_plain_and_hub_is_taken() {
    let mut bus = bus_with("pass = [{ who = 'hub', key = 'k' }, { who = 'a b', key = 'k' }]", Limits::default());
    assert!(try_join(&mut bus, "hub", json!({})).is_err());
    assert!(try_join(&mut bus, "a b", json!({})).is_err());
}

#[test]
fn an_oversize_frame_ends_the_session() {
    let mut bus = bus(Limits::default());
    let id = join(&mut bus, "node", json!({}));
    drain(&mut bus, id);
    say(&mut bus, id, "quiet.x", json!("x".repeat(64 * 1024)));
    let (frames, closed) = drain(&mut bus, id);
    assert!(closed);
    assert_eq!(frames[0]["code"], "protocol");
    assert_eq!(bus.n(), 0);
}

const PEEKERS: &str = "pass = [
  { who = 'twitch', key = 'k', say = ['twitch.**'] },
  { who = 'lens', key = 'k', peek = ['twitch.chat'] },
  { who = 'both', key = 'k', hear = ['twitch.ping'], peek = ['twitch.**'] },
]";

/// Every body delivered to `id`, keyed by topic.
fn bodies(bus: &mut Bus, id: SessionId) -> Vec<(String, Value)> {
    let (frames, _) = drain(bus, id);
    let signals = frames.into_iter().filter(|f| f["t"] == "signal");
    signals.map(|f| (f["topic"].as_str().unwrap().into(), f["body"].clone())).collect()
}

#[test]
fn a_peeking_pass_learns_that_something_was_said_and_never_what() {
    let mut bus = bus_with(PEEKERS, Limits::default());
    let twitch = join(&mut bus, "twitch", json!({}));
    let lens = join(&mut bus, "lens", json!({"hear": ["twitch.chat"]}));
    say(&mut bus, twitch, "twitch.chat", json!({"text": "secret"}));
    assert_eq!(bodies(&mut bus, lens), [("twitch.chat".to_string(), Value::Null)]);

    // Catch-up after a resume is filtered the same way.
    bus.leave(lens, Now::at(0));
    let lens = join(&mut bus, "lens", json!({"hear": ["twitch.chat"], "resume": {"epoch": "boot-1", "n": 0}}));
    assert_eq!(bodies(&mut bus, lens), [("twitch.chat".to_string(), Value::Null)]);
}

#[test]
fn peeking_grants_nothing_beyond_itself() {
    let mut bus = bus_with(PEEKERS, Limits::default());
    let twitch = join(&mut bus, "twitch", json!({}));
    let lens = join(&mut bus, "lens", json!({"hear": ["twitch.**"]}));
    let (frames, _) = drain(&mut bus, lens);
    assert_eq!(frames[0]["denied"], json!(["twitch.**"]), "wider than the peek");

    // One subscription, two depths: full where the pass hears, envelope where it only peeks.
    let both = join(&mut bus, "both", json!({"hear": ["twitch.**"]}));
    say(&mut bus, twitch, "twitch.ping", json!(1));
    say(&mut bus, twitch, "twitch.chat", json!(2));
    let got = bodies(&mut bus, both);
    assert_eq!(got, [("twitch.ping".to_string(), json!(1)), ("twitch.chat".to_string(), Value::Null)]);
}

#[test]
fn only_a_page_that_hears_cues_is_audible() {
    let mut bus = bus_with(
        "pass = [{ who = 'node', key = 'k', hear = ['**'] }, \
         { who = 'world', role = 'world', key = 'k', hear = ['stage.**', 'cue.**'] }]",
        Limits::default(),
    );
    join(&mut bus, "node", json!({"hear":["cue.**"]}));
    join(&mut bus, "world", json!({"hear":["stage.**"]}));
    assert!(!bus.is_audible(), "a page with only the chat");
    let page = join(&mut bus, "world#2", json!({"hear":["stage.**","cue.**"]}));
    assert!(bus.is_audible());
    bus.leave(page, Now::at(0));
    assert!(!bus.is_audible());
}

/// The ids on stage, as somebody who joins now sees them.
fn on_stage(bus: &mut Bus, now: u64) -> Vec<String> {
    let watch = json!({"t":"join","v":1,"who":"world","key":"k","stage":true}).to_string();
    let id = bus.join(&watch, Trust::Key, Arc::new(|| {}), Now::at(now)).unwrap();
    let (frames, _) = drain(bus, id);
    bus.leave(id, Now::at(now));
    let props = frames.iter().find(|f| f["t"] == "stage").unwrap()["props"].as_array().unwrap().clone();
    props.iter().map(|p| p["id"].as_str().unwrap().into()).collect()
}

#[test]
fn what_a_program_put_on_stage_goes_when_it_stays_away() {
    let mut bus = bus(Limits { rejoin_ms: 100, ..Limits::default() });
    let (node, other) = (join(&mut bus, "node", json!({})), join(&mut bus, "other", json!({})));
    put(&mut bus, node, json!({"id": "a", "kind":"x"}));
    put(&mut bus, other, json!({"id": "b", "kind":"x"}));
    bus.leave(node, Now::at(0));
    bus.expire(Now::at(99));
    assert_eq!(on_stage(&mut bus, 99), ["a", "b"]);
    // It is back in time, and leaves again later.
    let node = join(&mut bus, "node", json!({}));
    bus.expire(Now::at(500));
    assert_eq!(on_stage(&mut bus, 500), ["a", "b"]);
    bus.leave(node, Now::at(500));
    bus.expire(Now::at(600));
    assert_eq!(on_stage(&mut bus, 600), ["b"], "and nothing of anybody else");
    let n = bus.n();
    bus.expire(Now::at(900));
    assert_eq!(bus.n(), n, "it is said once");
}

#[test]
fn what_a_program_shows_stays_if_it_is_back_before_its_old_link_is_gone() {
    let mut bus = bus(Limits { rejoin_ms: 100, ..small() });
    let old = join(&mut bus, "other", json!({}));
    // Too long a frame has the hub close the link, and then the name is free again.
    let long = json!({"t": "say", "topic": "stage.put", "body": "x".repeat(small().frame)}).to_string();
    bus.frame(old, &long, Now::at(0));
    let new = join(&mut bus, "other", json!({}));
    put(&mut bus, new, json!({"id": "a", "kind":"x"}));
    bus.leave(old, Now::at(10));
    bus.expire(Now::at(200));
    assert_eq!(on_stage(&mut bus, 200), ["a"]);
    bus.leave(new, Now::at(200));
    bus.expire(Now::at(300));
    assert_eq!(on_stage(&mut bus, 300), [""; 0]);
}

#[test]
fn a_pass_may_say_that_it_stays() {
    let passes = "pass = [{ who = 'node', key = 'k', say = ['stage.*'], keeps = true }, \
                  { who = 'world', role = 'world', key = 'k', hear = ['stage.**'] }]";
    let mut bus = bus_with(passes, Limits { rejoin_ms: 100, ..Limits::default() });
    let node = join(&mut bus, "node", json!({}));
    put(&mut bus, node, json!({"id": "a", "kind":"x"}));
    bus.leave(node, Now::at(0));
    bus.expire(Now::at(100_000));
    assert_eq!(on_stage(&mut bus, 100_000), ["a"]);
}

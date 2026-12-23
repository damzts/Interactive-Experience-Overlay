//! Protocol rules, driven through frames exactly as a node would send them.

use crate::bus::{Bus, Limits, Next, SessionId, Trust};
use crate::{clock::Now, config::Config, rate::Rate};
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

fn bus(limits: Limits) -> Bus {
    bus_with(PASSES, limits)
}

fn bus_with(passes: &str, limits: Limits) -> Bus {
    Bus::new(Config::parse(passes).unwrap().passes(), limits, "boot-1".into())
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

const SMALL: Limits = Limits { queue: 4, rate: Rate(1000), ..Limits::NONE };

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
fn a_slow_page_gets_a_fresh_picture_instead_of_the_backlog() {
    let mut bus = bus(SMALL);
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

const FAST: Limits = Limits { rate: Rate(1_000_000), ..Limits::NONE };

#[test]
fn an_answer_to_a_signal_that_left_the_log_keeps_its_root_and_depth() {
    let mut bus = bus(FAST);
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
    let mut deep = bus(FAST);
    let id = talker(&mut deep);
    for re in 1..=8 {
        answer(&mut deep, id, re, 0);
    }
    flood(&mut deep, id, 5_000);
    assert_eq!(answer(&mut deep, id, 9, 0)["code"], "loop");

    let mut wide = bus(FAST);
    let id = talker(&mut wide);
    flood(&mut wide, id, 5_000);
    for _ in 0..64 {
        assert_eq!(answer(&mut wide, id, 1, 0)["t"], "ack");
    }
    assert_eq!(answer(&mut wide, id, 1, 0)["code"], "loop");
}

#[test]
fn what_is_remembered_of_a_cause_is_bounded_and_resume_needs_the_body() {
    let mut bus = bus(FAST);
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
    bus.leave(id);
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
fn the_snapshot_is_ordered_by_z_then_first_put() {
    let mut bus = bus(Limits::default());
    let [node, ..] = writers(&mut bus);
    for (id, z) in [("late", 0), ("top", 5), ("early", 0)] {
        put(&mut bus, node, json!({"id":id,"kind":"text","z":z}));
    }
    put(&mut bus, node, json!({"id":"late","kind":"text","props":{"x":2}}));
    assert_eq!(ids(&picture(&mut bus)), ["late", "early", "top"]);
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
    let mut src = |s: &str| put(&mut bus, node, json!({"id":"i","kind":"image","props":{"src":s}}));
    for bad in ["https://evil.example/x.png", "//evil.example/x.png", "/media/../secret", "/ws", "data:,x"] {
        assert_eq!(src(bad)["code"], "bad_body", "{bad}");
    }
    assert_eq!(src("/media/cat.png")["t"], "ack");
    assert_eq!(src("/cue/abc.png")["t"], "ack");
}

#[test]
fn a_theme_is_a_known_name_because_it_becomes_an_address() {
    let mut bus = bus(Limits::default());
    let [node, ..] = writers(&mut bus);
    let mut theme = |props: Value| put(&mut bus, node, json!({"id":"t","kind":"theme","props":props}));
    for bad in [json!({"name":"../world"}), json!({"name":"neon"}), json!({"name":1}), json!({})] {
        assert_eq!(theme(bad.clone())["code"], "bad_body", "{bad}");
    }
    assert_eq!(theme(json!({"name":"signal-ghost"}))["t"], "ack");
}

#[test]
fn the_hub_expires_props_even_when_every_node_is_behind() {
    let mut bus = bus(SMALL);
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
    bus.leave(first);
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
    bus.leave(lens);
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
fn a_prop_keeps_its_area_and_an_unknown_one_is_refused() {
    let mut bus = bus(Limits::NONE);
    let node = join(&mut bus, "node", json!({}));
    drain(&mut bus, node);
    say(&mut bus, node, "stage.put", json!({"id":"a","kind":"text","area":"chat"}));
    say(&mut bus, node, "stage.put", json!({"id":"a","kind":"text","props":{"text":"x"}}));
    say(&mut bus, node, "stage.put", json!({"id":"b","kind":"text"}));
    say(&mut bus, node, "stage.put", json!({"id":"a","kind":"text","area":"cellar"}));
    assert_eq!(drain(&mut bus, node).0.pop().unwrap()["code"], "bad_body");
    let world = join(&mut bus, "world", json!({"hear":["stage.**"],"stage":true}));
    let (frames, _) = drain(&mut bus, world);
    let areas: Vec<_> = frames[1]["props"].as_array().unwrap().iter().map(|p| p["area"].clone()).collect();
    assert_eq!(areas, ["chat", "world"]);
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
    bus.leave(page);
    assert!(!bus.is_audible());
}

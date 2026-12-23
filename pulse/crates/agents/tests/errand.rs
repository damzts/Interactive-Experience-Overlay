use anthropic::{
    RequestOptions,
    transport::{TransportError, TransportErrorKind, mock::MockHttpClient},
};
use pulse_agents::{ErrandNode, Known, Past, ResponderNode, budget::Budget};
use pulse_core::{
    cast::{Cast, Persona, Shared},
    config::{Errand, Responder},
};
use pulse_link::{Node, Out, steady_ms};
use pulse_persona::MouthNode;
use pulse_wire::Signal;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};

fn config(token: &str) -> Errand {
    let agents = json!({
        "coder": {"description": "Changes code.", "instructions": "Be brief.", "skills": ["skills/dev", "pdf"], "effort": "high"},
        "reviewer": {"description": "Reports defects.", "opens": ["issue"], "model": "haiku", "max_usd": 2.0},
    });
    let errand = json!({"github_token": token, "repo": "https://github.com/o/r", "base": "dev", "max_usd_per_day": 6.0, "agents": agents});
    serde_json::from_value(errand).unwrap()
}

/// A folder like the one `pulse.toml` is in, with one skill.
fn home(name: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("errand-{name}"));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("skills/dev")).unwrap();
    std::fs::write(home.join("skills/dev/SKILL.md"), "---\nname: dev\ndescription: d\n---\n").unwrap();
    home
}

fn node(api: &MockHttpClient, token: &str, home: &Path) -> ErrandNode {
    // No retries, as the hub builds it.
    let client = api.client().with_options(RequestOptions::new().max_retries(0));
    ErrandNode::new(config(token), &["forbidden".into()], Some(client), home).unwrap().coded(|| "4711".into())
}

/// What the host asks for, as the gate passes it on.
fn asks(cmd: &str, args: &str) -> Signal {
    let body = json!({"cmd": cmd, "args": args});
    Signal { n: 1, at: 0, topic: "host.cmd".into(), from: "host-gate".into(), re: None, root: 1, depth: 0, body }
}

fn cmd(node: &mut ErrandNode, out: &mut Out, cmd: &str, args: &str) {
    node.on_signal(&asks(cmd, args), out);
}

/// The lines in `out` that the mouth refuses, and why.
fn unsaid(mouth: &mut MouthNode, out: &mut Out) -> Vec<Value> {
    let mut heard = Out::new(None);
    for (topic, body, re) in out.drain() {
        let sig = Signal { n: 2, at: 0, topic, from: "errand-runner".into(), re, root: 1, depth: 1, body };
        mouth.on_signal(&sig, &mut heard);
    }
    heard.drain().into_iter().filter(|(topic, ..)| topic == "persona.done").map(|(_, body, _)| body).collect()
}

/// Lets calls finish. `now` decides whether another poll is due.
async fn run(node: &mut ErrandNode, out: &mut Out, now: u64) {
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        node.on_tick(now, out);
    }
}

/// Topics said, with a line's text in place of the offer topic and a card's tone, text and note
/// in place of the stage's. A card that is only renewed is left out.
fn said(out: &mut Out) -> Vec<String> {
    out.drain()
        .into_iter()
        .map(|(topic, body, _)| match body["text"].as_str() {
            Some(text) => text.to_string(),
            None if topic == "stage.put" => {
                let card = &body["props"];
                format!("[{}] {} / {}", card["tone"], card["text"], card["note"]).replace('"', "")
            }
            None => topic,
        })
        .fold(vec![], |mut all, line| {
            if !line.starts_with('[') || !all.contains(&line) {
                all.push(line);
            }
            all
        })
}

const AT: &str = "2026-01-01T00:00:00Z";

fn session(id: &str, cents: &str) -> String {
    let agent = json!({"id": "agent_1", "type": "agent", "name": "n", "model": {"id": "claude-opus-5-6"}, "mcp_servers": [],
        "skills": [], "tools": [], "version": 1, "description": null, "system": null, "multiagent": null});
    json!({"id": id, "type": "session", "status": "running", "agent": agent, "environment_id": "env_1", "metadata": {},
        "outcome_evaluations": [], "resources": [], "stats": {}, "usage": {"list_cost": {"amount": cents, "currency": "USD"}}, "vault_ids": [], "title": null,
        "archived_at": null, "deployment_id": null, "created_at": AT, "updated_at": AT})
    .to_string()
}

fn agent(id: &str) -> String {
    json!({"id": id, "type": "agent", "name": "n", "model": {"id": "claude-opus-5-6"}, "mcp_servers": [],
        "metadata": {}, "skills": [], "tools": [], "version": 1, "created_at": AT, "updated_at": AT})
    .to_string()
}

fn environment() -> String {
    let packages = json!({"apt": [], "cargo": [], "gem": [], "go": [], "npm": [], "pip": []});
    let network =
        json!({"type": "limited", "allow_mcp_servers": true, "allow_package_managers": true, "allowed_hosts": []});
    let config = json!({"type": "cloud", "networking": network, "packages": packages});
    json!({"id": "env_1", "type": "environment", "name": "n", "config": config, "metadata": {}, "created_at": AT, "updated_at": AT}).to_string()
}

fn vault() -> String {
    json!({"id": "vlt_1", "type": "vault", "display_name": "n", "metadata": {}, "created_at": AT, "updated_at": AT})
        .to_string()
}

fn skill() -> String {
    json!({"id": "skill_1", "type": "skill", "display_name": "dev", "latest_version_id": "1",
        "source": {"type": "custom"}, "created_at": AT, "updated_at": AT})
    .to_string()
}

/// Everything the first errand for the coder makes, in order.
fn made(api: &MockHttpClient) {
    let auth = json!({"type": "static_bearer", "mcp_server_url": "u"});
    let credential = json!({"id": "vcrd_1", "type": "vault_credential", "vault_id": "vlt_1", "metadata": {},
        "auth": auth, "created_at": AT, "updated_at": AT});
    api.push_json(200, environment())
        .push_json(200, vault())
        .push_json(200, credential.to_string())
        .push_json(200, skill())
        .push_json(200, agent("agent_1"))
        .push_json(200, session("sesn_1", "0"));
}

/// A model's choice of agent.
fn picks(name: &str) -> String {
    json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "claude-haiku-5-5", "stop_reason": "end_turn",
        "stop_sequence": null, "usage": {"input_tokens": 100, "output_tokens": 10},
        "content": [{"type": "text", "text": json!({"agent": name}).to_string()}]})
    .to_string()
}

fn events(list: Value) -> String {
    json!({"data": list, "next_page": null}).to_string()
}

fn idle(reason: Value) -> Value {
    json!({"id": "e9", "type": "session.status_idle", "stop_reason": reason})
}

#[tokio::test]
async fn nothing_is_sent_until_the_code_is_repeated() {
    let api = MockHttpClient::new();
    let mut runner = node(&api, "ghp_x", &home("code"));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "confirm", "4711");
    cmd(&mut runner, &mut out, "errand", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "0000");
    cmd(&mut runner, &mut out, "confirm", "0001");
    cmd(&mut runner, &mut out, "confirm", "0002");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert_eq!(lines.last().map(String::as_str), Some("I dropped that errand."), "{lines:?}");
    assert!(api.requests().is_empty());

    let mut tokenless = node(&api, "", &home("tokenless"));
    cmd(&mut tokenless, &mut out, "errand", "fix it");
    cmd(&mut tokenless, &mut out, "confirm", "4711");
    run(&mut tokenless, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out), ["I can't run errands yet. Check the console."]);
    assert!(api.requests().is_empty());
}

#[tokio::test]
async fn without_confirm_it_starts_at_once_and_the_limits_stay() {
    let api = MockHttpClient::new();
    let quick = |day: f64, name: &str| {
        let mut config = config("ghp_x");
        (config.confirm, config.max_usd_per_day) = (false, day);
        ErrandNode::new(config, &[], Some(api.client()), &home(name)).unwrap()
    };
    let mut out = Out::new(None);
    let mut poor = quick(0.01, "poor");
    cmd(&mut poor, &mut out, "errand", "coder, fix the readme");
    run(&mut poor, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out), ["The errand budget for today is used up."]);
    assert!(api.requests().is_empty());

    made(&api);
    let mut named = quick(6.0, "named");
    cmd(&mut named, &mut out, "errand", "coder, fix the readme");
    run(&mut named, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"The coder is on it.".into()) && !lines.iter().any(|l| l.contains("code is")), "{lines:?}");

    api.push_json(200, picks("coder"));
    made(&api);
    let mut chosen = quick(6.0, "chosen");
    cmd(&mut chosen, &mut out, "errand", "fix the readme");
    run(&mut chosen, &mut out, steady_ms()).await;
    assert!(said(&mut out).contains(&"The coder is on it.".into()), "also when a model chose the agent");
}

#[test]
fn an_errand_is_told_by_one_persona_and_the_next_by_another() {
    let mut config = config("t");
    config.who = vec!["ene".to_string(), "kaz".into()].into();
    let mut runner = ErrandNode::new(config, &[], Some(MockHttpClient::new().client()), &home("turns")).unwrap();
    let mut by = |to: Value| {
        let mut out = Out::new(None);
        for (cmd, args) in [("errand", "coder, fix it"), ("confirm", "no"), ("cancel", "")] {
            let body = json!({"cmd": cmd, "args": args, "to": if cmd == "errand" { to.clone() } else { Value::Null }});
            let (topic, from) = ("host.cmd".into(), "host-gate".into());
            runner.on_signal(&Signal { n: 1, at: 0, topic, from, re: None, root: 1, depth: 0, body }, &mut out);
        }
        out.drain().into_iter().map(|(_, body, _)| body["persona"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    assert_eq!(by(Value::Null), ["ene"; 3]);
    assert_eq!(by(Value::Null), ["kaz"; 3]);
    assert_eq!(by(json!("ana")), ["ana"; 3], "whoever the host told");
    assert_eq!(by(Value::Null), ["ene"; 3]);
}

#[tokio::test]
async fn a_confirmed_errand_asks_for_the_host_and_finishes() {
    let api = MockHttpClient::new();
    made(&api);
    let home = home("flow");
    let mut runner = node(&api, "ghp_secret", &home);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4 7 1 1");
    let question = json!({"question": "Tabs or spaces in main.rs?", "on_stream": "Tabs or spaces?"});
    api.push_json(
        200,
        events(json!([
            idle(json!({"type": "requires_action", "event_ids": ["call_1"]})),
            {"id": "call_1", "type": "agent.custom_tool_use", "name": "ask_owner", "input": question},
        ])),
    )
    .push_json(200, session("sesn_1", "10"));
    let start = steady_ms();
    run(&mut runner, &mut out, start).await;
    assert_eq!(
        said(&mut out),
        [
            "Errand ready for the coder. The code is on your screen.",
            "[working] fix the readme / starting",
            "errand.start",
            "[working] fix the readme / working",
            "The coder is on it.",
            "errand.need",
            "The coder asks: Tabs or spaces?",
            "[asks] Tabs or spaces? / waiting for an answer",
        ]
    );

    let requests = api.requests();
    assert!(!requests[3].body.is_empty(), "the skill's files are uploaded");
    let (sent, hired) = (requests[0].json(), requests[4].json());
    assert_eq!(sent["config"]["networking"]["type"], "limited");
    let tools = hired["tools"].to_string();
    assert!(tools.contains("create_pull_request") && !tools.contains("merge") && !tools.contains("issue_read"));
    assert!(!hired.to_string().contains("ghp_secret"), "the agent never holds the token");
    assert_eq!(hired["description"], "Changes code.");
    assert!(hired["system"].as_str().unwrap().starts_with("You are the coder. Changes code. Be brief. "));
    assert_eq!(hired["model"]["effort"], "high");
    assert_eq!(
        (&hired["skills"][0]["skill_id"], &hired["skills"][1]["type"]),
        (&json!("skill_1"), &json!("anthropic"))
    );
    let begun = requests[5].json();
    assert_eq!(begun["budget"]["max_list_cost"]["amount"], "500");
    assert_eq!(begun["resources"][0]["checkout"]["name"], "dev");
    assert!(begun["initial_events"].to_string().contains("fix the readme"));

    api.push_json(200, json!({"data": []}).to_string());
    cmd(&mut runner, &mut out, "answer", "the second");
    run(&mut runner, &mut out, start).await;
    assert_eq!(said(&mut out), ["[working] fix the readme / working", "I passed that on."]);
    let reply = api.last_request().json();
    assert_eq!(reply["events"][0]["custom_tool_use_id"], "call_1");

    let report = "It is at https://github.com/o/r/pull/12\nON STREAM: The readme is fixed.";
    api.push_json(
        200,
        events(json!([
            idle(json!({"type": "end_turn"})),
            {"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": report}]},
        ])),
    )
    .push_json(200, session("sesn_1", "480"));
    run(&mut runner, &mut out, start + 20_000).await;
    assert_eq!(
        said(&mut out),
        [
            "[done] The readme is fixed.\\nIt is at pull request 12 / pull request 12",
            "errand.done",
            "Coder is done. The readme is fixed."
        ]
    );

    // The next one reuses everything, and may spend only what is left of the day's 6 dollars.
    let before = api.requests().len();
    api.push_json(200, session("sesn_2", "0")).push_json(200, events(json!([])));
    api.push_json(200, session("sesn_2", "0"));
    cmd(&mut runner, &mut out, "errand", "coder again");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, start + 40_000).await;
    let begun = api.requests()[before].json();
    assert_eq!((&begun["agent"], &begun["budget"]["max_list_cost"]["amount"]), (&json!("agent_1"), &json!("120")));

    // A restart follows the session that was running, and remembers what was spent.
    drop(runner);
    let mut runner = node(&api, "ghp_secret", &home);
    api.push_json(200, events(json!([idle(json!({"type": "budget_reached"}))])))
        .push_json(200, session("sesn_2", "121"));
    let mut out = Out::new(None);
    run(&mut runner, &mut out, start + 60_000).await;
    assert_eq!(said(&mut out), ["[failed] again / out of budget", "errand.failed", "The errand ran out of budget."]);
    cmd(&mut runner, &mut out, "errand", "coder once more");
    assert_eq!(said(&mut out), ["The errand budget for today is used up."]);
}

#[tokio::test]
async fn an_errand_that_names_nobody_goes_to_the_agent_that_fits() {
    let api = MockHttpClient::new();
    let mut runner = node(&api, "ghp_x", &home("pick"));
    let mut out = Out::new(None);
    api.push_json(200, picks("reviewer"));
    cmd(&mut runner, &mut out, "errand", "look for <bugs>");
    run(&mut runner, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out), ["Errand ready for the reviewer. The code is on your screen."]);
    let asked = api.last_request().json().to_string();
    assert!(asked.contains("reviewer: Reports defects.") && !asked.contains("<bugs>"), "{asked}");

    api.push_json(200, picks(""));
    cmd(&mut runner, &mut out, "errand", "make coffee");
    run(&mut runner, &mut out, steady_ms()).await;
    cmd(&mut runner, &mut out, "errand", "");
    let who = "Say who should do it, and what: coder, reviewer.";
    assert_eq!(said(&mut out), [who, who]);
}

fn kept(home: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(home.join("cache/errand.json")).unwrap()).unwrap()
}

#[tokio::test]
async fn what_was_under_way_when_it_stopped_counts_in_full() {
    let api = MockHttpClient::new();
    let home = home("cut-off");
    let mut out = Out::new(None);
    for spent in [5.0, 6.0] {
        let mut runner = node(&api, "ghp_x", &home);
        cmd(&mut runner, &mut out, "errand", "coder, fix it");
        cmd(&mut runner, &mut out, "confirm", "4711");
        // It stops before it hears whether a session was made.
        drop(runner);
        node(&api, "ghp_x", &home);
        let sum: f64 = kept(&home)["spent"].as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).sum();
        assert_eq!(sum, spent);
    }
    out.drain();
    let mut runner = node(&api, "ghp_x", &home);
    cmd(&mut runner, &mut out, "errand", "coder, fix it");
    assert_eq!(said(&mut out), ["The errand budget for today is used up."]);
}

#[tokio::test]
async fn choosing_an_agent_is_counted_before_the_answer_comes() {
    let api = MockHttpClient::new();
    let home = home("choice");
    let mut runner = node(&api, "ghp_x", &home);
    let mut out = Out::new(None);
    let spent = || kept(&home)["spent"].as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).sum::<f64>();
    api.push_json(200, picks("reviewer"));
    cmd(&mut runner, &mut out, "errand", "look for bugs");
    assert!(spent() > 0.001, "{}", spent());
    run(&mut runner, &mut out, steady_ms()).await;
    // 100 tokens in and 10 out of Haiku.
    assert!((spent() - 0.000_015).abs() < 1e-12, "{}", spent());
}

#[tokio::test]
async fn an_errand_whose_cost_cannot_be_kept_does_not_start() {
    let api = MockHttpClient::new();
    let home = home("unkept");
    std::fs::write(home.join("cache"), "in the way").unwrap();
    let mut runner = node(&api, "ghp_x", &home);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out).last().unwrap(), "I can't start that. Check the console.");
    assert!(api.requests().is_empty());
}

#[test]
fn a_skill_that_is_not_there_is_found_at_start() {
    let home = home("skill");
    std::fs::remove_file(home.join("skills/dev/SKILL.md")).unwrap();
    let Err(why) = ErrandNode::new(config("t"), &[], None, &home) else { panic!("started") };
    assert!(why.contains("[errand.agents.coder]") && why.contains("skills/dev"), "{why}");
}

/// An errand for the coder that runs, with its limit of 5 dollars.
fn running(api: &MockHttpClient, name: &str, on: bool) -> (ErrandNode, Out) {
    made(api);
    let mut runner = node(api, "ghp_x", &home(name)).watched(on);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    (runner, out)
}

/// A session with tokens of every kind.
fn used(cents: Option<&str>) -> String {
    let mut session: Value = serde_json::from_str(&session("sesn_1", "0")).unwrap();
    let cost = cents.map(|cents| json!({"amount": cents, "currency": "USD"}));
    session["usage"] = json!({"input_tokens": 1, "cache_read_input_tokens": 20, "output_tokens": 7, "list_cost": cost,
        "cache_creation": {"ephemeral_5m_input_tokens": 300, "ephemeral_1h_input_tokens": 4000}});
    session.to_string()
}

fn does(kind: &str, name: &str) -> Value {
    let input = json!({"command": "echo hunter2", "file_path": "hunter2.rs"});
    json!({"id": "t1", "type": kind, "name": name, "mcp_server_name": "github", "input": input})
}

/// The bodies of every `claude.done`, and whether anything else of `claude.*` was said.
fn dones(all: &[(String, Value, Option<u64>)]) -> Vec<Value> {
    assert!(all.iter().all(|(topic, ..)| !topic.starts_with("claude.") || topic == "claude.done"), "{all:?}");
    all.iter().filter(|(topic, ..)| topic == "claude.done").map(|(_, body, _)| body.clone()).collect()
}

/// What the card says at the end.
fn note(all: &[(String, Value, Option<u64>)]) -> String {
    let card = all.iter().rev().find(|(topic, ..)| topic == "stage.put").unwrap();
    card.1["props"]["note"].as_str().unwrap().into()
}

#[tokio::test]
async fn the_card_shows_the_kind_of_step_and_its_cost_and_nothing_of_the_call() {
    let api = MockHttpClient::new();
    let steps = [
        (json!({"id": "t1", "type": "agent.thinking"}), "thinking"),
        (does("agent.tool_use", "bash"), "running a command"),
        (does("agent.tool_use", "read"), "reading files"),
        (does("agent.tool_use", "glob"), "reading files"),
        (does("agent.tool_use", "grep"), "reading files"),
        (does("agent.tool_use", "write"), "editing files"),
        (does("agent.tool_use", "edit"), "editing files"),
        (does("agent.tool_use", "hunter2"), "working"),
        (does("agent.mcp_tool_use", "create_pull_request"), "using GitHub"),
    ];
    let (mut runner, mut out) = running(&api, "steps", true);
    let mut now = steady_ms();
    for (event, words) in steps {
        // The newest event that tells counts, and an older one does not.
        let result = json!({"id": "r1", "type": "agent.tool_result", "tool_use_id": "t1", "content": [{"type": "text", "text": "hunter2"}]});
        let older = json!({"id": "t0", "type": "agent.thinking"});
        let run_on = json!({"id": "s1", "type": "session.status_running"});
        api.push_json(200, events(json!([result, event, older, run_on]))).push_json(200, used(Some("42")));
        run(&mut runner, &mut out, now).await;
        now += 20_000;
        let all = out.drain();
        assert_eq!(note(&all), format!("{words} · $0.42 of $5.00"));
        assert!(!format!("{all:?}").contains("hunter2") && !format!("{all:?}").contains("create_pull"), "{all:?}");
    }

    // A step from before a pause is over, and an unknown cost is not shown as zero.
    let paused = json!([{"id": "s1", "type": "session.status_running"}, does("agent.tool_use", "bash")]);
    api.push_json(200, events(paused)).push_json(200, used(None));
    run(&mut runner, &mut out, now).await;
    assert_eq!(note(&out.drain()), "working");
}

#[tokio::test]
async fn an_errand_nobody_may_follow_shows_no_step_and_no_cost() {
    let api = MockHttpClient::new();
    let (mut runner, mut out) = running(&api, "unwatched", false);
    let now = steady_ms();
    api.push_json(200, events(json!([does("agent.tool_use", "bash")]))).push_json(200, used(Some("42")));
    run(&mut runner, &mut out, now).await;
    let all = out.drain();
    assert_eq!((note(&all), dones(&all).len()), ("working".into(), 0));

    api.push_json(200, events(json!([idle(json!({"type": "budget_reached"}))]))).push_json(200, used(Some("500")));
    run(&mut runner, &mut out, now + 20_000).await;
    assert_eq!(
        said(&mut out),
        ["[failed] fix the readme / out of budget", "errand.failed", "The errand ran out of budget."]
    );
}

#[tokio::test]
async fn every_ending_says_once_what_was_used() {
    let message =
        json!({"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": "ON STREAM: Fixed."}]});
    let endings = [
        ("done", json!([idle(json!({"type": "end_turn"})), message]), Some("480"), 4.8),
        ("budget", json!([idle(json!({"type": "budget_reached"}))]), Some("501"), 5.01),
        ("failed", json!([{"id": "s1", "type": "session.status_terminated"}]), Some("0"), 0.0),
        // An unknown cost is charged at the whole limit.
        ("unknown", json!([{"id": "s1", "type": "session.status_terminated"}]), None, 5.0),
    ];
    for (name, list, cents, usd) in endings {
        let api = MockHttpClient::new();
        let (mut runner, mut out) = running(&api, &format!("end-{name}"), true);
        api.push_json(200, events(list)).push_json(200, used(cents));
        run(&mut runner, &mut out, steady_ms()).await;
        let expected = json!({"work": "errand", "model": "claude-opus-5-6", "input_tokens": 4321, "output_tokens": 7,
            "thinking_tokens": 0, "usd": usd});
        assert_eq!(dones(&out.drain()), [expected], "{name}");
    }

    let api = MockHttpClient::new();
    let (mut runner, mut out) = running(&api, "end-cancelled", true);
    cmd(&mut runner, &mut out, "cancel", "");
    api.push_json(200, json!({"data": []}).to_string()).push_json(200, used(Some("30")));
    run(&mut runner, &mut out, steady_ms()).await;
    let done = dones(&out.drain());
    assert_eq!((done.len(), &done[0]["usd"], &done[0]["input_tokens"]), (1, &json!(0.3), &json!(4321)));

    let api = MockHttpClient::new();
    let refused = json!({"type": "error", "error": {"type": "invalid_request_error", "message": "no"}});
    api.push_json(400, refused.to_string());
    let mut runner = node(&api, "ghp_x", &home("end-unstarted")).watched(true);
    cmd(&mut runner, &mut out, "errand", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    let expected =
        json!({"work": "errand", "model": "", "input_tokens": 0, "output_tokens": 0, "thinking_tokens": 0, "usd": 0.0});
    assert_eq!(dones(&out.drain()), [expected]);
}

#[tokio::test]
async fn choosing_an_agent_says_what_it_used_even_when_cancelled() {
    let api = MockHttpClient::new();
    let mut runner = node(&api, "ghp_x", &home("pick-watched")).watched(true);
    let mut out = Out::new(None);
    api.push_json(200, picks("reviewer")).push_json(200, picks("reviewer"));
    // The second begins while the first, though cancelled, is still under way.
    cmd(&mut runner, &mut out, "errand", "look for bugs");
    cmd(&mut runner, &mut out, "cancel", "");
    cmd(&mut runner, &mut out, "errand", "look again");
    run(&mut runner, &mut out, steady_ms()).await;
    let done = dones(&out.drain());
    assert_eq!(done.len(), 2);
    for done in done {
        assert_eq!((&done["work"], &done["model"]), (&json!("errand"), &json!("claude-haiku-5-5")));
        assert_eq!((&done["input_tokens"], &done["output_tokens"]), (&json!(100), &json!(10)));
        assert!(done["usd"].as_f64().unwrap() > 0.0);
    }
}

#[tokio::test]
async fn an_errand_kept_off_the_stream_still_shows_its_step_and_cost() {
    let api = MockHttpClient::new();
    made(&api);
    let mut config = config("ghp_x");
    config.on_stream = false;
    let runner = ErrandNode::new(config, &[], Some(api.client()), &home("private")).unwrap();
    let mut runner = runner.coded(|| "4711".into()).watched(true);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    api.push_json(200, events(json!([does("agent.tool_use", "edit")]))).push_json(200, used(Some("42")));
    run(&mut runner, &mut out, steady_ms()).await;
    let all = out.drain();
    assert_eq!(note(&all), "editing files · $0.42 of $5.00");
    assert!(!format!("{all:?}").contains("readme"), "{all:?}");
}

#[tokio::test]
async fn she_remembers_how_an_errand_ended_as_viewers_heard_it() {
    let report = "Secret detail in main.rs.\nON STREAM: The readme is fixed.";
    let done = json!([
        idle(json!({"type": "end_turn"})),
        {"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": report}]},
    ]);
    let failed = json!([{"id": "s1", "type": "session.status_terminated"}]);
    let endings = [
        (
            "done",
            "fix the readme",
            true,
            &done,
            "Coder is done. The readme is fixed. The errand for the coder was: fix the readme",
        ),
        (
            "failed",
            "fix the readme",
            true,
            &failed,
            "[session] The errand failed. Check the console. The errand for the coder was: fix the readme",
        ),
        ("denied", "fix the forbidden readme", true, &done, ""),
        ("private", "fix the readme", false, &done, ""),
    ];
    for (name, goal, on_stream, list, want) in endings {
        let api = MockHttpClient::new();
        made(&api);
        api.push_json(200, events(list.clone())).push_json(200, session("sesn_1", "1"));
        let home = home(&format!("remember-{name}"));
        let mut config = config("ghp_x");
        config.on_stream = on_stream;
        let runner = ErrandNode::new(config, &["forbidden".into()], Some(api.client()), &home).unwrap();
        let mut runner = runner.coded(|| "4711".into()).knowing(Known::new(Some(Past::open(&home, &[]))));
        let mut out = Out::new(None);
        cmd(&mut runner, &mut out, "errand", &format!("coder, {goal}"));
        cmd(&mut runner, &mut out, "confirm", "4711");
        run(&mut runner, &mut out, steady_ms()).await;
        assert_eq!(api.remaining(), 0, "{name}");
        // As after a restart.
        let block = Past::open(&home, &[]).block();
        assert_eq!((block.contains(want), block.is_empty()), (true, want.is_empty()), "{name}: {block}");
        assert!(!block.contains("Secret detail"), "{name}: {block}");
    }
}

#[tokio::test]
async fn an_errand_cut_off_while_starting_counts_all_it_was_allowed() {
    let (api, home) = (MockHttpClient::new(), home("cut"));
    let mut out = Out::new(None);
    // 5 of the day's 6 dollars, then the last one.
    for _ in 0..2 {
        let mut runner = node(&api, "ghp_x", &home);
        cmd(&mut runner, &mut out, "errand", "coder, fix it");
        cmd(&mut runner, &mut out, "confirm", "4711");
    }
    said(&mut out);
    cmd(&mut node(&api, "ghp_x", &home), &mut out, "errand", "coder, fix it");
    assert_eq!(said(&mut out), ["The errand budget for today is used up."]);

    std::fs::write(home.join("cache/errand.json"), "{").unwrap();
    cmd(&mut node(&api, "ghp_x", &home), &mut out, "errand", "coder, fix it");
    assert_eq!(said(&mut out), ["The errand budget for today is used up."], "damaged");
}

#[tokio::test]
async fn a_late_choice_of_agent_leaves_a_newer_errand_alone() {
    let api = MockHttpClient::new();
    api.push_json(200, picks("reviewer"));
    let mut runner = node(&api, "ghp_x", &home("late-pick"));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "fix the readme");
    cmd(&mut runner, &mut out, "errand", "coder, fix the tests");
    run(&mut runner, &mut out, steady_ms()).await;
    made(&api);
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"The coder is on it.".to_string()), "{lines:?}");
}

/// What the errands of `home` cost so far.
fn spent(home: &Path) -> f64 {
    kept(home)["spent"].as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).sum()
}

/// A runner that has done one errand for a cent, so that all it needs is there.
async fn seasoned(api: &MockHttpClient, home: &Path) -> (ErrandNode, Out) {
    made(api);
    api.push_json(200, events(json!([idle(json!({"type": "end_turn"}))]))).push_json(200, session("sesn_1", "1"));
    let (mut runner, mut out) = (node(api, "ghp_x", home), Out::new(None));
    start(&mut runner, &mut out).await;
    out.drain();
    assert_eq!((api.remaining(), spent(home)), (0, 0.01));
    (runner, out)
}

/// Each start is a minute after the last, so that a poll is due.
async fn start(runner: &mut ErrandNode, out: &mut Out) {
    static LATER: AtomicU64 = AtomicU64::new(0);
    cmd(runner, out, "errand", "coder, fix it");
    cmd(runner, out, "confirm", "4711");
    run(runner, out, steady_ms() + LATER.fetch_add(60_000, Relaxed)).await;
}

fn paths(api: &MockHttpClient, from: usize) -> Vec<String> {
    let path = |uri: String| uri.split("/v1/").last().unwrap().split('?').next().unwrap().to_string();
    api.requests()[from..].iter().map(|r| format!("{} {}", r.method, path(r.uri.to_string()))).collect()
}

#[tokio::test]
async fn an_errand_that_started_without_an_answer_is_found_and_can_be_cancelled() {
    let api = MockHttpClient::new();
    let home = home("lost");
    let (mut runner, mut out) = seasoned(&api, &home).await;
    api.push_error(TransportError::new(TransportErrorKind::Io, "reset"));
    // The list names it as the start did.
    let posted = api.clone();
    api.push_handler(move |_, _| {
        let title = posted.requests().iter().rev().find(|r| !r.body.is_empty()).unwrap().json()["title"].clone();
        let mut there: Value = serde_json::from_str(&session("sesn_2", "0")).unwrap();
        there["title"] = title;
        let other: Value = serde_json::from_str(&session("sesn_1", "0")).unwrap();
        let list = json!({"data": [other, there], "next_page": null}).to_string();
        async move { Ok(http::Response::builder().header("content-type", "application/json").body(list.into()).unwrap()) }
    });
    cmd(&mut runner, &mut out, "errand", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    cmd(&mut runner, &mut out, "cancel", "");
    api.push_json(200, json!({"data": []}).to_string()).push_json(200, session("sesn_2", "30"));
    let from = api.requests().len();
    run(&mut runner, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"errand.start".into()), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "The errand is cancelled.");
    assert_eq!(
        paths(&api, from),
        ["POST sessions", "GET sessions", "POST sessions/sesn_2/events", "GET sessions/sesn_2"]
    );
    assert!((spent(&home) - 0.31).abs() < 1e-9, "{}", spent(&home));
}

#[tokio::test(start_paused = true)]
async fn an_errand_that_may_have_started_counts_in_full() {
    for (kind, cost, line) in [
        (TransportErrorKind::Io, 5.0, "I don't know if the errand started. Check the console."),
        (TransportErrorKind::Connect, 0.0, "The errand did not start. Check the console."),
    ] {
        let api = MockHttpClient::new();
        let home = home(&format!("unclear-{cost}"));
        let (mut runner, mut out) = seasoned(&api, &home).await;
        api.push_error(TransportError::new(kind, "reset"));
        if cost > 0.0 {
            // It is not among the sessions, and then they cannot be read.
            let list = json!({"data": [], "next_page": null}).to_string();
            api.push_json(200, list).push_error(TransportError::new(TransportErrorKind::Io, "reset"));
            api.push_error(TransportError::new(TransportErrorKind::Io, "reset"));
        }
        start(&mut runner, &mut out).await;
        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        run(&mut runner, &mut out, steady_ms()).await;
        assert_eq!(said(&mut out).last().unwrap(), line);
        assert!((spent(&home) - 0.01 - cost).abs() < 1e-9, "{}", spent(&home));
        assert_eq!(api.remaining(), 0);
    }
}

#[tokio::test]
async fn what_was_deleted_in_the_console_is_made_again() {
    let missing = json!({"type": "error", "error": {"type": "not_found_error", "message": "no such thing"}});
    let missing = || missing.to_string();
    let api = MockHttpClient::new();
    let (mut runner, mut out) = seasoned(&api, &home("deleted")).await;

    // Only the sandbox.
    let from = api.requests().len();
    api.push_json(404, missing()).push_json(404, missing()).push_json(200, vault()).push_json(200, agent("agent_1"));
    api.push_json(200, skill()).push_json(200, environment()).push_json(200, session("sesn_2", "0"));
    api.push_json(200, events(json!([idle(json!({"type": "end_turn"}))]))).push_json(200, session("sesn_2", "1"));
    start(&mut runner, &mut out).await;
    assert!(said(&mut out).contains(&"The coder is on it.".into()));
    let asked = paths(&api, from);
    assert_eq!(asked[5..7], ["POST environments", "POST sessions"], "{asked:?}");

    // All of it, as with a key of another workspace.
    let from = api.requests().len();
    (0..5).for_each(|_| _ = api.push_json(404, missing()));
    made(&api);
    api.push_json(200, events(json!([idle(json!({"type": "end_turn"}))]))).push_json(200, session("sesn_1", "1"));
    start(&mut runner, &mut out).await;
    assert!(said(&mut out).contains(&"The coder is on it.".into()));
    assert_eq!(paths(&api, from).len(), 5 + 6 + 2);

    // All there, so it is not tried again.
    api.push_json(404, missing()).push_json(200, environment()).push_json(200, vault());
    api.push_json(200, agent("agent_1")).push_json(200, skill());
    start(&mut runner, &mut out).await;
    assert_eq!(said(&mut out).last().unwrap(), "The errand did not start. Check the console.");
    assert_eq!(api.remaining(), 0);
}

/// What is sent to the model when the host asks `kaz` something.
async fn asked_of_kaz(known: &Known, name: &str) -> String {
    let personas = vec![Persona::new("ene", "Ene", "a tease"), Persona::new("kaz", "Kaz", "a robot")];
    let cast = Cast::new(Shared { main: Some("ene".into()), ..Default::default() }, personas).unwrap();
    let api = MockHttpClient::new();
    api.push_json(200, picks(""));
    let budget = Budget::open(5.0, &home(&format!("ask-{name}")), "responder");
    let node = ResponderNode::new(Responder::default(), &cast, Some(api.client()), budget);
    let mut node = node.knowing(known.clone());
    let body = json!({"cmd": "talk", "args": "how is the errand going?", "to": "kaz"});
    let sig =
        Signal { n: 1, at: 0, topic: "host.cmd".into(), from: "host-gate".into(), re: None, root: 1, depth: 0, body };
    node.on_signal(&sig, &mut Out::new(None));
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        if !api.requests().is_empty() {
            break;
        }
    }
    let request = api.last_request().json();
    assert_eq!(
        request["system"].to_string().contains("<errand>"),
        request["messages"].to_string().contains("<errand>")
    );
    request["messages"][0]["content"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| request["messages"][0]["content"][0]["text"].as_str().unwrap().into())
}

#[tokio::test]
async fn every_persona_knows_the_errand_while_it_runs_and_after() {
    let api = MockHttpClient::new();
    let known = Known::default();
    let (runner, mut out) = running(&api, "known", false);
    let mut runner = runner.knowing(known.clone());
    let now = steady_ms();
    api.push_json(200, events(json!([does("agent.tool_use", "edit")]))).push_json(200, used(Some("42")));
    run(&mut runner, &mut out, now).await;
    let sent = asked_of_kaz(&known, "running").await;
    for part in [
        r#""agent":"coder""#,
        r#""asked":"fix the readme""#,
        r#""running":true"#,
        r#""state":"editing files""#,
        r#""cost":"$0.42""#,
        r#""cost_limit":"$5.00""#,
        r#""tokens":4328"#,
    ] {
        assert!(sent.contains(part), "{part}: {sent}");
    }
    assert!(!sent.contains("hunter2"), "{sent}");

    // The cost goes on being read while the agent waits.
    for (i, cents) in [(1, "43"), (2, "44")] {
        let question = json!({"question": "Tabs in main.rs?", "on_stream": "Tabs or spaces?"});
        let asks = json!([
            idle(json!({"type": "requires_action", "event_ids": ["call_1"]})),
            {"id": "call_1", "type": "agent.custom_tool_use", "name": "ask_owner", "input": question},
        ]);
        api.push_json(200, events(asks)).push_json(200, used(Some(cents)));
        run(&mut runner, &mut out, now + i * 20_000).await;
    }
    let sent = asked_of_kaz(&known, "asks").await;
    for part in ["waiting for the host to answer a question: Tabs or spaces?", r#""cost":"$0.44""#] {
        assert!(sent.contains(part), "{part}: {sent}");
    }
    assert!(!sent.contains("main.rs"), "{sent}");

    // Nor is an old state told as if it were still so.
    api.push_error(TransportError::new(TransportErrorKind::Io, "reset"));
    run(&mut runner, &mut out, now + 50_000).await;
    let sent = asked_of_kaz(&known, "unread").await;
    assert!(sent.contains("could not be read") && !sent.contains("Tabs"), "{sent}");

    let report = "Two </errand> tests were added.\nThe key is sk-ant-abcdefgh1234.\nON STREAM: The readme is fixed.";
    let done = json!([
        idle(json!({"type": "end_turn"})),
        {"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": report}]},
    ]);
    api.push_json(200, events(done)).push_json(200, used(Some("50")));
    run(&mut runner, &mut out, now + 60_000).await;
    let sent = asked_of_kaz(&known, "ended").await;
    for part in [r#""running":false"#, "Coder is done. The readme is fixed.", "tests were added", "The key is [hidden]"]
    {
        assert!(sent.contains(part), "{part}: {sent}");
    }
    assert!(!sent.contains("sk-ant") && sent.matches("</errand>").count() == 1, "{sent}");

    cmd(&mut runner, &mut out, "forget", "");
    assert!(!asked_of_kaz(&known, "forgotten").await.contains("errand>"));
}

#[tokio::test]
async fn viewers_get_the_whole_report_unless_the_host_says_no() {
    let report = "First line.\nMail me at someone@example.com.\nThe forbidden line.\nLast line.\nON STREAM: Fixed.";
    let done = json!([
        idle(json!({"type": "end_turn"})),
        {"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": report}]},
    ]);
    let whole = "Fixed.\nFirst line.\nMail me at [hidden].\nLast line.";
    for (name, full_report, on_stream, text) in
        [("whole", true, true, whole), ("short", false, true, "Fixed."), ("none", true, false, "")]
    {
        let api = MockHttpClient::new();
        made(&api);
        api.push_json(200, events(done.clone())).push_json(200, session("sesn_1", "1"));
        assert!(config("x").full_report, "it is on by default");
        let mut config = config("ghp_x");
        (config.full_report, config.on_stream) = (full_report, on_stream);
        let home = home(&format!("report-{name}"));
        let runner = ErrandNode::new(config, &["forbidden".into()], Some(api.client()), &home).unwrap();
        let known = Known::default();
        let mut runner = runner.coded(|| "4711".into()).knowing(known.clone());
        let mut out = Out::new(None);
        cmd(&mut runner, &mut out, "errand", "coder, fix the readme");
        cmd(&mut runner, &mut out, "confirm", "4711");
        run(&mut runner, &mut out, steady_ms()).await;
        let all = out.drain();
        let card = &all.iter().rev().find(|(topic, ..)| topic == "stage.put").unwrap().1["props"];
        assert_eq!((card["text"].as_str(), card["scroll_seconds"].is_u64()), (Some(text), text == whole), "{name}");
        assert!(all.iter().all(|(_, body, _)| !body.to_string().contains("example.com")), "{name}: {all:?}");
        let sent = asked_of_kaz(&known, name).await;
        assert_eq!(sent.contains("Last line."), text == whole, "{name}: {sent}");
        assert_eq!(sent.contains("fix the readme"), on_stream, "{name}: {sent}");
    }
}

#[tokio::test]
async fn a_long_report_stays_until_it_has_gone_by() {
    let api = MockHttpClient::new();
    let (mut runner, mut out) = running(&api, "long", false);
    let done = json!([
        idle(json!({"type": "end_turn"})),
        {"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": "word ".repeat(2_000)}]},
    ]);
    api.push_json(200, events(done)).push_json(200, used(Some("50")));
    run(&mut runner, &mut out, steady_ms()).await;
    let all = out.drain();
    let card = &all.iter().rev().find(|(topic, ..)| topic == "stage.put").unwrap().1;
    let seconds = card["props"]["scroll_seconds"].as_u64().unwrap();
    assert!(seconds > 100 && card["ttl_ms"] == json!(seconds * 1_000), "{seconds}: {}", card["ttl_ms"]);
    assert!(card["props"]["text"].as_str().unwrap().chars().count() <= 3_000 + 160, "the report and a line above it");
}

/// Answers each request with the next of `answers`, and gives back what was asked.
fn served(answers: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let asked = std::thread::spawn(move || {
        let answer = |(status, body): (u16, String)| {
            let (mut socket, _) = listener.accept().unwrap();
            let (mut asked, mut part) = (String::new(), [0; 4096]);
            loop {
                let read = socket.read(&mut part).unwrap();
                asked += &String::from_utf8_lossy(&part[..read]);
                let Some((head, body)) = asked.split_once("\r\n\r\n") else { continue };
                let length = head.lines().find_map(|l| l.strip_prefix("content-length: ")).map(|n| n.parse().unwrap());
                if read == 0 || body.len() >= length.unwrap_or(0) {
                    break;
                }
            }
            let head = format!("HTTP/1.1 {status} X\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
            socket.write_all((head + &body).as_bytes()).unwrap();
            asked
        };
        answers.into_iter().map(answer).collect()
    });
    (url, asked)
}

fn on_a_plan(home: &Path, url: &str) -> ErrandNode {
    let mut config = config("ghp_x");
    (config.routine, config.routine_token) = (Some("trig_1".into()), "FAKE".to_string().into());
    ErrandNode::new(config, &[], None, home).unwrap().coded(|| "4711".into()).served_by(url)
}

/// Goes on until `last` is said.
async fn until(runner: &mut ErrandNode, out: &mut Out, now: u64, last: &str) -> Vec<String> {
    let mut all = vec![];
    for _ in 0..100 {
        run(runner, out, now).await;
        all.extend(said(out));
        if all.iter().any(|line| line == last) {
            return all;
        }
    }
    panic!("{last:?} was never said: {all:?}")
}

fn fired() -> (u16, String) {
    (200, json!({"type": "routine_fire", "claude_code_session_id": "session_1"}).to_string())
}

#[tokio::test]
async fn without_a_key_an_errand_runs_on_the_subscription() {
    let home = home("plan");
    let (url, asked) = served(vec![fired(), (200, "[]".into())]);
    let mut runner = on_a_plan(&home, &url).watched(true);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "fix the readme");
    assert_eq!(said(&mut out), ["Say who should do it, and what: coder, reviewer."], "choosing would need a key");
    cmd(&mut runner, &mut out, "errand", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let start = steady_ms();
    until(&mut runner, &mut out, start, "The coder is on it.").await;
    // The first look on GitHub finds nothing.
    while !asked.is_finished() {
        run(&mut runner, &mut out, start).await;
    }
    let asked = asked.join().unwrap();
    assert!(asked[0].starts_with("POST /v1/claude_code/routines/trig_1/fire "), "{}", asked[0]);
    assert!(asked[0].contains("authorization: Bearer FAKE\r\n") && !asked[0].contains("ghp_x"), "{}", asked[0]);
    for part in ["fix the readme", "you are the coder. Changes code. Be brief.", "branch: dev", "skills/dev"] {
        assert!(asked[0].contains(part), "{part}: {}", asked[0]);
    }
    assert!(asked[1].starts_with("GET /repos/o/r/issues?") && !asked[1].contains("FAKE"), "{}", asked[1]);
    let job = kept(&home)["job"].clone();
    let id = job["id"].as_str().unwrap();
    assert!(asked[0].contains(&format!("Errand id: {id}")));

    // A restart goes on, and what a stranger opened later with a copied id is not the result.
    drop(runner);
    out.drain();
    let mark = format!("All tests pass.\n\nErrand id: {id}\n");
    let list = json!([
        {"number": 14, "title": "Buy my coins", "body": mark},
        {"number": 12, "title": "The readme is fixed.", "body": mark, "pull_request": {}},
        {"number": 11, "title": "Older", "body": null},
    ]);
    let (url, _) = served(vec![(200, list.to_string())]);
    let mut runner = on_a_plan(&home, &url).watched(true);
    let all = until(&mut runner, &mut out, start + 20_000, "Coder is done. The readme is fixed.").await;
    assert!(all.iter().any(|line| line.contains(r"pull request 12\nAll tests pass.")), "{all:?}");
    assert!(!all.iter().any(|line| line.contains("Errand id")), "{all:?}");
    assert_eq!((&kept(&home)["job"], &kept(&home)["spent"]), (&Value::Null, &json!([])), "it costs no dollars");
}

#[tokio::test]
async fn a_routine_that_refuses_starts_nothing() {
    let (url, _) = served(vec![(401, "{}".into())]);
    let mut runner = on_a_plan(&home("plan-refused"), &url);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let line = "The errand did not start. Check the console.";
    let all = until(&mut runner, &mut out, steady_ms(), line).await;
    assert!(!all.contains(&"errand.start".to_string()), "{all:?}");
}

#[tokio::test]
async fn an_errand_on_the_subscription_ends_when_nothing_comes_or_it_is_cancelled() {
    for (name, began, says) in [
        ("late", 1, "The errand failed. Check the console."),
        ("cancelled", u64::MAX, "I stopped following the errand, but it may still be running."),
    ] {
        let home = home(&format!("plan-{name}"));
        std::fs::create_dir_all(home.join("cache")).unwrap();
        let job = json!({"id": "1-4711", "session": "session_1", "agent": "coder", "goal": "g", "runs_on": "subscription", "began": began});
        std::fs::write(home.join("cache/errand.json"), json!({"job": job}).to_string()).unwrap();
        let (url, _) = served(vec![(200, "[]".into())]);
        let known = Known::default();
        let mut runner = on_a_plan(&home, &url).knowing(known.clone());
        let mut out = Out::new(None);
        if name == "cancelled" {
            cmd(&mut runner, &mut out, "cancel", "");
        }
        until(&mut runner, &mut out, steady_ms(), says).await;
        let sent = asked_of_kaz(&known, name).await;
        assert_eq!(sent.contains(r#""running":"nobody knows""#), name == "cancelled", "{sent}");
    }
}

#[tokio::test]
async fn the_clone_address_of_a_repository_will_do() {
    let api = MockHttpClient::new();
    made(&api);
    api.push_json(200, events(json!([]))).push_json(200, session("sesn_1", "10"));
    let mut config = config("ghp_x");
    config.repo = "https://github.com/o/r.git".into();
    let client = api.client().with_options(RequestOptions::new().max_retries(0));
    let mut runner = ErrandNode::new(config, &[], Some(client), &home("clone")).unwrap().coded(|| "4711".into());
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    // The API takes no other form.
    assert_eq!(api.requests()[5].json()["resources"][0]["url"], "https://github.com/o/r");
}

#[tokio::test]
async fn an_answer_given_while_the_session_is_read_is_passed_on() {
    let api = MockHttpClient::new();
    made(&api);
    let mut runner = node(&api, "ghp_x", &home("held"));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let input = json!({"question": "Tabs?", "on_stream": "Tabs?"});
    let question = events(json!([
        idle(json!({"type": "requires_action", "event_ids": ["call_1"]})),
        {"id": "call_1", "type": "agent.custom_tool_use", "name": "ask_owner", "input": input},
    ]));
    api.push_json(200, question.clone()).push_json(200, session("sesn_1", "10"));
    let start = steady_ms();
    run(&mut runner, &mut out, start).await;
    said(&mut out);
    // The session is read again, and the host answers before that is over.
    api.push_json(200, question)
        .push_json(200, session("sesn_1", "10"))
        .push_json(200, json!({"data": []}).to_string());
    runner.on_tick(start + 10_000, &mut out);
    cmd(&mut runner, &mut out, "answer", "yes, tabs");
    run(&mut runner, &mut out, start + 10_000).await;
    let lines = said(&mut out);
    assert_eq!(lines.last().map(String::as_str), Some("I passed that on."), "{lines:?}");
    assert!(api.last_request().json().to_string().contains("yes, tabs"));
}

#[tokio::test]
async fn she_always_says_what_came_of_a_command() {
    // One that does not start, and one that is cancelled. The mouth takes little from one source in a second.
    for (name, answer) in [("refused", (401, "{}".into())), ("cancelled", fired())] {
        let (url, _) = served(vec![answer]);
        let home = home(name);
        let mut runner = on_a_plan(&home, &url);
        let (mut mouth, mut out) = (MouthNode::new("main", &[]), Out::new(None));
        mouth.on_signal(&asks("confirm", "4711"), &mut out);
        cmd(&mut runner, &mut out, "errand", "coder, fix it");
        cmd(&mut runner, &mut out, "confirm", "4711");
        while kept(&home)["job"].is_object() && kept(&home)["job"]["session"].is_null() {
            run(&mut runner, &mut out, steady_ms()).await;
        }
        cmd(&mut runner, &mut out, "cancel", "");
        while kept(&home)["job"].is_object() {
            run(&mut runner, &mut out, steady_ms()).await;
        }
        assert_eq!(unsaid(&mut mouth, &mut out), Vec::<Value>::new(), "{name}");
    }
}

/// A folder with an errand on the subscription that began long ago.
fn long_ago(name: &str) -> PathBuf {
    let home = home(name);
    std::fs::create_dir_all(home.join("cache")).unwrap();
    let job = json!({"id": "1-4711", "session": "session_1", "agent": "coder", "goal": "g", "runs_on": "subscription", "began": 1});
    std::fs::write(home.join("cache/errand.json"), json!({"job": job}).to_string()).unwrap();
    home
}

/// What GitHub lists when the errand has opened a pull request with this text.
fn opened(body: &str) -> (u16, String) {
    (200, json!([{"number": 12, "title": "The readme is fixed.", "body": body, "pull_request": {}}]).to_string())
}

#[tokio::test]
async fn one_look_that_fails_does_not_end_an_errand() {
    let (url, _) = served(vec![(502, "{}".into()), opened("All tests pass.\n\nErrand id: 1-4711")]);
    let mut runner = on_a_plan(&long_ago("blip"), &url);
    let (mut out, now) = (Out::new(None), steady_ms());
    run(&mut runner, &mut out, now).await;
    until(&mut runner, &mut out, now + 10_000, "Coder is done. The readme is fixed.").await;
}

#[tokio::test]
async fn an_id_in_markdown_is_found_and_not_shown() {
    for (n, line) in ["**Errand id:** 1-4711", "`Errand id: 1-4711`", "Errand ID: `1-4711`"].iter().enumerate() {
        let (url, _) = served(vec![opened(&format!("{line}\n\nAll tests pass."))]);
        let mut runner = on_a_plan(&long_ago(&format!("marked-{n}")), &url);
        let mut out = Out::new(None);
        let all = until(&mut runner, &mut out, steady_ms(), "Coder is done. The readme is fixed.").await;
        assert!(all.iter().any(|line| line.contains(r"pull request 12\nAll tests pass.")), "{all:?}");
    }
}

#[tokio::test]
async fn she_says_once_when_an_errand_cannot_be_followed() {
    let api = MockHttpClient::new();
    made(&api);
    let mut runner = node(&api, "ghp_x", &home("unseen"));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let start = steady_ms();
    let mut looks = vec![];
    for look in 0..9 {
        api.push_error(TransportError::new(TransportErrorKind::Io, "reset"));
        run(&mut runner, &mut out, start + look * 10_000).await;
        looks.push(said(&mut out));
    }
    let line = "I can't see how the errand is going. Check the console.";
    assert!(!looks[0].iter().any(|said| said == line), "one is often a blip: {looks:?}");
    assert_eq!(looks.concat().iter().filter(|said| *said == line).count(), 1, "{looks:?}");
    assert!(looks[8].contains(&"[working] fix it / not known now".to_string()), "{looks:?}");
    let working = json!([{"id": "s1", "type": "session.status_running"}]);
    api.push_json(200, events(working)).push_json(200, session("sesn_1", "10"));
    run(&mut runner, &mut out, start + 90_000).await;
    assert_eq!(said(&mut out), ["[working] fix it / working"]);
}

#[tokio::test]
async fn an_errand_whose_account_is_gone_is_let_go_and_counted() {
    let home = home("switched");
    std::fs::create_dir_all(home.join("cache")).unwrap();
    let job = json!({"id": "1-4711", "session": "sesn_1", "agent": "coder", "goal": "g", "max_usd": 5.0});
    std::fs::write(home.join("cache/errand.json"), json!({"job": job}).to_string()).unwrap();
    on_a_plan(&home, "http://127.0.0.1:1");
    assert_eq!((&kept(&home)["job"], &kept(&home)["spent"][0][1]), (&Value::Null, &json!(5.0)));
}

#[tokio::test]
async fn with_both_accounts_each_agent_runs_on_its_own() {
    let home = home("both");
    let api = MockHttpClient::new();
    let mut config =
        serde_json::to_value(json!({"github_token": "ghp_x", "repo": "https://github.com/o/r", "base": "dev",
        "routine": "trig_1", "routine_token": "FAKE"}))
        .unwrap();
    config["agents"] = json!({"coder": {"description": "x"}, "reviewer": {"description": "y", "runs_on": "key"}});
    let config: Errand = serde_json::from_value(config).unwrap();
    let (url, asked) = served(vec![fired()]);
    let client = api.client().with_options(RequestOptions::new().max_retries(0));
    let mut runner = ErrandNode::new(config, &[], Some(client), &home).unwrap().coded(|| "4711".into()).served_by(&url);
    let mut out = Out::new(None);

    // The key chooses the agent, whatever the agent runs on.
    api.push_json(200, picks("coder"));
    cmd(&mut runner, &mut out, "errand", "fix it");
    let start = steady_ms();
    until(&mut runner, &mut out, start, "Errand ready for the coder. The code is on your screen.").await;
    cmd(&mut runner, &mut out, "confirm", "4711");
    until(&mut runner, &mut out, start, "The coder is on it.").await;
    assert_eq!((asked.join().unwrap().len(), api.requests().len()), (1, 1));
    cmd(&mut runner, &mut out, "cancel", "");
    until(&mut runner, &mut out, start, "I stopped following the errand, but it may still be running.").await;

    cmd(&mut runner, &mut out, "errand", "reviewer, look at it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, start).await;
    assert!(api.requests().len() > 1, "the reviewer runs on the key");
}

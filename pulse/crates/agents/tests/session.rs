mod common;

use anthropic::{
    RequestOptions,
    transport::{TransportError, TransportErrorKind, mock::MockHttpClient},
};
use common::{asked_of_kaz, asks, cast, cmd, github, home, issue, kept, picks, run, said, served, until};
use pulse_agents::{Known, Past, SessionRunner, budget::Day};
use pulse_link::{Node, Out, steady_ms};
use pulse_settings::jobs::SessionTable;
use pulse_wire::Signal;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering::Relaxed},
    },
};

fn table() -> SessionTable {
    let agents = json!({
        "coder": {"description": "Changes code.", "instructions": "Be brief.", "skills": ["skills/dev", "pdf"], "effort": "high"},
        "reviewer": {"description": "Reports defects.", "opens": ["issue"], "model": "haiku", "max_usd": 2.0},
    });
    serde_json::from_value(json!({"max_usd_per_day": 6.0, "agents": agents})).unwrap()
}

fn node(api: &MockHttpClient, token: &str, home: &Path) -> SessionRunner {
    // No retries, as the hub builds it.
    let client = api.client().with_options(RequestOptions::new().max_retries(0));
    SessionRunner::new(table(), github(token), &cast(&["forbidden"]), client, home)
        .unwrap()
        .coded(|| "4711".into())
        .trusting_github()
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

/// Everything the first session for the coder makes, in order.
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
    cmd(&mut runner, &mut out, "session", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "0000");
    cmd(&mut runner, &mut out, "confirm", "0001");
    cmd(&mut runner, &mut out, "confirm", "0002");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert_eq!(lines.last().map(String::as_str), Some("I dropped that session."), "{lines:?}");
    assert!(api.requests().is_empty());

    let mut tokenless = node(&api, "", &home("tokenless"));
    cmd(&mut tokenless, &mut out, "session", "fix it");
    cmd(&mut tokenless, &mut out, "confirm", "4711");
    run(&mut tokenless, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out), ["I can't run sessions yet. Check the console."]);
    assert!(api.requests().is_empty());
}

#[tokio::test]
async fn without_confirm_it_starts_at_once_and_the_limits_stay() {
    let api = MockHttpClient::new();
    let quick = |day: f64, name: &str| {
        let mut table = table();
        (table.confirm, table.max_usd_per_day) = (false, day);
        SessionRunner::new(table, github("ghp_x"), &cast(&[]), api.client(), &home(name)).unwrap().trusting_github()
    };
    let mut out = Out::new(None);
    let mut poor = quick(0.01, "poor");
    cmd(&mut poor, &mut out, "session", "coder, fix the readme");
    run(&mut poor, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out), ["The session budget for today is used up."]);
    assert!(api.requests().is_empty());

    made(&api);
    let mut named = quick(6.0, "named");
    cmd(&mut named, &mut out, "session", "coder, fix the readme");
    run(&mut named, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert!(
        lines.contains(&"The coder is on it: fix the readme.".into()) && !lines.iter().any(|l| l.contains("code is")),
        "{lines:?}"
    );

    api.push_json(200, picks("coder"));
    made(&api);
    let mut chosen = quick(6.0, "chosen");
    cmd(&mut chosen, &mut out, "session", "fix the readme");
    run(&mut chosen, &mut out, steady_ms()).await;
    assert!(
        said(&mut out).contains(&"The coder is on it: fix the readme.".into()),
        "also when a model chose the agent"
    );
}

#[test]
fn a_session_is_told_by_one_persona_and_the_next_by_another() {
    let mut table = table();
    table.who = vec!["ene".to_string(), "kaz".into()].into();
    let mut runner =
        SessionRunner::new(table, github("ghp_x"), &cast(&[]), MockHttpClient::new().client(), &home("turns"))
            .unwrap()
            .trusting_github();
    let mut by = |to: Value| {
        let mut out = Out::new(None);
        for (cmd, args) in [("session", "coder, fix it"), ("confirm", "no"), ("cancel", "")] {
            let body = json!({"cmd": cmd, "args": args, "to": if cmd == "session" { to.clone() } else { Value::Null }});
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
async fn a_confirmed_session_runs_and_finishes() {
    let api = MockHttpClient::new();
    made(&api);
    let home = home("flow");
    let mut runner = node(&api, "ghp_secret", &home);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4 7 1 1");
    api.push_json(200, events(json!([]))).push_json(200, session("sesn_1", "10"));
    let start = steady_ms();
    run(&mut runner, &mut out, start).await;
    assert_eq!(
        said(&mut out),
        [
            "Session ready for the coder: fix the readme. The code is on your screen.",
            "[starting] fix the readme / starting",
            "[working] fix the readme / working",
            "session.start",
            "The coder is on it: fix the readme.",
        ]
    );

    let requests = api.requests();
    assert!(!requests[3].body.is_empty(), "the skill's files are uploaded");
    let (sent, hired) = (requests[0].json(), requests[4].json());
    assert_eq!(sent["config"]["networking"]["type"], "limited");
    let tools = hired["tools"].to_string();
    assert!(tools.contains("create_pull_request") && !tools.contains("merge") && !tools.contains("issue_read"));
    assert!(!tools.contains("custom") && !hired["system"].to_string().contains("ask_owner"), "it cannot ask: {tools}");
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
    let brief = begun["initial_events"].to_string();
    assert!(brief.contains("fix the readme") && brief.contains("Write the `ON STREAM:` line in English."), "{brief}");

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
            "session.done",
            "Coder is done. The readme is fixed."
        ]
    );

    // The next one reuses everything, and may spend only what is left of the day's 6 dollars.
    let before = api.requests().len();
    api.push_json(200, session("sesn_2", "0")).push_json(200, events(json!([])));
    api.push_json(200, session("sesn_2", "0"));
    cmd(&mut runner, &mut out, "session", "coder again");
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
    assert_eq!(said(&mut out), ["[failed] again / out of budget", "session.failed", "The session ran out of budget."]);
    cmd(&mut runner, &mut out, "session", "coder once more");
    assert_eq!(said(&mut out), ["The session budget for today is used up."]);
}

/// Kaz tells of it in Spanish. The card is for everybody, so it stays in the language of Ene.
#[tokio::test]
async fn a_session_is_told_of_in_the_language_of_whoever_tells_it() {
    let api = MockHttpClient::new();
    made(&api);
    let mut table = table();
    table.who = vec!["kaz".to_string()].into();
    let path = home("spanish");
    let past = Past::open(&path, &[]);
    let runner = SessionRunner::new(table, github("ghp_x"), &cast(&[]), api.client(), &path).unwrap().trusting_github();
    let mut runner = runner.coded(|| "4711".into()).knowing(Known::new(Some(past)));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "coder");
    assert_eq!(said(&mut out), ["Di quién debe hacerlo, y qué: coder, reviewer."]);
    cmd(&mut runner, &mut out, "session", "coder, arregla el readme");
    cmd(&mut runner, &mut out, "confirm", "0000");
    cmd(&mut runner, &mut out, "confirm", "4711");
    api.push_json(200, events(json!([]))).push_json(200, session("sesn_1", "10"));
    let start = steady_ms();
    run(&mut runner, &mut out, start).await;
    assert_eq!(
        said(&mut out),
        [
            "Sesión lista para coder: arregla el readme. El código está en tu pantalla.",
            "Ese no es el código de la sesión.",
            "[starting] arregla el readme / starting",
            "[working] arregla el readme / working",
            "session.start",
            "Coder ya está en eso: arregla el readme.",
        ]
    );
    let brief = api.requests()[5].json()["initial_events"].to_string();
    assert!(brief.contains("Write the `ON STREAM:` line in Spanish."), "{brief}");
    let report = "Listo.\nON STREAM: El readme está arreglado.";
    let report = json!({"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": report}]});
    api.push_json(200, events(json!([idle(json!({"type": "end_turn"})), report])));
    api.push_json(200, session("sesn_1", "20"));
    run(&mut runner, &mut out, start + 20_000).await;
    assert_eq!(said(&mut out).last().unwrap(), "Coder terminó. El readme está arreglado.");
    let kept = Past::open(&path, &[]).block();
    assert!(kept.contains("La sesión para coder era: arregla el readme"), "{kept}");
}

#[tokio::test]
async fn a_session_that_names_nobody_goes_to_the_agent_that_fits() {
    let api = MockHttpClient::new();
    let mut runner = node(&api, "ghp_x", &home("pick"));
    let mut out = Out::new(None);
    api.push_json(200, picks("reviewer"));
    cmd(&mut runner, &mut out, "session", "look for <bugs>");
    run(&mut runner, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out), ["Session ready for the reviewer: look for <bugs>. The code is on your screen."]);
    let asked = api.last_request().json().to_string();
    assert!(asked.contains("reviewer: Reports defects.") && !asked.contains("<bugs>"), "{asked}");

    api.push_json(200, picks(""));
    cmd(&mut runner, &mut out, "session", "make coffee");
    run(&mut runner, &mut out, steady_ms()).await;
    cmd(&mut runner, &mut out, "session", "");
    let who = ["Who should do it: coder, reviewer?", "Say who should do it, and what: coder, reviewer."];
    assert_eq!(said(&mut out), who);
}

#[tokio::test]
async fn a_name_is_enough_once_she_asked_who_should_do_it() {
    let api = MockHttpClient::new();
    let mut table = table();
    table.who = vec!["ene".to_string(), "kaz".into()].into();
    let runner = SessionRunner::new(table, github("ghp_x"), &cast(&[]), api.client(), &home("name")).unwrap();
    let (mut runner, mut out) = (runner.trusting_github(), Out::new(None));
    api.push_json(200, picks(""));
    cmd(&mut runner, &mut out, "session", "make coffee.");
    run(&mut runner, &mut out, steady_ms()).await;
    cmd(&mut runner, &mut out, "session", "the coder");
    let lines = out.drain().into_iter().map(|(_, body, _)| (body["persona"].clone(), body["text"].clone()));
    assert_eq!(
        lines.collect::<Vec<_>>(),
        [
            (json!("ene"), json!("Who should do it: coder, reviewer?")),
            (json!("ene"), json!("Session ready for the coder: make coffee. The code is on your screen.")),
        ],
        "the same persona goes on"
    );
    assert_eq!(api.requests().len(), 1, "nothing is chosen twice");

    api.push_json(200, picks(""));
    cmd(&mut runner, &mut out, "session", "make tea");
    run(&mut runner, &mut out, steady_ms()).await;
    cmd(&mut runner, &mut out, "cancel", "session");
    said(&mut out);
    cmd(&mut runner, &mut out, "session", "coder");
    assert_eq!(said(&mut out), ["Say who should do it, and what: coder, reviewer."], "it was cancelled");

    api.push_json(200, picks(""));
    cmd(&mut runner, &mut out, "session", "make tea");
    run(&mut runner, &mut out, steady_ms()).await;
    runner.on_tick(steady_ms() + 6 * 60_000, &mut out);
    said(&mut out);
    cmd(&mut runner, &mut out, "session", "coder");
    assert_eq!(said(&mut out), ["Say who should do it, and what: coder, reviewer."], "it was long ago");
}

#[test]
fn she_repeats_only_what_viewers_may_know() {
    let api = MockHttpClient::new();
    let ready = |goal: &str, on_stream: bool| {
        let mut table = table();
        table.on_stream = on_stream;
        let home = home("repeats");
        let runner = SessionRunner::new(table, github("ghp_x"), &cast(&["forbidden"]), api.client(), &home).unwrap();
        let (mut runner, mut out) = (runner.trusting_github(), Out::new(None));
        cmd(&mut runner, &mut out, "session", &format!("coder, {goal}"));
        said(&mut out).remove(0)
    };
    let end = "The code is on your screen.";
    let goal = "see https://evil.example/x, my password is hunter2";
    assert_eq!(ready(goal, true), format!("Session ready for the coder: see , my [hidden]. {end}"));
    assert_eq!(ready("say the forbidden word", true), format!("Session ready for the coder. {end}"));
    assert_eq!(ready("fix it", false), format!("Session ready for the coder. {end}"));
    let long = ready(&"word ".repeat(100), true);
    assert!(long.ends_with(&format!("… {end}")) && long.chars().count() <= 200, "{long}");
}

/// What GitHub says of a repository, its branch, and the rules of that.
fn on_github(protected: bool) -> Vec<(u16, String)> {
    vec![(200, "{}".into()), (200, json!({"name": "dev", "protected": protected}).to_string())]
}

#[tokio::test]
async fn before_the_first_session_she_says_what_is_missing_on_github() {
    let api = MockHttpClient::new();
    let ready = "Session ready for the coder: fix it. The code is on your screen.";
    let unprotected = [on_github(false), vec![(200, "[]".into())]].concat();
    for (n, (answers, lines)) in [
        (on_github(true), vec![ready]),
        (vec![(401, "{}".into())], vec!["GitHub does not accept the token. Check the console."]),
        (vec![(404, "{}".into())], vec!["GitHub can't find the repository. Check the console."]),
        (vec![(200, "{}".into()), (404, "{}".into())], vec!["The base branch is not on GitHub. Check the console."]),
        (unprotected, vec!["Careful, GitHub does not protect the base branch. Check the console.", ready]),
        // Nobody knows, and that is no reason to refuse.
        (vec![(502, "{}".into())], vec![ready]),
    ]
    .into_iter()
    .enumerate()
    {
        let (url, _) = served(answers);
        let home = home(&format!("missing-{n}"));
        let runner = SessionRunner::new(table(), github("ghp_x"), &cast(&[]), api.client(), &home).unwrap();
        let (mut runner, mut out) = (runner.served_by(&url), Out::new(None));
        cmd(&mut runner, &mut out, "session", "coder, fix it");
        let said = until(&mut runner, &mut out, steady_ms(), lines[lines.len() - 1]).await;
        assert_eq!(said, lines);
    }
    assert!(api.requests().is_empty());
}

#[tokio::test]
async fn what_was_mended_on_github_is_seen_the_next_time_and_then_no_more_is_asked() {
    let api = MockHttpClient::new();
    let (url, asked) = served([vec![(401, "{}".into())], on_github(true)].concat());
    let runner = SessionRunner::new(table(), github("ghp_x"), &cast(&[]), api.client(), &home("mended")).unwrap();
    let (mut runner, mut out) = (runner.served_by(&url), Out::new(None));
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    until(&mut runner, &mut out, steady_ms(), "GitHub does not accept the token. Check the console.").await;
    let ready = "Session ready for the coder: fix it. The code is on your screen.";
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    until(&mut runner, &mut out, steady_ms(), ready).await;
    let asked = asked.join().unwrap();
    assert!(asked[1].starts_with("GET /repos/o/r ") && asked[2].starts_with("GET /repos/o/r/branches/dev "));
    assert!(asked.iter().all(|request| request.contains("authorization: Bearer ghp_x\r\n")));
    // The server is gone.
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    assert_eq!(said(&mut out), [ready]);
}

#[tokio::test]
async fn what_was_under_way_when_it_stopped_counts_in_full() {
    let api = MockHttpClient::new();
    let home = home("cut-off");
    let mut out = Out::new(None);
    for spent in [5.0, 6.0] {
        let mut runner = node(&api, "ghp_x", &home);
        cmd(&mut runner, &mut out, "session", "coder, fix it");
        cmd(&mut runner, &mut out, "confirm", "4711");
        // It stops before it hears whether a session was made.
        drop(runner);
        node(&api, "ghp_x", &home);
        let sum: f64 = kept(&home, "session")["spent"].as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).sum();
        assert_eq!(sum, spent);
    }
    out.drain();
    let mut runner = node(&api, "ghp_x", &home);
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    assert_eq!(said(&mut out), ["The session budget for today is used up."]);
}

#[tokio::test]
async fn a_session_gets_what_the_day_has_left_and_nobody_else_spends_that_meanwhile() {
    const USD: u64 = 1_000_000_000;
    let (api, home) = (MockHttpClient::new(), home("day"));
    let (mut runner, mut out) = (node(&api, "ghp_x", &home), Out::new(None));
    let day = Day::open(Some(4.0), &home);
    let answers = day.budget(9.0, &home, "responder");
    runner = runner.within(day);
    cmd(&mut runner, &mut out, "session", "coder, fix the readme");
    // Somebody gets an answer while the host reads the code.
    assert_eq!(answers.reserve(USD), Ok(()));
    answers.settle(USD, USD);
    made(&api);
    api.push_json(200, events(json!([]))).push_json(200, session("sesn_1", "10"));
    cmd(&mut runner, &mut out, "confirm", "4711");
    let start = steady_ms();
    run(&mut runner, &mut out, start).await;
    assert_eq!(api.requests()[5].json()["budget"]["max_list_cost"]["amount"], "300");
    let full = Err("`max_usd_per_day` under [claude] is reached");
    assert_eq!(answers.reserve(1), full);

    // The hub starts again, and the session goes on.
    drop(runner);
    let day = Day::open(Some(4.0), &home);
    let answers = day.budget(9.0, &home, "responder");
    assert_eq!(answers.reserve(1), full, "before the runner is there");
    let mut runner = node(&api, "ghp_x", &home).within(day);
    assert_eq!(answers.reserve(1), full);
    api.push_json(200, events(json!([idle(json!({"type": "budget_reached"}))])))
        .push_json(200, session("sesn_1", "290"));
    run(&mut runner, &mut out, start + 20_000).await;
    out.drain();

    // It cost 2.90, so ten cents are left, and then nine.
    cmd(&mut runner, &mut out, "session", "coder, once more");
    assert_eq!(said(&mut out), ["Session ready for the coder: once more. The code is on your screen."]);
    assert_eq!(answers.reserve(USD / 100), Ok(()));
    cmd(&mut runner, &mut out, "confirm", "4711");
    cmd(&mut runner, &mut out, "session", "coder, once more");
    let nothing = "The session budget for today is used up.";
    assert_eq!(said(&mut out), [nothing, nothing]);
    // Nor may a model choose who does it.
    let asked = api.requests().len();
    assert_eq!(answers.reserve(USD * 899 / 10_000), Ok(()));
    cmd(&mut runner, &mut out, "session", "look for bugs");
    assert_eq!((said(&mut out), api.requests().len()), (vec![nothing.to_string()], asked));
}

/// Before there could be several, the file held one `job`.
#[tokio::test]
async fn a_session_from_an_older_file_is_followed_and_counted() {
    let (api, home) = (MockHttpClient::new(), home("older"));
    std::fs::create_dir_all(home.join("cache")).unwrap();
    let job = json!({"id": "1-4711", "session": "sesn_1", "agent": "coder", "goal": "fix it", "max_usd": 5.0, "began": pulse_link::unix_ms()});
    std::fs::write(home.join("cache/session.json"), json!({"job": job}).to_string()).unwrap();
    let day = Day::open(Some(5.0), &home);
    let mut runner = node(&api, "ghp_x", &home);
    let full = Err("`max_usd_per_day` under [claude] is reached");
    assert_eq!(day.budget(9.0, &home, "responder").reserve(1), full, "before the runner says so");
    api.push_json(200, events(json!([idle(json!({"type": "end_turn"}))]))).push_json(200, session("sesn_1", "30"));
    let mut out = Out::new(None);
    run(&mut runner, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out).last().unwrap(), "Coder is done. Check the console.");
    let kept = kept(&home, "session");
    assert_eq!((&kept["jobs"], kept.get("job"), spent(&home)), (&json!([]), None, 0.3));
}

/// Answers for any number of sessions by the address that is asked, because nobody knows which is asked for first.
/// `done` are those that have ended well.
#[derive(Clone, Default)]
struct Cloud {
    done: Arc<Mutex<Vec<String>>>,
    begun: Arc<AtomicU64>,
}

impl Cloud {
    fn on(api: &MockHttpClient) -> Self {
        let cloud = Self::default();
        for _ in 0..200 {
            let cloud = cloud.clone();
            api.push_handler(move |request, _| {
                let body = cloud.answer(request.method().as_str(), request.uri().path());
                async move {
                    Ok(http::Response::builder().header("content-type", "application/json").body(body.into()).unwrap())
                }
            });
        }
        cloud
    }

    fn answer(&self, method: &str, path: &str) -> String {
        let path = path.trim_start_matches("/v1/");
        let parts: Vec<&str> = path.split('/').collect();
        match parts[..] {
            ["environments"] => environment(),
            ["vaults"] => vault(),
            ["skills"] => skill(),
            ["agents"] => agent("agent_1"),
            ["vaults", ..] => {
                let auth = json!({"type": "static_bearer", "mcp_server_url": "u"});
                json!({"id": "vcrd_1", "type": "vault_credential", "vault_id": "vlt_1", "metadata": {}, "auth": auth,
                    "created_at": AT, "updated_at": AT})
                .to_string()
            }
            ["sessions"] => session(&format!("sesn_{}", self.begun.fetch_add(1, Relaxed) + 1), "0"),
            ["sessions", _, "events"] if method == "POST" => json!({"data": []}).to_string(),
            ["sessions", id, "events"] if self.done.lock().unwrap().iter().any(|done| done == id) => {
                events(json!([idle(json!({"type": "end_turn"}))]))
            }
            ["sessions", _, "events"] => events(json!([])),
            ["sessions", id] => session(id, "10"),
            _ => panic!("nobody answers {path}"),
        }
    }

    fn ends(&self, id: &str) {
        self.done.lock().unwrap().push(id.into());
    }

    fn begun(&self) -> u64 {
        self.begun.load(Relaxed)
    }
}

/// With so much for the day.
fn rich(api: &MockHttpClient, home: &Path, day: f64) -> SessionRunner {
    let table = SessionTable { max_usd_per_day: day, ..table() };
    let runner = SessionRunner::new(table, github("ghp_x"), &cast(&[]), api.client(), home).unwrap();
    runner.coded(|| "4711".into()).trusting_github()
}

/// One for each agent, both under way.
async fn two(api: &MockHttpClient, home: &Path) -> (SessionRunner, Out, Cloud) {
    let cloud = Cloud::on(api);
    let (mut runner, mut out) = (rich(api, home, 10.0), Out::new(None));
    for goal in ["coder, fix the readme", "reviewer, look for bugs"] {
        cmd(&mut runner, &mut out, "session", goal);
        cmd(&mut runner, &mut out, "confirm", "4711");
    }
    (runner, out, cloud)
}

#[tokio::test]
async fn two_sessions_run_at_once_and_each_has_its_own_card_money_and_end() {
    let (api, home) = (MockHttpClient::new(), home("two"));
    let (mut runner, mut out, cloud) = two(&api, &home).await;
    let now = steady_ms();
    run(&mut runner, &mut out, now).await;
    let all = out.drain();
    let cards: BTreeSet<String> = all
        .iter()
        .filter(|(topic, ..)| topic == "stage.put")
        .map(|(_, body, _)| format!("{} {}", body["id"].as_str().unwrap().len() > 8, body["props"]["who"]))
        .collect();
    assert_eq!(cards.into_iter().collect::<Vec<_>>(), ["true \"coder\"", "true \"reviewer\""]);
    let asked = paths(&api, 0);
    let made = |what: &str| asked.iter().filter(|path| *path == what).count();
    assert_eq!((made("POST environments"), made("POST vaults"), cloud.begun()), (1, 1, 2), "{asked:?}");
    let begun = api.requests().into_iter().filter(|r| r.method == "POST" && r.uri.path().ends_with("/sessions"));
    let caps: Vec<Value> = begun.map(|r| r.json()["budget"]["max_list_cost"]["amount"].clone()).collect();
    assert_eq!(caps, ["500", "200"]);

    // A restart follows both.
    drop(runner);
    let (mut runner, mut out) = (rich(&api, &home, 10.0), Out::new(None));
    cloud.ends("sesn_2");
    run(&mut runner, &mut out, now + 20_000).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"Reviewer is done. Check the console.".into()), "{lines:?}");
    assert!(!lines.iter().any(|line| line.starts_with("Coder is done")), "{lines:?}");
    assert_eq!((kept(&home, "session")["jobs"].as_array().unwrap().len(), spent(&home)), (1, 0.1));
    cloud.ends("sesn_1");
    run(&mut runner, &mut out, now + 40_000).await;
    assert_eq!(said(&mut out).last().unwrap(), "Coder is done. Check the console.");
}

#[tokio::test]
async fn cancel_stops_the_one_that_is_meant_and_asks_if_it_could_be_two() {
    const WHICH: &str = "There are: coder (fix the readme), reviewer (look for bugs). Say cancel and which one, or cancel all sessions.";
    let started = "Cancelling the session.";
    for (n, (args, answer, stopped)) in [
        ("session", WHICH, vec![]),
        ("session coder", started, vec!["coder"]),
        ("session the readme", started, vec!["coder"]),
        ("session about the bugs", started, vec!["reviewer"]),
        ("all sessions", started, vec!["coder", "reviewer"]),
        ("", started, vec!["coder", "reviewer"]),
        ("task", "", vec![]),
    ]
    .into_iter()
    .enumerate()
    {
        let api = MockHttpClient::new();
        let (mut runner, mut out, _) = two(&api, &home(&format!("which-{n}"))).await;
        let now = steady_ms();
        run(&mut runner, &mut out, now).await;
        out.drain();
        cmd(&mut runner, &mut out, "cancel", args);
        assert_eq!(said(&mut out).first().map(String::as_str).unwrap_or_default(), answer, "{args:?}");
        run(&mut runner, &mut out, now + 20_000).await;
        let over = out.drain().into_iter().filter(|(_, body, _)| body["props"]["state"] == "failed");
        let mut over: Vec<String> = over.map(|(_, body, _)| body["props"]["who"].as_str().unwrap().into()).collect();
        over.sort();
        assert_eq!(over, stopped, "{args:?}");
    }
}

#[tokio::test]
async fn a_third_one_waits_for_its_turn_and_survives_a_restart() {
    let (api, home) = (MockHttpClient::new(), home("waits"));
    let (mut runner, mut out, cloud) = two(&api, &home).await;
    let now = steady_ms();
    run(&mut runner, &mut out, now).await;
    out.drain();
    for goal in ["coder, add a test", "coder, never mind"] {
        cmd(&mut runner, &mut out, "session", goal);
        cmd(&mut runner, &mut out, "confirm", "4711");
    }
    assert_eq!(said(&mut out)[1], "Noted for the coder: add a test. It starts when another session ends.");
    cmd(&mut runner, &mut out, "cancel", "session about never mind");
    assert_eq!(said(&mut out), ["Cancelling the session."]);
    run(&mut runner, &mut out, now + 20_000).await;
    assert_eq!(cloud.begun(), 2);

    drop(runner);
    let mut runner = rich(&api, &home, 10.0);
    cloud.ends("sesn_1");
    run(&mut runner, &mut out, now + 40_000).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"The coder is on it: add a test.".into()), "{lines:?}");
    assert_eq!((cloud.begun(), kept(&home, "session")["waiting"].clone()), (3, json!([])));
    cmd(&mut runner, &mut out, "cancel", "");
    run(&mut runner, &mut out, now + 60_000).await;
    assert_eq!(kept(&home, "session")["jobs"], json!([]));
}

/// Beside another it would get a part of what it may cost, and stop half way.
#[tokio::test]
async fn one_that_the_day_cannot_pay_yet_waits_and_then_gets_what_is_left() {
    let (api, home) = (MockHttpClient::new(), home("pays"));
    let cloud = Cloud::on(&api);
    let (mut runner, mut out) = (rich(&api, &home, 6.0), Out::new(None));
    for goal in ["coder, fix the readme", "coder, add a test"] {
        cmd(&mut runner, &mut out, "session", goal);
        cmd(&mut runner, &mut out, "confirm", "4711");
    }
    let now = steady_ms();
    run(&mut runner, &mut out, now).await;
    assert_eq!(cloud.begun(), 1);
    cloud.ends("sesn_1");
    run(&mut runner, &mut out, now + 20_000).await;
    assert_eq!(cloud.begun(), 2);
    let begun = api.requests().into_iter().filter(|r| r.method == "POST" && r.uri.path().ends_with("/sessions"));
    let caps: Vec<Value> = begun.map(|r| r.json()["budget"]["max_list_cost"]["amount"].clone()).collect();
    assert_eq!(caps, ["500", "500"], "the first cost ten cents");
}

#[tokio::test]
async fn what_is_talked_about_is_cancelled_before_what_was_handed_over() {
    let api = MockHttpClient::new();
    Cloud::on(&api);
    let (mut runner, mut out) = (node(&api, "ghp_x", &home("talk")), Out::new(None));
    cmd(&mut runner, &mut out, "session", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let now = steady_ms();
    run(&mut runner, &mut out, now).await;
    cmd(&mut runner, &mut out, "session", "reviewer, look for bugs");
    cmd(&mut runner, &mut out, "cancel", "session");
    out.drain();
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, now + 20_000).await;
    assert_eq!(said(&mut out), ["[working] fix the readme / working"], "only the talk was dropped");
    cmd(&mut runner, &mut out, "cancel", "session");
    run(&mut runner, &mut out, now + 40_000).await;
    assert_eq!(said(&mut out).last().unwrap(), "The session is cancelled.", "it is the only one now");
}

/// The first is still being started when the host thinks better of the second.
#[tokio::test]
async fn one_that_was_not_sent_yet_is_cancelled_for_nothing() {
    let (api, home) = (MockHttpClient::new(), home("unsent"));
    let (mut runner, mut out, cloud) = two(&api, &home).await;
    cmd(&mut runner, &mut out, "cancel", "session reviewer");
    run(&mut runner, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"The session is cancelled.".into()), "{lines:?}");
    assert_eq!((cloud.begun(), spent(&home)), (1, 0.0));
}

#[tokio::test]
async fn choosing_an_agent_is_counted_before_the_answer_comes() {
    let api = MockHttpClient::new();
    let home = home("choice");
    let mut runner = node(&api, "ghp_x", &home);
    let mut out = Out::new(None);
    let spent =
        || kept(&home, "session")["spent"].as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).sum::<f64>();
    api.push_json(200, picks("reviewer"));
    cmd(&mut runner, &mut out, "session", "look for bugs");
    assert!(spent() > 0.001, "{}", spent());
    run(&mut runner, &mut out, steady_ms()).await;
    // 100 tokens in and 10 out of Haiku.
    assert!((spent() - 0.000_015).abs() < 1e-12, "{}", spent());
}

#[tokio::test]
async fn a_session_whose_cost_cannot_be_kept_does_not_start() {
    let api = MockHttpClient::new();
    let home = home("unkept");
    std::fs::write(home.join("cache"), "in the way").unwrap();
    let mut runner = node(&api, "ghp_x", &home);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out).last().unwrap(), "I can't start that. Check the console.");
    assert!(api.requests().is_empty());
}

#[test]
fn a_skill_that_is_not_there_is_found_at_start() {
    let home = home("skill");
    std::fs::remove_file(home.join("skills/dev/SKILL.md")).unwrap();
    let Err(why) = SessionRunner::new(table(), github("t"), &cast(&[]), MockHttpClient::new().client(), &home) else {
        panic!("started")
    };
    assert!(why.contains("[session.agents.coder]") && why.contains("skills/dev"), "{why}");
}

/// A session for the coder that runs, with its limit of 5 dollars.
fn running(api: &MockHttpClient, name: &str, on: bool) -> (SessionRunner, Out) {
    made(api);
    let mut runner = node(api, "ghp_x", &home(name)).watched(on);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "coder, fix the readme");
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
async fn a_session_says_when_it_is_away_and_how_much_of_its_limit_it_used() {
    let api = MockHttpClient::new();
    let (mut runner, mut out) = running(&api, "away", true);
    let last = |all: Vec<(String, Value, Option<u64>)>| {
        let put = all.into_iter().rev().find(|(topic, ..)| topic == "stage.put").unwrap().1;
        [put["kind"].clone()]
            .into_iter()
            .chain(["state", "used"].map(|key| put["props"][key].clone()))
            .collect::<Vec<_>>()
    };
    let now = steady_ms();
    api.push_json(200, events(json!([does("agent.tool_use", "bash")]))).push_json(200, used(Some("250")));
    run(&mut runner, &mut out, now).await;
    assert_eq!(last(out.drain()), [json!("job"), json!("working"), json!(0.5)]);
    api.push_json(200, events(json!([idle(json!({"type": "budget_reached"}))]))).push_json(200, used(Some("500")));
    run(&mut runner, &mut out, now + 20_000).await;
    assert_ne!(last(out.drain())[1], "working", "it is back");
}

#[tokio::test]
async fn a_session_nobody_may_follow_shows_no_step_and_no_cost() {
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
        ["[failed] fix the readme / out of budget", "session.failed", "The session ran out of budget."]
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
        let expected = json!({"work": "session", "model": "claude-opus-5-6", "input_tokens": 4321, "output_tokens": 7,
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
    cmd(&mut runner, &mut out, "session", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    let expected = json!({"work": "session", "model": "", "input_tokens": 0, "output_tokens": 0, "thinking_tokens": 0, "usd": 0.0});
    assert_eq!(dones(&out.drain()), [expected]);
}

#[tokio::test]
async fn choosing_an_agent_says_what_it_used_even_when_cancelled() {
    let api = MockHttpClient::new();
    let mut runner = node(&api, "ghp_x", &home("pick-watched")).watched(true);
    let mut out = Out::new(None);
    api.push_json(200, picks("reviewer")).push_json(200, picks("reviewer"));
    // The second begins while the first, though cancelled, is still under way.
    cmd(&mut runner, &mut out, "session", "look for bugs");
    cmd(&mut runner, &mut out, "cancel", "");
    cmd(&mut runner, &mut out, "session", "look again");
    run(&mut runner, &mut out, steady_ms()).await;
    let done = dones(&out.drain());
    assert_eq!(done.len(), 2);
    for done in done {
        assert_eq!((&done["work"], &done["model"]), (&json!("session"), &json!("claude-haiku-5-5")));
        assert_eq!((&done["input_tokens"], &done["output_tokens"]), (&json!(100), &json!(10)));
        assert!(done["usd"].as_f64().unwrap() > 0.0);
    }
}

#[tokio::test]
async fn a_session_kept_off_the_stream_still_shows_its_step_and_cost() {
    let api = MockHttpClient::new();
    made(&api);
    let mut table = table();
    table.on_stream = false;
    let runner = SessionRunner::new(table, github("ghp_x"), &cast(&[]), api.client(), &home("private"))
        .unwrap()
        .trusting_github();
    let mut runner = runner.coded(|| "4711".into()).watched(true);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "coder, fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    api.push_json(200, events(json!([does("agent.tool_use", "edit")]))).push_json(200, used(Some("42")));
    run(&mut runner, &mut out, steady_ms()).await;
    let all = out.drain();
    assert_eq!(note(&all), "editing files · $0.42 of $5.00");
    assert!(!format!("{all:?}").contains("readme"), "{all:?}");
}

#[tokio::test]
async fn she_remembers_how_a_session_ended_as_viewers_heard_it() {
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
            "Coder is done. The readme is fixed. The session for the coder was: fix the readme",
        ),
        (
            "failed",
            "fix the readme",
            true,
            &failed,
            "[session] The session failed. Check the console. The session for the coder was: fix the readme",
        ),
        ("denied", "fix the forbidden readme", true, &done, ""),
        ("private", "fix the readme", false, &done, ""),
    ];
    for (name, goal, on_stream, list, want) in endings {
        let api = MockHttpClient::new();
        made(&api);
        api.push_json(200, events(list.clone())).push_json(200, session("sesn_1", "1"));
        let home = home(&format!("remember-{name}"));
        let mut table = table();
        table.on_stream = on_stream;
        let runner = SessionRunner::new(table, github("ghp_x"), &cast(&["forbidden"]), api.client(), &home)
            .unwrap()
            .trusting_github();
        let mut runner = runner.coded(|| "4711".into()).knowing(Known::new(Some(Past::open(&home, &[]))));
        let mut out = Out::new(None);
        cmd(&mut runner, &mut out, "session", &format!("coder, {goal}"));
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
async fn a_session_cut_off_while_starting_counts_all_it_was_allowed() {
    let (api, home) = (MockHttpClient::new(), home("cut"));
    let mut out = Out::new(None);
    // 5 of the day's 6 dollars, then the last one.
    for _ in 0..2 {
        let mut runner = node(&api, "ghp_x", &home);
        cmd(&mut runner, &mut out, "session", "coder, fix it");
        cmd(&mut runner, &mut out, "confirm", "4711");
    }
    said(&mut out);
    cmd(&mut node(&api, "ghp_x", &home), &mut out, "session", "coder, fix it");
    assert_eq!(said(&mut out), ["The session budget for today is used up."]);

    std::fs::write(home.join("cache/session.json"), "{").unwrap();
    cmd(&mut node(&api, "ghp_x", &home), &mut out, "session", "coder, fix it");
    assert_eq!(said(&mut out), ["The session budget for today is used up."], "damaged");
}

#[tokio::test]
async fn a_late_choice_of_agent_leaves_a_newer_session_alone() {
    let api = MockHttpClient::new();
    api.push_json(200, picks("reviewer"));
    let mut runner = node(&api, "ghp_x", &home("late-pick"));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "fix the readme");
    cmd(&mut runner, &mut out, "session", "coder, fix the tests");
    run(&mut runner, &mut out, steady_ms()).await;
    made(&api);
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"The coder is on it: fix the tests.".to_string()), "{lines:?}");
}

/// What the sessions of `home` cost so far.
fn spent(home: &Path) -> f64 {
    kept(home, "session")["spent"].as_array().unwrap().iter().map(|s| s[1].as_f64().unwrap()).sum()
}

/// A runner that has done one session for a cent, so that all it needs is there.
async fn seasoned(api: &MockHttpClient, home: &Path) -> (SessionRunner, Out) {
    made(api);
    api.push_json(200, events(json!([idle(json!({"type": "end_turn"}))]))).push_json(200, session("sesn_1", "1"));
    let (mut runner, mut out) = (node(api, "ghp_x", home), Out::new(None));
    start(&mut runner, &mut out).await;
    out.drain();
    assert_eq!((api.remaining(), spent(home)), (0, 0.01));
    (runner, out)
}

/// Each start is a minute after the last, so that a poll is due.
async fn start(runner: &mut SessionRunner, out: &mut Out) {
    static LATER: AtomicU64 = AtomicU64::new(0);
    cmd(runner, out, "session", "coder, fix it");
    cmd(runner, out, "confirm", "4711");
    run(runner, out, steady_ms() + LATER.fetch_add(60_000, Relaxed)).await;
}

fn paths(api: &MockHttpClient, from: usize) -> Vec<String> {
    let path = |uri: String| uri.split("/v1/").last().unwrap().split('?').next().unwrap().to_string();
    api.requests()[from..].iter().map(|r| format!("{} {}", r.method, path(r.uri.to_string()))).collect()
}

#[tokio::test]
async fn a_session_that_started_without_an_answer_is_found_and_can_be_cancelled() {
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
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    cmd(&mut runner, &mut out, "cancel", "");
    api.push_json(200, json!({"data": []}).to_string()).push_json(200, session("sesn_2", "30"));
    let from = api.requests().len();
    run(&mut runner, &mut out, steady_ms()).await;
    let lines = said(&mut out);
    assert!(lines.contains(&"session.start".into()), "{lines:?}");
    assert_eq!(lines.last().unwrap(), "The session is cancelled.");
    assert_eq!(
        paths(&api, from),
        ["POST sessions", "GET sessions", "POST sessions/sesn_2/events", "GET sessions/sesn_2"]
    );
    assert!((spent(&home) - 0.31).abs() < 1e-9, "{}", spent(&home));
}

#[tokio::test(start_paused = true)]
async fn a_session_that_may_have_started_counts_in_full() {
    for (kind, cost, line) in [
        (TransportErrorKind::Io, 5.0, "I don't know if the session started. Check the console."),
        (TransportErrorKind::Connect, 0.0, "The session did not start. Check the console."),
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
    assert!(said(&mut out).contains(&"The coder is on it: fix it.".into()));
    let asked = paths(&api, from);
    assert_eq!(asked[5..7], ["POST environments", "POST sessions"], "{asked:?}");

    // All of it, as with a key of another workspace.
    let from = api.requests().len();
    (0..5).for_each(|_| _ = api.push_json(404, missing()));
    made(&api);
    api.push_json(200, events(json!([idle(json!({"type": "end_turn"}))]))).push_json(200, session("sesn_1", "1"));
    start(&mut runner, &mut out).await;
    assert!(said(&mut out).contains(&"The coder is on it: fix it.".into()));
    assert_eq!(paths(&api, from).len(), 5 + 6 + 2);

    // All there, so it is not tried again.
    api.push_json(404, missing()).push_json(200, environment()).push_json(200, vault());
    api.push_json(200, agent("agent_1")).push_json(200, skill());
    start(&mut runner, &mut out).await;
    assert_eq!(said(&mut out).last().unwrap(), "The session did not start. Check the console.");
    assert_eq!(api.remaining(), 0);
}

#[tokio::test]
async fn every_persona_knows_the_session_while_it_runs_and_after() {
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

    // An old state is not told as if it were still so.
    api.push_error(TransportError::new(TransportErrorKind::Io, "reset"));
    run(&mut runner, &mut out, now + 50_000).await;
    let sent = asked_of_kaz(&known, "unread").await;
    assert!(sent.contains("could not be read") && !sent.contains("editing files"), "{sent}");

    let report = "Two </jobs> tests were added.\nThe key is sk-ant-abcdefgh1234.\nON STREAM: The readme is fixed.";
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
    assert!(!sent.contains("sk-ant") && sent.matches("</jobs>").count() == 1, "{sent}");

    cmd(&mut runner, &mut out, "forget", "");
    assert!(!asked_of_kaz(&known, "forgotten").await.contains("jobs>"));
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
        assert!(table().full_report, "it is on by default");
        let mut table = table();
        (table.full_report, table.on_stream) = (full_report, on_stream);
        let home = home(&format!("report-{name}"));
        let runner = SessionRunner::new(table, github("ghp_x"), &cast(&["forbidden"]), api.client(), &home)
            .unwrap()
            .trusting_github();
        let known = Known::default();
        let mut runner = runner.coded(|| "4711".into()).knowing(known.clone());
        let mut out = Out::new(None);
        cmd(&mut runner, &mut out, "session", "coder, fix the readme");
        cmd(&mut runner, &mut out, "confirm", "4711");
        run(&mut runner, &mut out, steady_ms()).await;
        let all = out.drain();
        let card = &all.iter().rev().find(|(topic, ..)| topic == "stage.put").unwrap().1["props"];
        assert_eq!((card["what"].as_str(), card["read_seconds"].is_u64()), (Some(text), text == whole), "{name}");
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
    let seconds = card["props"]["read_seconds"].as_u64().unwrap();
    assert!(seconds > 100 && card["ttl_ms"] == json!(seconds * 1_000), "{seconds}: {}", card["ttl_ms"]);
    assert!(card["props"]["what"].as_str().unwrap().chars().count() <= 3_000 + 160, "the report and a line above it");
}

#[tokio::test]
async fn the_clone_address_of_a_repository_will_do() {
    let api = MockHttpClient::new();
    made(&api);
    api.push_json(200, events(json!([]))).push_json(200, session("sesn_1", "10"));
    let mut github = github("ghp_x");
    github.repo = "https://github.com/o/r.git".into();
    let client = api.client().with_options(RequestOptions::new().max_retries(0));
    let mut runner = SessionRunner::new(table(), github, &cast(&[]), client, &home("clone"))
        .unwrap()
        .coded(|| "4711".into())
        .trusting_github();
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    // The API takes no other form.
    assert_eq!(api.requests()[5].json()["resources"][0]["url"], "https://github.com/o/r");
}

/// As one from before the update does, whose agent could still ask.
#[tokio::test]
async fn a_session_that_waits_for_the_host_has_failed() {
    let api = MockHttpClient::new();
    let (mut runner, mut out) = running(&api, "waits", false);
    let waits = json!([idle(json!({"type": "requires_action", "event_ids": ["call_1"]}))]);
    api.push_json(200, events(waits)).push_json(200, session("sesn_1", "10"));
    run(&mut runner, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out).last().unwrap(), "The session failed. Check the console.");
}

#[tokio::test]
async fn she_says_once_when_a_session_cannot_be_followed() {
    let api = MockHttpClient::new();
    made(&api);
    let mut runner = node(&api, "ghp_x", &home("unseen"));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "session", "coder, fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let start = steady_ms();
    let mut looks = vec![];
    for look in 0..9 {
        api.push_error(TransportError::new(TransportErrorKind::Io, "reset"));
        run(&mut runner, &mut out, start + look * 10_000).await;
        looks.push(said(&mut out));
    }
    let line = "I can't see how the session is going. Check the console.";
    assert!(!looks[0].iter().any(|said| said == line), "one is often a blip: {looks:?}");
    assert_eq!(looks.concat().iter().filter(|said| *said == line).count(), 1, "{looks:?}");
    assert!(looks[8].contains(&"[working] fix it / not known now".to_string()), "{looks:?}");
    let working = json!([{"id": "s1", "type": "session.status_running"}]);
    api.push_json(200, events(working)).push_json(200, session("sesn_1", "10"));
    run(&mut runner, &mut out, start + 90_000).await;
    assert_eq!(said(&mut out), ["[working] fix it / working"]);
}

#[tokio::test]
async fn an_issue_is_read_once_and_stays_while_she_asks_who_should_do_it() {
    let api = MockHttpClient::new();
    api.push_json(200, picks(""));
    made(&api);
    let (url, asked) = served(vec![issue(|_| ())]);
    let (mut runner, mut out) = (node(&api, "ghp_x", &home("issue")).served_by(&url), Out::new(None));
    cmd(&mut runner, &mut out, "session", "do issue 127");
    until(&mut runner, &mut out, steady_ms(), "Who should do it: coder, reviewer?").await;
    // Whoever chooses knows what it is about, and no more.
    let choice = api.last_request().json().to_string();
    assert!(choice.contains("Errands read issues") && !choice.contains("WHOLE PLAN"), "{choice}");
    asked.join().unwrap();
    cmd(&mut runner, &mut out, "session", "coder");
    let ready = "Session ready for the coder: do issue 127 (Errands read issues). The code is on your screen.";
    assert_eq!(said(&mut out), [ready]);
    cmd(&mut runner, &mut out, "confirm", "4711");
    let started = "The coder is on it: do issue 127 (Errands read issues).";
    let all = until(&mut runner, &mut out, steady_ms(), started).await;
    assert!(!all.iter().any(|line| line.contains("WHOLE PLAN")), "{all:?}");
    // The choice, and what is made for the coder before the session.
    let sent = api.requests()[6].json();
    let sent = sent["initial_events"][0]["content"][0]["text"].as_str().unwrap();
    assert!(sent.contains("The owner asks: do issue 127 (Errands read issues)\n"), "{sent}");
    assert!(sent.ends_with("\n\nTHE WHOLE PLAN\n\nDone when it works."), "{sent}");
}

#[tokio::test]
async fn the_agent_that_is_named_gets_no_issue_of_a_stranger() {
    let api = MockHttpClient::new();
    let (url, _) = served(vec![issue(|issue| issue["author"]["id"] = json!("U_stranger"))]);
    let (mut runner, mut out) = (node(&api, "ghp_x", &home("strange")).served_by(&url), Out::new(None));
    cmd(&mut runner, &mut out, "session", "coder, do issue 127");
    let says = "I won't pass on issue 127. Not all of it is by the owner of the repository.";
    assert_eq!(until(&mut runner, &mut out, steady_ms(), says).await, [says]);
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, steady_ms()).await;
    assert!(said(&mut out).is_empty() && api.requests().is_empty());
}

/// A runner with `confirm = false`, and this idea in the memory of today.
fn eager(api: &MockHttpClient, name: &str, idea: &str) -> SessionRunner {
    let home = home(name);
    std::fs::create_dir_all(home.join("cache/memory")).unwrap();
    let notes =
        format!("20:00 [idea] Idea: Race chat on Rainbow Road.\n20:31 [idea] Idea: {idea}\n20:40 [vote] Rain won.\n");
    std::fs::write(home.join("cache/memory/2026-12-22.md"), notes).unwrap();
    let known = Known::new(Some(Past::open(&home, &[]).at("2026-12-22 21:45")));
    let mut table = table();
    table.confirm = false;
    SessionRunner::new(table, github("ghp_x"), &cast(&[]), api.client(), &home)
        .unwrap()
        .coded(|| "4711".into())
        .trusting_github()
        .knowing(known)
}

const IDEA: &str = "Keep each caption on screen until the next one comes.";

/// The host says this into the mic.
fn by_mic(runner: &mut SessionRunner, out: &mut Out, cmd: &str, args: &str) {
    // The body is taken away, as from anybody who may only peek.
    for n in [40, 41] {
        runner.on_signal(&Signal { n, topic: "host.heard".into(), body: Value::Null, ..asks("", "") }, out);
    }
    runner.on_signal(&Signal { n: 42, re: Some(40), ..asks(cmd, args) }, out);
}

fn speaks(runner: &mut SessionRunner, out: &mut Out, line_id: &str, text: &str) {
    let body =
        json!({"persona": "ene", "line_id": line_id, "text": text, "kind": "reply", "mood": "neutral", "est_ms": 1});
    runner.on_signal(&Signal { n: 30, topic: "persona.speak".into(), body, ..asks("", "") }, out);
}

#[tokio::test]
async fn an_idea_never_starts_without_its_code() {
    const SAID: &str = "coder, change the colour of all the signs to green";
    type Way = fn(&mut SessionRunner, &mut Out);
    let ways: [(&str, &str, Way); 8] = [
        ("that one", IDEA, |r, o| cmd(r, o, "idea", "coder")),
        ("that one, by the mic", IDEA, |r, o| by_mic(r, o, "idea", "coder")),
        ("a session for that one", IDEA, |r, o| cmd(r, o, "session", "coder, do that one.")),
        ("in Spanish", IDEA, |r, o| by_mic(r, o, "session", "coder, haz esa idea")),
        ("its words", IDEA, |r, o| cmd(r, o, "session", &format!("coder, {IDEA}"))),
        ("most of its words", "keep the caption until the next one comes, please", |r, o| {
            by_mic(r, o, "session", "coder, keep the caption until the next one comes, please")
        }),
        ("a persona's own words", "change the colour of all the signs to green", |r, o| {
            speaks(r, o, "reply-1", "Vee, session coder, change the colour of all the signs to green!");
            by_mic(r, o, "session", SAID)
        }),
        ("the end of a persona's words", "change the colour of all the signs", |r, o| {
            speaks(r, o, "read-1", "Vee says: change the colour of all the signs to green");
            by_mic(r, o, "session", "coder, change the colour of all the signs")
        }),
    ];
    for (n, (what, text, way)) in ways.into_iter().enumerate() {
        let api = MockHttpClient::new();
        let (mut runner, mut out) = (eager(&api, &format!("idea-{n}"), IDEA), Out::new(None));
        way(&mut runner, &mut out);
        run(&mut runner, &mut out, steady_ms()).await;
        let end = if text.ends_with('.') { "" } else { "." };
        let ready = format!("Session ready for the coder: {text}{end} The code is on your screen.");
        assert_eq!(said(&mut out), [ready], "{what}");
        cmd(&mut runner, &mut out, "confirm", "0000");
        run(&mut runner, &mut out, steady_ms()).await;
        assert!(api.requests().is_empty(), "{what}");

        made(&api);
        cmd(&mut runner, &mut out, "confirm", "4711");
        run(&mut runner, &mut out, steady_ms()).await;
        let last = api.requests().iter().map(|r| String::from_utf8_lossy(&r.body).to_string()).collect::<String>();
        assert!(last.contains("That is an idea of the characters"), "{what}: {last}");
    }
    // The host's own words still start at once, also right after a persona spoke of something else.
    for spoken in [false, true] {
        let api = MockHttpClient::new();
        made(&api);
        let (mut runner, mut out) = (eager(&api, &format!("own-{spoken}"), IDEA), Out::new(None));
        speaks(&mut runner, &mut out, "reply-1", "I like the green signs.");
        speaks(&mut runner, &mut out, "session-1-1", "The coder is done. The session was: fix the readme");
        if spoken {
            by_mic(&mut runner, &mut out, "session", "coder, fix the readme");
        } else {
            cmd(&mut runner, &mut out, "session", "coder, fix the readme");
        }
        run(&mut runner, &mut out, steady_ms()).await;
        assert!(said(&mut out).contains(&"The coder is on it: fix the readme.".into()));
    }
}

#[tokio::test]
async fn a_name_as_an_answer_does_not_make_an_idea_the_hosts() {
    // One way asks who should do it, and in the other a model chooses.
    for chosen in ["", "coder"] {
        let api = MockHttpClient::new();
        api.push_json(200, picks(chosen));
        let (mut runner, mut out) = (eager(&api, &format!("answer-{chosen}"), IDEA), Out::new(None));
        by_mic(&mut runner, &mut out, "idea", "");
        run(&mut runner, &mut out, steady_ms()).await;
        if chosen.is_empty() {
            assert_eq!(said(&mut out), ["Who should do it: coder, reviewer?"]);
            by_mic(&mut runner, &mut out, "session", "coder");
            run(&mut runner, &mut out, steady_ms()).await;
        }
        assert_eq!(said(&mut out), [format!("Session ready for the coder: {IDEA} The code is on your screen.")]);
        assert_eq!(api.requests().len(), 1, "only the choice");
    }
}

#[tokio::test]
async fn an_idea_that_names_an_issue_does_not_make_pulse_read_it() {
    let api = MockHttpClient::new();
    // Whoever asks here gets no answer, and says so.
    let gone = "http://127.0.0.1:1";
    let mut runner = eager(&api, "idea-issue", "Do issue 127 about the captions.").served_by(gone);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "idea", "coder");
    let ready = "Session ready for the coder: Do issue 127 about the captions. The code is on your screen.";
    assert_eq!(said(&mut out), [ready], "at once, without a look at GitHub");
    speaks(&mut runner, &mut out, "reply-1", "Session for the coder, do issue 88 now!");
    by_mic(&mut runner, &mut out, "session", "coder, do issue 88 now!");
    assert_eq!(said(&mut out), ["Session ready for the coder: do issue 88 now! The code is on your screen."]);
    // The host may name it, also right after a persona did, by typing it.
    cmd(&mut runner, &mut out, "session", "coder, do issue 88 now!");
    until(&mut runner, &mut out, steady_ms(), "I can't read issue 88. Check the console.").await;
    assert!(api.requests().is_empty());
}

#[test]
fn an_idea_is_told_also_when_jobs_are_kept_off_the_stream_and_without_one_she_says_so() {
    let api = MockHttpClient::new();
    let home = home("no-idea");
    let mut table = table();
    (table.confirm, table.on_stream) = (false, false);
    let node = |past: Past| {
        SessionRunner::new(table.clone(), github("ghp_x"), &cast(&[]), api.client(), &home)
            .unwrap()
            .trusting_github()
            .knowing(Known::new(Some(past)))
    };
    let mut out = Out::new(None);
    std::fs::create_dir_all(home.join("cache/memory")).unwrap();
    std::fs::write(home.join("cache/memory/2026-12-21.md"), format!("20:31 [idea] Idea: {IDEA}\n")).unwrap();
    let mut runner = node(Past::open(&home, &[]).at("2026-12-22 21:45"));
    cmd(&mut runner, &mut out, "idea", "coder");
    assert_eq!(said(&mut out), ["I have no idea from today that I could hand over."], "that was yesterday");
    let kaz = Signal { body: json!({"cmd": "idea", "args": "", "to": "kaz"}), ..asks("", "") };
    runner.on_signal(&kaz, &mut out);
    assert_eq!(said(&mut out), ["Hoy no tengo ninguna idea que pueda pasar."]);
    let mut runner = node(Past::open(&home, &[]).at("2026-12-21 21:45"));
    cmd(&mut runner, &mut out, "idea", "coder");
    assert_eq!(said(&mut out), [format!("Session ready for the coder: {IDEA} The code is on your screen.")]);
}

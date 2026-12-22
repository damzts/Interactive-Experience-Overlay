use anthropic::transport::mock::MockHttpClient;
use pulse_agents::ErrandNode;
use pulse_core::config::Errand;
use pulse_link::{Node, Out, now_ms};
use pulse_wire::Signal;
use serde_json::{Value, json};
use std::path::PathBuf;

fn config(token: &str) -> Errand {
    serde_json::from_value(json!({"github_token": token, "repo": "https://github.com/o/r", "base": "dev"})).unwrap()
}

fn state_file(name: &str) -> PathBuf {
    let file = std::env::temp_dir().join(format!("pulse-errand-{name}-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&file);
    file
}

fn node(api: &MockHttpClient, token: &str, file: PathBuf) -> ErrandNode {
    ErrandNode::new(config(token), Some(api.client()), file).coded(|| "4711".into())
}

fn cmd(node: &mut ErrandNode, out: &mut Out, cmd: &str, args: &str) {
    let body = json!({"cmd": cmd, "args": args});
    let sig =
        Signal { n: 1, at: 0, topic: "host.cmd".into(), from: "host-gate".into(), re: None, root: 1, depth: 0, body };
    node.on_signal(&sig, out);
}

/// Lets calls finish. `now` decides whether another poll is due.
async fn run(node: &mut ErrandNode, out: &mut Out, now: u64) {
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        node.on_tick(now, out);
    }
}

/// Topics said, with a line's text in place of the offer topic.
fn said(out: &mut Out) -> Vec<String> {
    out.drain()
        .into_iter()
        .map(|(topic, body, _)| match body["text"].as_str() {
            Some(text) => text.to_string(),
            None => topic,
        })
        .collect()
}

const AT: &str = "2026-01-01T00:00:00Z";

fn session(id: &str) -> String {
    let agent = json!({"id": "agent_1", "type": "agent", "name": "n", "model": {"id": "claude-opus-5-6"}, "mcp_servers": [],
        "skills": [], "tools": [], "version": 1, "description": null, "system": null, "multiagent": null});
    json!({"id": id, "type": "session", "status": "running", "agent": agent, "environment_id": "env_1", "metadata": {},
        "outcome_evaluations": [], "resources": [], "stats": {}, "usage": {}, "vault_ids": [], "title": null,
        "archived_at": null, "deployment_id": null, "created_at": AT, "updated_at": AT})
    .to_string()
}

fn made(api: &MockHttpClient) {
    let packages = json!({"apt": [], "cargo": [], "gem": [], "go": [], "npm": [], "pip": []});
    let network =
        json!({"type": "limited", "allow_mcp_servers": true, "allow_package_managers": true, "allowed_hosts": []});
    let config = json!({"type": "cloud", "networking": network, "packages": packages});
    let environment = json!({"id": "env_1", "type": "environment", "name": "n", "config": config, "metadata": {}, "created_at": AT, "updated_at": AT});
    api.push_json(200, environment.to_string())
        .push_json(200, json!({"id": "agent_1", "type": "agent", "name": "n", "model": {"id": "claude-opus-5-6"}, "mcp_servers": [],
            "metadata": {}, "skills": [], "tools": [], "version": 1, "created_at": AT, "updated_at": AT}).to_string())
        .push_json(200, json!({"id": "vlt_1", "type": "vault", "display_name": "n", "metadata": {}, "created_at": AT, "updated_at": AT}).to_string())
        .push_json(200, json!({"id": "vcrd_1", "type": "vault_credential", "vault_id": "vlt_1", "metadata": {}, "auth": {"type": "static_bearer", "mcp_server_url": "u"}, "created_at": AT, "updated_at": AT}).to_string())
        .push_json(200, session("sesn_1"));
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
    let mut runner = node(&api, "ghp_x", state_file("code"));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "confirm", "4711");
    cmd(&mut runner, &mut out, "errand", "fix the readme");
    cmd(&mut runner, &mut out, "confirm", "0000");
    cmd(&mut runner, &mut out, "confirm", "0001");
    cmd(&mut runner, &mut out, "confirm", "0002");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, now_ms()).await;
    let lines = said(&mut out);
    assert_eq!(lines.last().map(String::as_str), Some("I dropped that errand."), "{lines:?}");
    assert!(api.requests().is_empty());

    let mut tokenless = node(&api, "", state_file("tokenless"));
    cmd(&mut tokenless, &mut out, "errand", "fix it");
    cmd(&mut tokenless, &mut out, "confirm", "4711");
    run(&mut tokenless, &mut out, now_ms()).await;
    assert_eq!(said(&mut out), ["I can't run errands yet. Check the console."]);
    assert!(api.requests().is_empty());
}

#[tokio::test]
async fn a_confirmed_errand_asks_for_the_host_and_finishes() {
    let api = MockHttpClient::new();
    made(&api);
    let file = state_file("flow");
    let mut runner = node(&api, "ghp_secret", file.clone());
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "errand", "fix the readme");
    cmd(&mut runner, &mut out, "confirm", "4 7 1 1");
    api.push_json(
        200,
        events(json!([
            idle(json!({"type": "requires_action", "event_ids": ["call_1"]})),
            {"id": "call_1", "type": "agent.custom_tool_use", "name": "ask_owner", "input": {"question": "Which?"}},
        ])),
    );
    let start = now_ms();
    run(&mut runner, &mut out, start).await;
    assert_eq!(
        said(&mut out),
        [
            "Errand ready. The code is on your screen.",
            "errand.start",
            "The errand is running.",
            "errand.need",
            "The coding agent needs you."
        ]
    );

    let sent: Vec<Value> = api.requests().iter().take(5).map(|r| r.json()).collect();
    assert_eq!(sent[0]["config"]["networking"]["type"], "limited");
    let tools = sent[1]["tools"].to_string();
    assert!(tools.contains("create_pull_request") && !tools.contains("merge") && !tools.contains("issue_read"));
    assert!(!sent[1].to_string().contains("ghp_secret"), "the agent never holds the token");
    assert_eq!(sent[4]["budget"]["max_list_cost"]["amount"], "500");
    assert_eq!(sent[4]["resources"][0]["checkout"]["name"], "dev");
    assert!(sent[4]["initial_events"].to_string().contains("fix the readme"));

    api.push_json(200, json!({"data": []}).to_string());
    cmd(&mut runner, &mut out, "answer", "the second");
    run(&mut runner, &mut out, start).await;
    assert_eq!(said(&mut out), ["I passed that on."]);
    let reply = api.last_request().json();
    assert_eq!(reply["events"][0]["custom_tool_use_id"], "call_1");

    api.push_json(
        200,
        events(json!([
            idle(json!({"type": "end_turn"})),
            {"id": "m1", "type": "agent.message", "content": [{"type": "text", "text": "Opened a pull request."}]},
        ])),
    );
    run(&mut runner, &mut out, start + 20_000).await;
    assert_eq!(said(&mut out), ["errand.done", "The errand is done. Check the console."]);

    // The next one reuses the sandbox, agent and vault.
    let before = api.requests().len();
    api.push_json(200, session("sesn_2")).push_json(200, events(json!([])));
    cmd(&mut runner, &mut out, "errand", "again");
    cmd(&mut runner, &mut out, "confirm", "4711");
    run(&mut runner, &mut out, start + 40_000).await;
    assert!(api.requests()[before].json()["agent"].is_string());

    // A restart follows the session that was running.
    drop(runner);
    let mut runner = node(&api, "ghp_secret", file);
    api.push_json(200, events(json!([idle(json!({"type": "budget_reached"}))])));
    let mut out = Out::new(None);
    run(&mut runner, &mut out, start + 60_000).await;
    assert_eq!(said(&mut out), ["errand.failed", "The errand ran out of budget."]);
}

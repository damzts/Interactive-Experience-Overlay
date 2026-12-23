mod common;

use common::{asked_of_kaz, asks, cast, cmd, github, home, kept, run, said, served, unsaid, until};
use pulse_agents::{Codes, Known, SessionRunner, TaskRunner, check_github};
use pulse_core::{
    cast::{Cast, Shared},
    jobs::TaskTable,
};
use pulse_link::{Node, Out, steady_ms};
use pulse_persona::MouthNode;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn table() -> TaskTable {
    let table = json!({"routine": "trig_1", "routine_token": "FAKE", "instructions": "Be brief."});
    serde_json::from_value(table).unwrap()
}

fn node(home: &Path, url: &str) -> TaskRunner {
    TaskRunner::new(&table(), &github("ghp_x"), &cast(&[]), home)
        .unwrap()
        .coded(|| "4711".into())
        .served_by(url)
        .trusting_github()
}

fn fired() -> (u16, String) {
    (200, json!({"type": "routine_fire", "claude_code_session_id": "session_1"}).to_string())
}

#[tokio::test]
async fn a_task_runs_on_the_subscription_and_ends_with_what_it_opened() {
    let home = home("plan");
    let (url, asked) = served(vec![fired(), (200, "[]".into())]);
    let mut runner = node(&home, &url);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "task", "");
    assert_eq!(said(&mut out), ["Say what the task is."]);
    cmd(&mut runner, &mut out, "task", "coder, fix the readme");
    assert_eq!(said(&mut out), ["Task ready: coder, fix the readme. The code is on your screen."]);
    cmd(&mut runner, &mut out, "confirm", "4711");
    let start = steady_ms();
    until(&mut runner, &mut out, start, "The task is under way: coder, fix the readme.").await;
    // The first look on GitHub finds nothing.
    while !asked.is_finished() {
        run(&mut runner, &mut out, start).await;
    }
    let asked = asked.join().unwrap();
    assert!(asked[0].starts_with("POST /v1/claude_code/routines/trig_1/fire "), "{}", asked[0]);
    assert!(asked[0].contains("authorization: Bearer FAKE\r\n") && !asked[0].contains("ghp_x"), "{}", asked[0]);
    for part in ["The owner asks: coder, fix the readme", "How to work: Be brief.", "branch: dev"] {
        assert!(asked[0].contains(part), "{part}: {}", asked[0]);
    }
    assert!(asked[1].starts_with("GET /repos/o/r/issues?") && !asked[1].contains("FAKE"), "{}", asked[1]);
    let job = kept(&home, "task")["job"].clone();
    let id = job["id"].as_str().unwrap();
    assert!(asked[0].contains(&format!("Task id: {id}")));

    // A restart goes on, and what a stranger opened later with a copied id is not the result.
    drop(runner);
    out.drain();
    let mark = format!("All tests pass.\n\nTask id: {id}\n");
    let list = json!([
        {"number": 14, "title": "Buy my coins", "body": mark},
        {"number": 12, "title": "The readme is fixed.", "body": mark, "pull_request": {}},
        {"number": 11, "title": "Older", "body": null},
    ]);
    let (url, _) = served(vec![(200, list.to_string())]);
    let mut runner = node(&home, &url);
    let all = until(&mut runner, &mut out, start + 20_000, "The task is done. The readme is fixed.").await;
    assert!(all.iter().any(|line| line.contains(r"pull request 12\nAll tests pass.")), "{all:?}");
    assert!(!all.iter().any(|line| line.contains("Task id")), "{all:?}");
    assert_eq!(kept(&home, "task"), json!({"job": null}));
}

#[tokio::test]
async fn a_spanish_main_persona_has_its_card_and_its_news_in_spanish() {
    let (url, _) = served(vec![fired(), (502, "{}".into())]);
    let cast = Cast::new(Shared::default(), vec![cast(&[]).get(Some("kaz")).clone()]).unwrap();
    let runner = TaskRunner::new(&table(), &github("ghp_x"), &cast, &home("spanish")).unwrap();
    let (mut runner, mut out) = (runner.coded(|| "4711".into()).served_by(&url).trusting_github(), Out::new(None));
    cmd(&mut runner, &mut out, "task", "arregla el readme");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let titles = |out: &mut Out| {
        let cards = out.drain().into_iter().filter(|(topic, ..)| topic == "stage.put");
        cards
            .map(|(_, body, _)| {
                [&body["props"]["title"], &body["props"]["note"]].map(|v| v.as_str().unwrap().to_string())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(titles(&mut out), [["tarea", "empezando"]]);
    until(&mut runner, &mut out, steady_ms(), "La tarea está en marcha: arregla el readme.").await;
    cmd(&mut runner, &mut out, "cancel", "");
    assert_eq!(
        said(&mut out),
        [
            "[failed] arregla el readme / cancelada",
            "task.failed",
            "Dejé de seguir la tarea, pero puede que siga en marcha."
        ]
    );
}

#[tokio::test]
async fn a_routine_that_refuses_starts_nothing() {
    let (url, _) = served(vec![(401, "{}".into())]);
    let mut runner = node(&home("plan-refused"), &url);
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "task", "fix it");
    cmd(&mut runner, &mut out, "confirm", "4711");
    let line = "The task did not start. Check the console.";
    let all = until(&mut runner, &mut out, steady_ms(), line).await;
    assert!(!all.contains(&"task.start".to_string()), "{all:?}");
}

#[tokio::test]
async fn a_task_ends_when_nothing_comes_or_it_is_cancelled() {
    for (name, began, says) in [
        ("late", 1, "The task failed. Check the console."),
        ("cancelled", u64::MAX, "I stopped following the task, but it may still be running."),
    ] {
        let home = home(&format!("plan-{name}"));
        std::fs::create_dir_all(home.join("cache")).unwrap();
        let job = json!({"id": "1-4711", "session": "session_1", "goal": "g", "began": began});
        std::fs::write(home.join("cache/task.json"), json!({"job": job}).to_string()).unwrap();
        let (url, _) = served(vec![(200, "[]".into())]);
        let known = Known::default();
        let mut runner = node(&home, &url).knowing(known.clone());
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
async fn she_always_says_what_came_of_a_command() {
    // One that does not start, and one that is cancelled. The mouth takes little from one source in a second.
    for (name, answer) in [("refused", (401, "{}".into())), ("cancelled", fired())] {
        let (url, _) = served(vec![answer]);
        let home = home(name);
        let mut runner = node(&home, &url);
        let (mut mouth, mut out) = (MouthNode::new("main", &[]), Out::new(None));
        mouth.on_signal(&asks("confirm", "4711"), &mut out);
        cmd(&mut runner, &mut out, "task", "fix it");
        cmd(&mut runner, &mut out, "confirm", "4711");
        while kept(&home, "task")["job"].is_object() && kept(&home, "task")["job"]["session"].is_null() {
            run(&mut runner, &mut out, steady_ms()).await;
        }
        cmd(&mut runner, &mut out, "cancel", "");
        while kept(&home, "task")["job"].is_object() {
            run(&mut runner, &mut out, steady_ms()).await;
        }
        assert_eq!(unsaid(&mut mouth, &mut out), Vec::<Value>::new(), "{name}");
    }
}

/// A folder with a task that began long ago.
fn long_ago(name: &str) -> PathBuf {
    let home = home(name);
    std::fs::create_dir_all(home.join("cache")).unwrap();
    let job = json!({"id": "1-4711", "session": "session_1", "goal": "g", "began": 1});
    std::fs::write(home.join("cache/task.json"), json!({"job": job}).to_string()).unwrap();
    home
}

/// What GitHub lists when the task has opened a pull request with this text.
fn opened(body: &str) -> (u16, String) {
    (200, json!([{"number": 12, "title": "The readme is fixed.", "body": body, "pull_request": {}}]).to_string())
}

#[tokio::test]
async fn one_look_that_fails_does_not_end_a_task() {
    let (url, _) = served(vec![(502, "{}".into()), opened("All tests pass.\n\nTask id: 1-4711")]);
    let mut runner = node(&long_ago("blip"), &url);
    let (mut out, now) = (Out::new(None), steady_ms());
    run(&mut runner, &mut out, now).await;
    until(&mut runner, &mut out, now + 10_000, "The task is done. The readme is fixed.").await;
}

#[tokio::test]
async fn an_id_in_markdown_is_found_and_not_shown() {
    for (n, line) in ["**Task id:** 1-4711", "`Task id: 1-4711`", "Task ID: `1-4711`"].iter().enumerate() {
        let (url, _) = served(vec![opened(&format!("{line}\n\nAll tests pass."))]);
        let mut runner = node(&long_ago(&format!("marked-{n}")), &url);
        let mut out = Out::new(None);
        let all = until(&mut runner, &mut out, steady_ms(), "The task is done. The readme is fixed.").await;
        assert!(all.iter().any(|line| line.contains(r"pull request 12\nAll tests pass.")), "{all:?}");
    }
}

/// One of each, as the hub starts them.
#[tokio::test]
async fn a_session_and_a_task_wait_and_run_side_by_side() {
    let (home, codes, known) = (home("both"), Codes::default(), Known::default());
    let sessions = json!({"agents": {"coder": {"description": "x"}}});
    let client = anthropic::transport::mock::MockHttpClient::new().client();
    let session =
        SessionRunner::new(serde_json::from_value(sessions).unwrap(), github("ghp_x"), &cast(&[]), client, &home);
    let mut session =
        session.unwrap().coded(|| "1234".into()).trusting_github().sharing(codes.clone()).knowing(known.clone());
    let (url, _) = served(vec![fired(), (200, "[]".into())]);
    let mut task = node(&home, &url).sharing(codes).knowing(known.clone());
    let mut out = Out::new(None);
    let mut both = |out: &mut Out, name: &str, args: &str| {
        cmd(&mut session, out, name, args);
        cmd(&mut task, out, name, args);
        said(out)
    };
    assert_eq!(
        both(&mut out, "session", "coder, add a test"),
        ["Session ready for the coder: add a test. The code is on your screen."]
    );
    assert_eq!(both(&mut out, "task", "fix the readme"), ["Task ready: fix the readme. The code is on your screen."]);
    let lines = both(&mut out, "confirm", "0000");
    assert_eq!(lines, ["That is not the code for the session.", "That is not the code for the task."]);
    // Each takes its own code, and the other says nothing of it.
    assert_eq!(both(&mut out, "confirm", "4711"), ["[working] fix the readme / starting"]);
    assert_eq!(both(&mut out, "confirm", "1234"), ["[working] add a test / starting"]);
    let sent = asked_of_kaz(&known, "both").await;
    for part in [r#""kind":"session""#, r#""asked":"add a test""#, r#""kind":"task""#, r#""asked":"fix the readme""#] {
        assert!(sent.contains(part), "{part}: {sent}");
    }
    until(&mut task, &mut out, steady_ms(), "The task is under way: fix the readme.").await;
    cmd(&mut session, &mut out, "cancel", "task");
    assert!(said(&mut out).is_empty(), "it is not the session's");
    cmd(&mut task, &mut out, "cancel", "task");
    assert_eq!(said(&mut out).last().unwrap(), "I stopped following the task, but it may still be running.");
    cmd(&mut session, &mut out, "cancel", "");
    assert_eq!(said(&mut out), ["Cancelling the session."]);
}

#[tokio::test]
async fn without_confirm_a_task_starts_at_once() {
    let (url, _) = served(vec![fired()]);
    let mut table = table();
    table.confirm = false;
    let runner = TaskRunner::new(&table, &github("ghp_x"), &cast(&[]), &home("quick")).unwrap();
    let (mut runner, mut out) = (runner.served_by(&url).trusting_github(), Out::new(None));
    cmd(&mut runner, &mut out, "task", "fix it");
    let all = until(&mut runner, &mut out, steady_ms(), "The task is under way: fix it.").await;
    assert!(!all.iter().any(|line| line.contains("code")), "{all:?}");
}

#[tokio::test]
async fn a_task_that_github_could_not_take_is_not_asked_for() {
    let (url, _) = served(vec![(401, "{}".into())]);
    let runner = TaskRunner::new(&table(), &github("ghp_x"), &cast(&[]), &home("missing")).unwrap();
    let (mut runner, mut out) = (runner.served_by(&url), Out::new(None));
    cmd(&mut runner, &mut out, "task", "fix it");
    let line = "GitHub does not accept the token. Check the console.";
    assert_eq!(until(&mut runner, &mut out, steady_ms(), line).await, [line]);
    cmd(&mut runner, &mut out, "cancel", "");
    assert!(said(&mut out).is_empty(), "nothing waits");
}

#[tokio::test]
async fn a_check_says_what_the_owner_has_to_do_on_github() {
    let there = |body: Value| (200, body.to_string());
    let ruled = |rule: &str| vec![there(json!({})), there(json!({"protected": false})), there(json!([{"type": rule}]))];
    let mut github = github("ghp_secret");
    github.base = "team/dev".into();
    for (answers, says) in [
        (vec![there(json!({})), there(json!({"protected": true}))], None),
        (ruled("pull_request"), None),
        (ruled("deletion"), Some("does not protect")),
        (vec![(401, String::new())], Some("does not accept `github_token`")),
        (vec![(301, String::new())], Some("no repository at `repo`")),
        (vec![there(json!({})), (404, String::new())], Some("no branch like `base`")),
        (vec![(500, String::new())], Some("looking on GitHub failed: 500")),
    ] {
        let (url, asked) = served(answers);
        let found = check_github(&github, Some(&url)).await;
        match says {
            None => assert_eq!(found, Ok(())),
            Some(says) => {
                assert!(found.as_ref().is_err_and(|why| why.contains(says) && !why.contains("ghp")), "{found:?}")
            }
        }
        let asked = asked.join().unwrap();
        assert!(asked.get(1).is_none_or(|get| get.starts_with("GET /repos/o/r/branches/team%2Fdev ")), "{asked:?}");
    }
}

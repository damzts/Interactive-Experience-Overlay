mod common;

use common::{OWNER, asked_of_kaz, asks, cast, cmd, github, home, issue, kept, run, said, served, unsaid, until};
use pulse_agents::{Codes, Known, Past, SessionRunner, TaskRunner, check_github};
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
    assert_eq!(kept(&home, "task"), json!({"job": null, "pull": 12}));
}

/// Pull request 12, as GitHub tells of it.
fn pull(state: &str, merged: bool, title: &str, body: &str) -> (u16, String) {
    let head = json!({"ref": "claude/readme"});
    let pull = json!({"number": 12, "title": title, "body": body, "state": state, "merged": merged, "head": head});
    (200, pull.to_string())
}

/// A folder where the newest task opened pull request 12.
fn with_pull(name: &str) -> PathBuf {
    let home = home(name);
    std::fs::create_dir_all(home.join("cache")).unwrap();
    std::fs::write(home.join("cache/task.json"), json!({"job": null, "pull": 12}).to_string()).unwrap();
    home
}

#[tokio::test]
async fn another_round_goes_on_with_the_same_pull_request() {
    let home = with_pull("round");
    let old = pull("open", false, "The readme is fixed.", "Task id: 1-1111");
    let (url, asked) = served(vec![old.clone(), fired(), old, (200, "[]".into())]);
    let (mut runner, mut out, start) = (node(&home, &url), Out::new(None), steady_ms());
    cmd(&mut runner, &mut out, "round", "make it smaller");
    until(&mut runner, &mut out, start, "Task ready: make it smaller. The code is on your screen.").await;
    cmd(&mut runner, &mut out, "confirm", "4711");
    until(&mut runner, &mut out, start, "The task is under way: make it smaller.").await;
    // The id of the round before says nothing about this one.
    while !asked.is_finished() {
        run(&mut runner, &mut out, start).await;
    }
    let asked = asked.join().unwrap();
    assert!(asked[0].starts_with("GET /repos/o/r/pulls/12 "), "{}", asked[0]);
    assert!(asked[1].contains("Continue the pull request: 12, on the branch claude/readme"), "{}", asked[1]);
    assert!(asked[1].contains("The owner asks: make it smaller"), "{}", asked[1]);
    let kept_now = kept(&home, "task");
    assert_eq!((&kept_now["job"]["pull"], &kept_now["pull"]), (&json!(12), &json!(12)));

    // It ends once the round's own id is there, also after a restart, and one more can follow.
    drop(runner);
    out.drain();
    let body = format!("It is shorter.\n\nTask id: {}", kept_now["job"]["id"].as_str().unwrap());
    let (url, _) = served(vec![pull("open", false, "The readme is short.", &body)]);
    let mut runner = node(&home, &url);
    let all = until(&mut runner, &mut out, start + 20_000, "The task is done. The readme is short.").await;
    assert!(all.iter().any(|line| line.contains(r"pull request 12\nIt is shorter.")), "{all:?}");
    assert_eq!(kept(&home, "task"), json!({"job": null, "pull": 12}));
}

#[tokio::test]
async fn a_round_that_opened_something_new_is_found_too() {
    let home = home("round-new");
    std::fs::create_dir_all(home.join("cache")).unwrap();
    let job = json!({"id": "1-4711", "session": "session_1", "goal": "g", "began": 1, "pull": 12});
    std::fs::write(home.join("cache/task.json"), json!({"job": job, "pull": 12}).to_string()).unwrap();
    let issue = json!([{"number": 15, "title": "I could not push.", "body": "Task id: 1-4711"}]);
    let (url, _) = served(vec![pull("open", false, "Old", "Task id: 1-1111"), (200, issue.to_string())]);
    let (mut runner, mut out) = (node(&home, &url), Out::new(None));
    until(&mut runner, &mut out, steady_ms(), "The task is done. I could not push.").await;
    assert_eq!(kept(&home, "task")["pull"], 12, "the pull request is still there to go on with");
}

#[tokio::test]
async fn a_task_is_over_with_its_pull_request() {
    let nothing = "There is no open task. Ask for a new one.";
    for (merged, says) in [
        (true, "Pull request 12 is already merged. Ask for a new task."),
        (false, "Pull request 12 is already closed. Ask for a new task."),
    ] {
        let home = with_pull(&format!("over-{merged}"));
        let (url, _) = served(vec![pull("closed", merged, "The readme is fixed.", "")]);
        let (mut runner, mut out) = (node(&home, &url), Out::new(None));
        cmd(&mut runner, &mut out, "round", "make it smaller");
        assert_eq!(until(&mut runner, &mut out, steady_ms(), says).await, [says]);
        cmd(&mut runner, &mut out, "round", "make it smaller");
        assert_eq!(said(&mut out), [nothing]);
    }
}

#[tokio::test]
async fn a_round_starts_only_if_its_pull_request_can_be_read() {
    let home = with_pull("round-unread");
    let (url, _) = served(vec![(502, "{}".into())]);
    let (mut runner, mut out) = (node(&home, &url), Out::new(None));
    cmd(&mut runner, &mut out, "round", "make it smaller");
    let says = "I can't start that. Check the console.";
    assert_eq!(until(&mut runner, &mut out, steady_ms(), says).await, [says]);
    assert_eq!(kept(&home, "task")["pull"], 12, "it can be tried again");
}

/// Otherwise "on the task" would change the pull request of the one before.
#[tokio::test]
async fn a_new_task_leaves_the_last_pull_request_behind() {
    let home = with_pull("round-left");
    let (url, _) = served(vec![fired()]);
    let (mut runner, mut out) = (node(&home, &url), Out::new(None));
    cmd(&mut runner, &mut out, "task", "fix it");
    assert_eq!(kept(&home, "task")["pull"], 12, "not before it runs");
    cmd(&mut runner, &mut out, "confirm", "4711");
    until(&mut runner, &mut out, steady_ms(), "The task is under way: fix it.").await;
    cmd(&mut runner, &mut out, "cancel", "");
    said(&mut out);
    cmd(&mut runner, &mut out, "round", "make it smaller");
    assert_eq!(said(&mut out), ["There is no open task. Ask for a new one."]);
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

#[tokio::test]
async fn a_task_gets_the_text_of_the_issue_and_viewers_only_its_title() {
    let home = home("issue");
    let edited = |issue: &mut Value| {
        issue["lastEditedAt"] = json!("2026-12-01T00:00:00Z");
        issue["userContentEdits"]["nodes"] = json!([{"by": {"id": OWNER}}, {"by": {"id": OWNER}}]);
        issue["timelineItems"]["nodes"] = json!([{"by": {"id": OWNER}}]);
    };
    let (url, asked) = served(vec![issue(edited), fired()]);
    let known = Known::default();
    let (mut runner, mut out) = (node(&home, &url).knowing(known.clone()), Out::new(None));
    cmd(&mut runner, &mut out, "task", "do issue one twenty seven, and also add a test");
    let ready = "Task ready: do issue 127 (Errands read issues), and also add a test. The code is on your screen.";
    let mut all = until(&mut runner, &mut out, steady_ms(), ready).await;
    cmd(&mut runner, &mut out, "confirm", "4711");
    let started = "The task is under way: do issue 127 (Errands read issues), and also add a test.";
    all.extend(until(&mut runner, &mut out, steady_ms(), started).await);
    assert!(!all.iter().any(|line| line.contains("WHOLE PLAN")), "{all:?}");
    assert!(!asked_of_kaz(&known, "issue").await.contains("WHOLE PLAN"));

    let asked = asked.join().unwrap();
    assert!(asked[0].starts_with("POST /graphql ") && asked[0].contains("authorization: Bearer ghp_x\r\n"));
    let body = |request: &str| serde_json::from_str::<Value>(request.split_once("\r\n\r\n").unwrap().1).unwrap();
    assert_eq!(body(&asked[0])["variables"], json!({"owner": "o", "name": "r", "number": 127}));
    assert!(!asked[0].to_lowercase().contains("comment"), "{}", asked[0]);
    let sent = body(&asked[1])["text"].as_str().unwrap().to_string();
    assert!(sent.contains("The owner asks: do issue 127 (Errands read issues), and also add a test\n"), "{sent}");
    assert!(sent.contains("`Closes #127`"), "{sent}");
    let end = "is the text of issue 127.\n\n# Errands read issues\n\nTHE WHOLE PLAN\n\nDone when it works.";
    assert!(sent.ends_with(end), "{sent}");
}

#[tokio::test]
async fn only_an_issue_that_is_all_the_owners_is_handed_over() {
    let foreign = "I won't pass on issue 127. Not all of it is by the owner of the repository.";
    let unread = "I can't read issue 127. Check the console.";
    let edited = |nodes: Value| {
        issue(move |issue| {
            issue["lastEditedAt"] = json!("2026-12-01T00:00:00Z");
            issue["userContentEdits"]["nodes"] = nodes;
        })
    };
    let answer = |body: Value| (200, body.to_string());
    let nothing = |errors: Value| {
        answer(json!({"data": {"repository": {"owner": {"id": OWNER}, "issueOrPullRequest": null}}, "errors": errors}))
    };
    let mut hidden: Value = serde_json::from_str(&issue(|_| ()).1).unwrap();
    hidden["errors"] = json!([{"type": "FORBIDDEN", "message": "no", "path": ["repository", "issueOrPullRequest", "userContentEdits"]}]);
    let cases = [
        // A stranger, who may say in the text what they like.
        (
            issue(|issue| {
                issue["author"]["id"] = json!("U_stranger");
                issue["body"] = json!("author: U_owner");
            }),
            foreign,
        ),
        // An app or a bot, and an account that is gone.
        (issue(|issue| issue["author"] = json!({})), foreign),
        (issue(|issue| issue["author"] = Value::Null), foreign),
        // Somebody with write access changed the text, also if the owner did so later.
        (edited(json!([{"by": {"id": OWNER}}, {"by": {"id": "U_helper"}}, {"by": {"id": OWNER}}])), foreign),
        (edited(json!([{"by": null}])), foreign),
        (edited(json!([null])), foreign),
        (edited(json!([])), foreign),
        (issue(|issue| issue["userContentEdits"]["pageInfo"]["hasNextPage"] = json!(true)), foreign),
        // Or the title, or brought it here from another repository.
        (issue(|issue| issue["timelineItems"]["nodes"] = json!([{"by": {"id": "U_helper"}}])), foreign),
        (issue(|issue| issue["timelineItems"]["nodes"] = json!([{}])), foreign),
        (issue(|issue| *issue = json!({"__typename": "PullRequest"})), "Number 127 is a pull request, not an issue."),
        (
            nothing(json!([{"type": "NOT_FOUND", "message": "no", "path": ["repository", "issueOrPullRequest"]}])),
            "There is no issue 127.",
        ),
        (issue(|issue| issue["body"] = json!("a".repeat(16_000))), "Issue 127 is too long."),
        // What GitHub leaves out may be who edited it.
        (answer(hidden), unread),
        (
            answer(json!({"data": {"repository": null}, "errors": [{"type": "NOT_FOUND", "path": ["repository"]}]})),
            unread,
        ),
        ((401, "{}".into()), unread),
        ((502, "{}".into()), unread),
    ];
    for (n, (answer, says)) in cases.into_iter().enumerate() {
        let (url, _) = served(vec![answer]);
        let mut table = table();
        table.confirm = false;
        let runner = TaskRunner::new(&table, &github("ghp_x"), &cast(&[]), &home(&format!("unfit-{n}"))).unwrap();
        let (mut runner, mut out) = (runner.served_by(&url).trusting_github(), Out::new(None));
        cmd(&mut runner, &mut out, "task", "do issue 127");
        assert_eq!(until(&mut runner, &mut out, steady_ms(), says).await, [says], "{n}");
        cmd(&mut runner, &mut out, "cancel", "");
        assert!(said(&mut out).is_empty(), "nothing waits or runs: {n}");
    }
}

#[tokio::test]
async fn a_task_can_be_cancelled_while_its_issue_is_read() {
    let (url, asked) = served(vec![issue(|_| ())]);
    let (mut runner, mut out) = (node(&home("issue-cancelled"), &url), Out::new(None));
    cmd(&mut runner, &mut out, "task", "do issue 127");
    cmd(&mut runner, &mut out, "cancel", "");
    while !asked.is_finished() {
        run(&mut runner, &mut out, steady_ms()).await;
    }
    run(&mut runner, &mut out, steady_ms()).await;
    assert_eq!(said(&mut out), ["Cancelling the task."]);
}

/// So a task is no way around the code of a session.
#[test]
fn a_task_from_an_idea_waits_for_its_code_too() {
    let home = home("task-idea");
    std::fs::create_dir_all(home.join("cache/memory")).unwrap();
    std::fs::write(home.join("cache/memory/2026-12-22.md"), "20:31 [idea] Idea: Do issue 127 about captions.\n")
        .unwrap();
    let mut table = table();
    table.confirm = false;
    let mut runner = TaskRunner::new(&table, &github("ghp_x"), &cast(&[]), &home)
        .unwrap()
        .served_by("http://127.0.0.1:1")
        .trusting_github()
        .knowing(Known::new(Some(Past::open(&home, &[]).at("2026-12-22 21:45"))));
    let mut out = Out::new(None);
    cmd(&mut runner, &mut out, "task", "do issue 127 about captions");
    assert_eq!(said(&mut out), ["Task ready: do issue 127 about captions. The code is on your screen."]);
    assert_eq!(std::fs::read_to_string(home.join("cache/task.json")).ok(), None, "nothing was started");
}

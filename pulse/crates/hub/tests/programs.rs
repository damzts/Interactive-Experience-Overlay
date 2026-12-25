//! A program that the hub starts by the `run` of its pass. This test's own program stands in for it.

use pulse_core::{Limits, Pass, Passes};
use pulse_hub::{Hub, gate, host::programs};
use pulse_link::{Join, Link};
use pulse_wire::Down;
use serde_json::json;
use std::{
    env,
    io::ErrorKind,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::net::TcpListener;

/// Joins with what the hub handed it, shows something, and ends when it is told to.
#[tokio::test]
#[ignore = "the hub starts it"]
async fn lamp() {
    let given = |name: &str| env::var(name).unwrap();
    let hear = vec!["lamp.break".to_string()];
    let join = Join { who: given("PULSE_WHO"), key: Some(given("PULSE_KEY")), hear, ..Join::default() };
    let mut link = Link::join(&given("PULSE_URL"), join).await.unwrap();
    let id = format!("lamp-{}", std::process::id());
    link.say("stage.put", json!({"id": id, "kind": "lamp", "props": {}})).await.unwrap();
    while !matches!(link.recv().await, Ok(Some(Down::Signal(_)) | None) | Err(_)) {}
}

/// Says that it is there by a connection, and holds that for as long as it runs.
#[test]
#[ignore = "the hub starts it"]
fn stays() {
    let url = env::var("PULSE_URL").unwrap();
    let _there = std::net::TcpStream::connect(url.trim_start_matches("ws://").trim_end_matches("/ws")).unwrap();
    // The input ends when the hub lets go of it.
    let _ = std::io::stdin().read_line(&mut String::new());
}

fn pass(keeps: bool, run: Vec<String>) -> Pass {
    let topics = |topic: &str| vec![topic.to_string()];
    Pass { who: "lamp".into(), run, keeps, say: topics("stage.put"), hear: topics("lamp.break"), ..Pass::default() }
}

async fn hub(keeps: bool) -> Arc<Hub> {
    let me = env::current_exe().unwrap().display().to_string();
    let run = [me.as_str(), "lamp", "--exact", "--ignored"].map(String::from).to_vec();
    let limits = Limits { restart_ms: 20, restart_max_ms: 80, ..Limits::default() };
    let hub = Hub::with_limits(Passes::new(vec![pass(keeps, run)]), limits);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = listener.local_addr().unwrap();
    programs(&hub, at, Path::new("")).unwrap();
    let router = gate::router(hub.clone());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    hub
}

/// The lamps that were lit so far, and how many the hub took away.
fn seen(hub: &Hub) -> (usize, usize) {
    let bus = hub.bus();
    let count = |topic: &str| bus.recent().filter(|s| s.topic == topic && s.from == "lamp").count();
    (count("stage.put"), count("stage.clear"))
}

async fn until(what: &str, holds: impl Fn() -> bool) {
    let start = Instant::now();
    while !holds() {
        assert!(start.elapsed() < Duration::from_secs(10), "never: {what}");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_is_started_with_what_it_needs_and_again_when_it_ends() {
    let hub = hub(false).await;
    until("it joins and says something", || seen(&hub) == (1, 0)).await;
    hub.say("test", "lamp.break", json!({}), None).unwrap();
    until("another one, on a clean stage", || seen(&hub) == (2, 1)).await;
    let part = hub.bus().health().parts.into_iter().find(|part| part.who == "lamp").unwrap();
    assert_eq!((part.down, part.stops), (None, 1));
    hub.say("test", "lamp.break", json!({}), None).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn what_it_shows_stays_if_its_pass_says_so() {
    let hub = hub(true).await;
    until("it joins and says something", || seen(&hub).0 == 1).await;
    hub.say("test", "lamp.break", json!({}), None).unwrap();
    until("another one", || seen(&hub).0 == 2).await;
    assert_eq!(seen(&hub).1, 0);
    hub.say("test", "lamp.break", json!({}), None).unwrap();
}

#[tokio::test]
async fn if_one_cannot_start_none_of_the_others_runs_on() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let me = env::current_exe().unwrap().display().to_string();
    let stays = pass(false, [me.as_str(), "stays", "--exact", "--ignored"].map(String::from).to_vec());
    let missing = Pass { who: "other".into(), ..pass(false, vec!["no-such-program".into()]) };
    let hub = Hub::new(Passes::new(vec![stays, missing]));
    let why = programs(&hub, listener.local_addr().unwrap(), Path::new("")).unwrap_err().to_string();
    assert!(why.contains("the [[pass]] for other"), "{why}");
    // It calls before it looks at its input, so it always gets this far.
    listener.set_nonblocking(true).unwrap();
    let began = Instant::now();
    let mut held = loop {
        match listener.accept() {
            Ok((held, _)) => break held,
            Err(_) => assert!(began.elapsed() < Duration::from_secs(10), "it never called"),
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    held.set_nonblocking(false).unwrap();
    held.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let end = std::io::Read::read(&mut held, &mut [0]);
    assert!(!matches!(&end, Err(e) if [ErrorKind::TimedOut, ErrorKind::WouldBlock].contains(&e.kind())), "it runs on");
}

#[tokio::test]
async fn one_that_is_not_there_is_told_at_the_start_and_nobody_can_guess_its_key() {
    let at = "127.0.0.1:1".parse().unwrap();
    let hub = Hub::new(Passes::new(vec![pass(false, vec!["no-such-program".into()])]));
    let why = programs(&hub, at, Path::new("")).unwrap_err().to_string();
    assert!(why.contains("the [[pass]] for lamp"), "{why}");
    let key = |hub: &Hub| hub.bus().passes()[0].key.as_ref().unwrap().reveal().unwrap().to_string();
    let other = Hub::new(Passes::new(vec![pass(false, vec!["no-such-program".into()])]));
    assert!(key(&hub).len() == 32 && key(&hub) != key(&other));
}

//! A feature that comes with Pulse does the same in a program of its own, and can be replaced by somebody else's.

use pulse_link::{Join, Link};
use pulse_wire::{Down, Signal};
use serde_json::{Value, json};
use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    process::{Child, Command},
    time::Duration,
};
use tokio::time::timeout;

struct Pulse {
    child: Child,
    url: String,
}

impl Drop for Pulse {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Pulse with a vote and this in its file too, and a program that may give commands and chat. No persona is there who would.
async fn pulse(name: &str, more: &str) -> (Pulse, Link) {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("elsewhere-{name}"));
    fs::create_dir_all(&home).unwrap();
    let test = "[[pass]]\nwho = 'test'\nkey = 'k'\nsay = ['host.cmd', 'twitch.chat']\nhear = ['**']\n";
    let vote = "[vote]\nabout = ['theme']\nevery_minutes = 0\n";
    fs::write(home.join("pulse.toml"), format!("{test}{vote}{more}")).unwrap();
    fs::write(home.join("world.toml"), "").unwrap();
    let at = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let mut command = Command::new(env!("CARGO_BIN_EXE_pulse"));
    let child = command.args(["--config", "pulse.toml", "--bind", &at]).current_dir(&home).spawn().unwrap();
    let pulse = Pulse { child, url: format!("ws://{at}/ws") };
    let join = || Join { who: "test".into(), key: Some("k".into()), hear: vec!["**".into()], ..Join::default() };
    for _ in 0..200 {
        if let Ok(link) = Link::join(&pulse.url, join()).await {
            return (pulse, link);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("it does not start");
}

async fn hears(link: &mut Link, what: impl Fn(&Signal) -> bool) -> Option<Signal> {
    let found = async {
        loop {
            match link.recv().await.unwrap().expect("the hub is there") {
                Down::Signal(sig) if what(&sig) => return sig,
                Down::Nope { why, .. } => panic!("{why}"),
                _ => {}
            }
        }
    };
    timeout(Duration::from_millis(500), found).await.ok()
}

fn is_ballot(sig: &Signal) -> bool {
    sig.topic == "stage.put" && sig.body["kind"] == "vote"
}

/// Has the host open a vote and a viewer answer. What the vote node showed and said, without the time that is left.
async fn vote(link: &mut Link) -> Vec<Value> {
    // The node may still be on its way, and hears nothing before it is there.
    let mut first = None;
    for _ in 0..40 {
        link.say("host.cmd", json!({"cmd": "vote", "args": ""})).await.unwrap();
        first = hears(link, is_ballot).await;
        if first.is_some() {
            break;
        }
    }
    let first = first.expect("a vote opens");
    let chat = json!({"id": "1", "room": "r", "login": "vee", "user_id": "9", "display": "Vee", "text": "!2"});
    link.say("twitch.chat", chat).await.unwrap();
    let mut second = None;
    for _ in 0..10 {
        second = second.or(hears(link, |sig| is_ballot(sig) && sig.body["props"]["answers"][1]["count"] == 1).await);
    }
    let seen = [first, second.expect("the answer counts")];
    let told = |sig: Signal| json!([sig.from, sig.body["props"]["question"], sig.body["props"]["answers"]]);
    seen.map(told).into()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_vote_is_the_same_in_a_program_of_its_own() {
    let moved = "[[pass]]\nwho = 'vote'\nrun = ['pulse', '--node']\n";
    let ((_here, mut here), (_there, mut there)) = tokio::join!(pulse("here", ""), pulse("there", moved));
    let (inside, apart) = tokio::join!(vote(&mut here), vote(&mut there));
    assert_eq!(inside, apart);
    assert_eq!(inside[0][0], "vote");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_of_yours_can_take_the_place_of_a_feature() {
    let (pulse, mut link) = pulse("mine", "[[pass]]\nwho = 'vote'\nkey = 'mine'\n").await;
    let hear = vec!["host.cmd".to_string()];
    let join = Join { who: "vote".into(), key: Some("mine".into()), hear, ..Join::default() };
    let mut mine = Link::join(&pulse.url, join).await.unwrap();
    let Some(Down::Ready { denied, .. }) = mine.recv().await.unwrap() else { panic!("it may not join") };
    assert!(denied.is_empty(), "it hears what the feature did, and nobody had to write that down");

    link.say("host.cmd", json!({"cmd": "vote", "args": ""})).await.unwrap();
    assert!(matches!(mine.recv().await, Ok(Some(Down::Signal(sig))) if sig.topic == "host.cmd"));
    let tea = json!({"id": "vote", "kind": "vote", "props": {"question": "Tea?", "answers": []}});
    mine.say("stage.put", tea).await.unwrap();
    let shown = hears(&mut link, is_ballot).await.expect("it is on stage");
    assert_eq!(shown.body["props"]["question"], "Tea?", "the feature that comes with Pulse is not there");

    mine.say("host.now", json!({})).await.unwrap();
    assert!(matches!(mine.recv().await, Ok(Some(Down::Nope { .. }))), "it may do no more than the feature");
}

#[test]
fn a_node_that_no_hub_started_says_what_is_missing() {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("elsewhere-alone");
    fs::create_dir_all(&home).unwrap();
    fs::write(home.join("pulse.toml"), "[vote]\nabout = ['theme']").unwrap();
    let told = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_pulse")).args(args).current_dir(&home).output().unwrap();
        assert!(!out.status.success());
        String::from_utf8_lossy(&out.stderr).to_string()
    };
    assert!(told(&["--node"]).contains("there is no PULSE_URL"));
    for other in ["--demo", "--check", "--dev-open"] {
        assert!(told(&["--node", other]).contains("usage"), "{other}");
    }
}

//! What the tests of sessions and of tasks share. Neither uses all of it.
#![allow(dead_code)]

use anthropic::transport::mock::MockHttpClient;
use pulse_agents::{Kit, Known, ResponderNode, budget::Budget};
use pulse_link::{Node, Out};
use pulse_settings::{
    cast::{Cast, Persona, Shared},
    config::Responder,
    jobs::GitHub,
};
use pulse_wire::Signal;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// Ene is the main one and speaks English, and Kaz speaks Spanish.
pub fn cast(deny: &[&str]) -> Cast {
    let kaz = Persona { languages: vec!["Spanish".into()], ..Persona::new("kaz", "Kaz", "a robot") };
    let deny = deny.iter().map(|d| d.to_string()).collect();
    let shared = Shared { main: Some("ene".into()), deny, ..Default::default() };
    Cast::new(shared, vec![Persona::new("ene", "Ene", "a tease"), kaz]).unwrap()
}

pub fn github(token: &str) -> GitHub {
    serde_json::from_value(json!({"github_token": token, "repo": "https://github.com/o/r", "base": "dev"})).unwrap()
}

/// A folder like the one `pulse.toml` is in, with one skill.
pub fn home(name: &str) -> PathBuf {
    let home = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("job-{}-{name}", env!("CARGO_CRATE_NAME")));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("skills/dev")).unwrap();
    std::fs::write(home.join("skills/dev/SKILL.md"), "---\nname: dev\ndescription: d\n---\n").unwrap();
    home
}

/// Two agents, and a text that can be added to a job.
pub fn kit(home: &Path) -> Kit {
    let agents = json!({
        "coder": {"description": "Changes code.", "instructions": "Be brief.", "skills": ["skills/dev", "pdf"], "effort": "high"},
        "reviewer": {"description": "Reports defects.", "opens": ["issue"], "model": "haiku", "max_usd": 2.0},
    });
    let context = [("style", "style.md"), ("more", "skills/more")].map(|(name, at)| (name.into(), at.into())).into();
    let key = pulse_core::Secret::from("FAKE-KEY".to_string());
    Kit::new(serde_json::from_value(agents).unwrap(), context, &[&key], home)
}

/// What the host asks for, as the gate passes it on.
pub fn asks(cmd: &str, args: &str) -> Signal {
    let body = json!({"args": args});
    Signal { n: 1, at: 0, topic: format!("do.{cmd}"), from: "host-gate".into(), re: None, root: 1, depth: 0, body }
}

pub fn cmd(node: &mut impl Node, out: &mut Out, cmd: &str, args: &str) {
    node.on_signal(&asks(cmd, args), out);
}

/// Lets calls finish. `now` decides whether another poll is due.
pub async fn run(node: &mut impl Node, out: &mut Out, now: u64) {
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        node.on_tick(now, out);
    }
}

/// Topics said, with a line's text in place of the offer topic and a card's tone, text and note
/// in place of the stage's. A card that is only renewed is left out.
pub fn said(out: &mut Out) -> Vec<String> {
    out.drain()
        .into_iter()
        .map(|(topic, body, _)| match body["text"].as_str() {
            Some(text) => text.to_string(),
            None if topic == "stage.put" => {
                let card = &body["props"];
                format!("[{}] {} / {}", card["state"], card["what"], card["note"]).replace('"', "")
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

/// What the runner has written down, `session` or `task`.
pub fn kept(home: &Path, kind: &str) -> Value {
    serde_json::from_slice(&std::fs::read(home.join(format!("cache/{kind}.json"))).unwrap()).unwrap()
}

/// A model's choice of agent.
pub fn picks(name: &str) -> String {
    json!({"id": "msg_1", "type": "message", "role": "assistant", "model": "claude-haiku-5-5", "stop_reason": "end_turn",
        "stop_sequence": null, "usage": {"input_tokens": 100, "output_tokens": 10},
        "content": [{"type": "text", "text": json!({"agent": name}).to_string()}]})
    .to_string()
}

/// The request when the host asks `kaz` something.
async fn request_to_kaz(known: &Known, name: &str) -> Value {
    let api = MockHttpClient::new();
    api.push_json(200, picks(""));
    let budget = Budget::open(5.0, &home(&format!("ask-{name}")), "responder");
    let node = ResponderNode::new(Responder::default(), &cast(&[]), Some(api.client()), budget);
    let mut node = node.knowing(known.clone());
    let body = json!({"args": "how is it going?", "to": "kaz"});
    let sig =
        Signal { n: 1, at: 0, topic: "do.talk".into(), from: "host-gate".into(), re: None, root: 1, depth: 0, body };
    node.on_signal(&sig, &mut Out::new(None));
    for _ in 0..100 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        if !api.requests().is_empty() {
            break;
        }
    }
    api.last_request().json()
}

/// What `kaz` is told to be and to do.
pub async fn system_of_kaz(known: &Known, name: &str) -> String {
    let system = &request_to_kaz(known, name).await["system"];
    system.as_str().or(system[0]["text"].as_str()).unwrap().into()
}

/// What is sent to the model when the host asks `kaz` something.
pub async fn asked_of_kaz(known: &Known, name: &str) -> String {
    let request = request_to_kaz(known, name).await;
    assert_eq!(request["system"].to_string().contains("<jobs>"), request["messages"].to_string().contains("<jobs>"));
    request["messages"][0]["content"]
        .as_str()
        .map(String::from)
        .unwrap_or_else(|| request["messages"][0]["content"][0]["text"].as_str().unwrap().into())
}

/// Answers each request with the next of `answers`, and gives back what was asked.
pub fn served(answers: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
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

/// Goes on until `last` is said.
pub async fn until(runner: &mut impl Node, out: &mut Out, now: u64, last: &str) -> Vec<String> {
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

/// Who has the repository, in what GitHub says about an issue.
pub const OWNER: &str = "U_owner";

/// What GitHub says about an issue of the owner. `change` makes it another one.
pub fn issue(change: impl FnOnce(&mut Value)) -> (u16, String) {
    let none = json!({"pageInfo": {"hasNextPage": false}, "nodes": []});
    let mut issue = json!({"__typename": "Issue", "title": "Errands read issues", "body": "THE WHOLE PLAN\n\nDone when it works.",
        "lastEditedAt": null, "author": {"id": OWNER}, "userContentEdits": none, "timelineItems": none});
    change(&mut issue);
    (200, json!({"data": {"repository": {"owner": {"id": OWNER}, "issueOrPullRequest": issue}}}).to_string())
}

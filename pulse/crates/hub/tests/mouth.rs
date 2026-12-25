//! What agents offer, and what the real mouth takes of it, without a hub between them. It is here
//! because `agents` and `persona` do not know each other.

#[path = "../../agents/tests/common/mod.rs"]
mod common;

use common::{asks, cast, cmd, github, home, kept, run, served};
use pulse_agents::{
    TaskRunner,
    floor::{Floor, hold_ms, start_ms},
};
use pulse_link::{Node, Out, steady_ms};
use pulse_persona::{
    MouthNode,
    mouth::{self, Act, Mouth},
};
use pulse_settings::jobs::TaskTable;
use pulse_wire::{
    Signal,
    persona::{Kind, Mood},
};
use serde_json::{Value, json};

/// The floor and the real mouth, without a hub between them.
struct Room {
    floor: Floor<&'static str>,
    mouth: Mouth,
    said: Vec<String>,
}

impl Room {
    fn new(lines: &[&'static str]) -> Self {
        let mut floor = Floor::default();
        floor.begin(lines.iter().copied(), 0);
        Self { floor, mouth: Mouth::new("main", &["denied".into()]), said: vec![] }
    }

    fn hear(&mut self, acts: Vec<Act>, now: u64) {
        for act in acts {
            match act {
                Act::Speak(speak) => {
                    self.floor.speaking(&speak.line_id, now);
                    self.said.push(speak.text);
                }
                Act::Done { done, .. } => self.floor.finished(&done.line_id, done.outcome, now),
            }
        }
    }

    fn offer(&mut self, id: &str, kind: Kind, text: &str, now: u64) {
        let line = mouth::Line {
            id: id.into(),
            text: text.into(),
            kind,
            mood: Mood::Neutral,
            source: format!("{kind:?}"),
            asked: false,
            persona: None,
            about: None,
        };
        let acts = self.mouth.offer(line, now);
        self.hear(acts, now);
    }

    fn run(&mut self, from: u64, to: u64) {
        for now in (from..to).step_by(100) {
            let acts = self.mouth.tick(now);
            self.hear(acts, now);
            if let Some((id, line)) = self.floor.next(now) {
                self.offer(&id, Kind::Huddle, line, now);
            }
        }
    }
}

#[test]
fn it_is_said_in_order_and_then_it_is_over() {
    let mut room = Room::new(&["one", "two", "three", "idea"]);
    room.run(0, 20_000);
    assert_eq!(room.said, ["one", "two", "three", "idea"]);
    assert!(!room.floor.busy());
}

#[test]
fn whoever_else_speaks_goes_first_and_only_the_end_comes_after() {
    let mut room = Room::new(&["one", "two", "three", "idea"]);
    room.run(0, 1_000);
    room.offer("reply-1", Kind::Reply, "Vee, hello.", 1_000);
    room.run(1_000, 60_000);
    assert_eq!(room.said, ["one", "Vee, hello.", "idea"]);

    let mut room = Room::new(&["one", "two", "idea"]);
    room.run(0, 1_000);
    // The host talks for ten seconds.
    for now in (1_000..11_000).step_by(100) {
        room.floor.host_spoke(now);
        room.run(now, now + 100);
    }
    assert_eq!(room.said, ["one"]);
    room.run(11_000, 11_000 + start_ms() - 200);
    assert_eq!(room.said, ["one"], "it may be a breath");
    room.run(11_000 + start_ms() - 200, 30_000);
    assert_eq!(room.said, ["one", "idea"]);
}

#[test]
fn it_never_starts_over_the_host_or_an_open_vote_and_does_not_wait_forever() {
    let mut room = Room::new(&["one", "idea"]);
    room.floor.host_spoke(0);
    room.run(0, start_ms());
    assert!(room.said.is_empty(), "the host has just spoken");

    let mut room = Room::new(&["one", "two", "idea"]);
    room.run(0, 1_000);
    room.floor.vote_opened(1_000, 60_000);
    room.run(1_000, 61_000);
    assert_eq!(room.said, ["one"], "chat is voting");
    room.run(61_000, 70_000);
    assert_eq!(room.said, ["one", "idea"]);

    let mut room = Room::new(&["one", "idea"]);
    room.floor.host_spoke(hold_ms() - 1_000);
    room.run(hold_ms() - 1_000, hold_ms() + 60_000);
    assert!(room.said.is_empty() && !room.floor.busy(), "it is old by now");
}

#[test]
fn a_line_that_the_mouth_never_takes_does_not_block_the_next_huddle() {
    let mut room = Room::new(&["denied", "denied"]);
    room.run(0, 60_000);
    assert!(room.said.is_empty() && !room.floor.busy());
}

/// The lines in `out` that the mouth refuses, and why.
fn unsaid(mouth: &mut MouthNode, out: &mut Out) -> Vec<Value> {
    let mut heard = Out::new(None);
    for (topic, body, re) in out.drain() {
        let sig = Signal { n: 2, at: 0, topic, from: "runner".into(), re, root: 1, depth: 1, body };
        mouth.on_signal(&sig, &mut heard);
    }
    heard.drain().into_iter().filter(|(topic, ..)| topic == "persona.done").map(|(_, body, _)| body).collect()
}

#[tokio::test]
async fn she_always_says_what_came_of_a_command() {
    let table: TaskTable = serde_json::from_value(json!({"routine": "trig_1", "routine_token": "FAKE"})).unwrap();
    let fired = json!({"type": "routine_fire", "claude_code_session_id": "session_1"}).to_string();
    // One that does not start, and one that is cancelled. The mouth takes little from one source in a second.
    for (name, answer) in [("refused", (401, "{}".into())), ("cancelled", (200, fired))] {
        let (url, _) = served(vec![answer]);
        let home = home(name);
        let mut runner = TaskRunner::new(&table, &github("ghp_x"), &cast(&[]), &home)
            .unwrap()
            .coded(|| "4711".into())
            .served_by(&url)
            .trusting_github();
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

//! What agents offer, and what the real mouth takes of it, without a hub between them. It is here
//! because `agents` and `persona` do not know each other.

#[path = "../../agents/tests/common/mod.rs"]
mod common;

use common::{asks, cast, cmd, github, home, kept, run, served};
use pulse_agents::TaskRunner;
use pulse_link::{Node, Out, steady_ms};
use pulse_persona::MouthNode;
use pulse_settings::jobs::TaskTable;
use pulse_wire::Signal;
use serde_json::{Value, json};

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

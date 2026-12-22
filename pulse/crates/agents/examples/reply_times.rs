//! Measures how long replies take, with the persona, the model and the key in `pulse.toml`:
//! `cargo run -p pulse-agents --example reply_times [calls]`. It costs money. Its cap is $0.05 in 24 hours, or
//! `max_usd` under `[responder]` if that is less, and it does not count toward the hub's own.

use pulse_agents::{ResponderNode, budget::Budget};
use pulse_core::config::{Config, Responder};
use pulse_link::{Node, Out};
use pulse_wire::Signal;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{Duration, Instant},
};

const MAX_USD: f64 = 0.05;

/// What viewers and hosts say, short and long.
const SAID: [&str; 8] = [
    "hi",
    "how are you today?",
    "what do you think of this boss, should we fight it now or go back and level up first?",
    "hola, ¿qué juego es este?",
    "tell me a joke about programmers",
    "why is the sky blue, and is it the same on Mars? explain it like I am five",
    "gg that was close",
    "cuéntame qué harías tú si fueras la streamer por un día y nadie te pudiera decir que no",
];

fn signal(n: u64, topic: &str, body: Value) -> Signal {
    Signal { n, at: 0, topic: topic.into(), from: "test".into(), re: None, root: n, depth: 0, body }
}

/// Makes the calls one after another and prints how long they took.
async fn measure(
    kind: &str,
    mut node: ResponderNode,
    calls: u64,
    name: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut took, mut failed) = (vec![], 0);
    for n in 1..=calls {
        let said = SAID[n as usize % SAID.len()];
        // The host's and a viewer's instructions differ, so both are measured.
        let heard = if n % 2 == 0 {
            signal(n, "host.cmd", json!({"cmd": "talk", "args": said}))
        } else {
            let text = format!("{name} {said}");
            let body = json!({"id": "m", "room": "r", "login": "l", "user_id": n.to_string(), "display": "Vee",
                "text": text, "badges": [], "at": 0});
            signal(n, "twitch.chat", body)
        };
        let (mut out, began) = (Out::new(None), Instant::now());
        node.on_signal(&heard, &mut out);
        let end = loop {
            let end = out
                .drain()
                .into_iter()
                .find(|(topic, ..)| topic == "persona.offer.reply" || topic == "responder.unavailable");
            if let Some(end) = end {
                break end;
            }
            if began.elapsed() > Duration::from_secs(70) {
                return Err("no answer and no failure, so a message was ignored".into());
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
            node.on_tick(0, &mut out);
        };
        let ms = began.elapsed().as_millis() as u64;
        // A reply that was made and then not said, such as an empty one, took its time as well.
        let why = end.1["why"].as_str().unwrap_or_default();
        if why.is_empty() || why.starts_with("the answer was not said") {
            took.push(ms);
        } else {
            failed += 1;
            println!("{kind}: failed after {ms} ms: {why}");
        }
    }
    took.sort_unstable();
    let at = |percent: usize| took.get((took.len() * percent).div_ceil(100).max(1) - 1).copied().unwrap_or(0);
    println!("{kind}: {} replies, {failed} failed", took.len());
    println!("{kind}: median {} ms, 90% {} ms, 95% {} ms, longest {} ms", at(50), at(90), at(95), at(100));
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let calls: u64 = std::env::args().nth(1).map_or(Ok(20), |n| n.parse())?;
    let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let config = Config::parse(&std::fs::read_to_string(home.join("pulse.toml"))?)?;
    let (cast, key) = (config.cast().ok_or("[persona] is missing")?, config.claude.api_key.reveal());
    let client = anthropic::Client::builder().api_key(key.ok_or("[claude] has no `api_key`")?).max_retries(0);
    let client = client.timeout(Duration::from_secs(60)).build()?;
    let asked = config.responder.unwrap_or_default();
    let max_usd = asked.max_usd.min(MAX_USD);
    let responder = Responder { gap_seconds: 0, viewer_gap_seconds: 0, max_usd, ..asked };
    let budget = Budget::open(max_usd, &home, "reply-times");
    let name = cast.get(None).who.name.clone();
    println!("model {:?}, cap ${max_usd}", responder.model);

    // Side by side, so that both meet the same network.
    let node =
        |watched| ResponderNode::new(responder.clone(), &cast, Some(client.clone()), budget.clone()).watched(watched);
    tokio::try_join!(measure("whole", node(false), calls, &name), measure("streamed", node(true), calls, &name))?;
    println!("spent ${:.5}", budget.spent_usd());
    Ok(())
}

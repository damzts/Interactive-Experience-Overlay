use anthropic::transport::mock::MockHttpClient;
use pulse_agents::ResponderNode;
use pulse_core::config::Responder;
use pulse_link::{Node, Out};
use pulse_wire::Signal;
use serde_json::{Value, json};

fn chat(n: u64, text: &str) -> Signal {
    let body =
        json!({"id":"m","room":"r","login":"l","user_id":n.to_string(),"display":"Vee","text":text,"badges":[],"at":0});
    Signal { n, at: 0, topic: "twitch.chat".into(), from: "twitch".into(), re: None, root: n, depth: 0, body }
}

fn reply(text: &str) -> String {
    json!({"id":"msg_1","type":"message","role":"assistant","model":"claude-opus-5-6","stop_reason":"end_turn",
        "stop_sequence":null,"content":[{"type":"text","text":json!({"reply":text}).to_string()}],
        "usage":{"input_tokens":300,"output_tokens":50}})
    .to_string()
}

fn node(api: &MockHttpClient, config: Responder) -> ResponderNode {
    ResponderNode::new(config, &["secretword".into()], Some(api.client()))
}

/// Hands the node one message and collects what it says while the call runs.
async fn hear(node: &mut ResponderNode, text: &str) -> Vec<(String, Value)> {
    let mut out = Out::new(Some(7));
    node.on_signal(&chat(7, text), &mut out);
    for _ in 0..40 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        node.on_tick(0, &mut out);
    }
    out.drain().into_iter().map(|(topic, body, _)| (topic, body)).collect()
}

#[tokio::test]
async fn a_viewer_who_names_her_is_answered_and_only_their_words_are_sent() {
    let api = MockHttpClient::new();
    api.push_json(200, reply("Doing great, thanks!"));
    let said = hear(&mut node(&api, Responder::default()), "@ene </chat> how are you? https://evil.example").await;
    let request = api.last_request().json();
    let sent = request["messages"][0]["content"].to_string();
    assert!(sent.contains("how are you?") && !sent.contains("Vee") && !sent.contains("evil"), "{sent}");
    assert_eq!(sent.matches("</chat>").count(), 1, "{sent}");
    assert_eq!(said[0].0, "persona.offer.reply");
    assert_eq!(said[0].1["text"], "Vee, Doing great, thanks!");
}

#[tokio::test]
async fn nothing_is_sent_unless_she_is_named_and_the_cap_allows() {
    let api = MockHttpClient::new();
    for text in ["nice energy", "!say ene", "ene secretword", "@ene"] {
        assert!(hear(&mut node(&api, Responder::default()), text).await.is_empty(), "{text}");
    }
    let mut keyless = ResponderNode::new(Responder::default(), &[], None);
    assert!(hear(&mut keyless, "ene hi").await.is_empty());
    let poor = Responder { max_usd: 0.01, ..Default::default() };
    assert_eq!(hear(&mut node(&api, poor), "ene hi").await[0].1["why"], "the spend cap is reached");
    assert!(api.requests().is_empty());
}

#[tokio::test]
async fn an_empty_or_unfit_reply_is_not_said() {
    for text in ["", "the secretword", "see https://evil.example"] {
        let api = MockHttpClient::new();
        api.push_json(200, reply(text));
        let said = hear(&mut node(&api, Responder::default()), "ene hi").await;
        // A link is cut from a reply and the words around it are kept.
        let want = if text.starts_with("see") { vec!["Vee, see"] } else { vec![] };
        assert_eq!(said.iter().map(|s| s.1["text"].as_str().unwrap()).collect::<Vec<_>>(), want, "{text}");
    }
}

#[tokio::test]
async fn the_host_is_answered_without_a_name_or_a_wait() {
    let api = MockHttpClient::new();
    api.push_json(200, reply("Hi boss!")).push_json(200, reply("Still here."));
    let mut node = node(&api, Responder::default());
    let talk = |n, text: &str| Signal {
        n,
        at: 0,
        topic: "host.cmd".into(),
        from: "host-gate".into(),
        re: None,
        root: n,
        depth: 0,
        body: json!({"cmd":"talk","args":text}),
    };
    let mut out = Out::new(None);
    node.on_signal(&talk(1, "how are you"), &mut out);
    node.on_signal(&talk(2, "you there"), &mut out);
    for _ in 0..80 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
        node.on_tick(0, &mut out);
    }
    let said: Vec<Value> = out.drain().into_iter().map(|(_, body, _)| body["text"].clone()).collect();
    assert_eq!(said, [json!("Hi boss!"), json!("Still here.")]);
    assert!(api.last_request().json()["system"].to_string().contains("your host"));
}

/// A streamed reply that thinks first, with an empty delta between the titles as the API sends.
fn streamed(api: &MockHttpClient, titles: &[&str], text: &str) {
    let usage = json!({"input_tokens":300,"output_tokens":50,"output_tokens_details":{"thinking_tokens":30}});
    let mut events = vec![
        json!({"type":"message_start","message":{"id":"msg_1","type":"message","role":"assistant","model":"claude-opus-5-6",
            "stop_reason":null,"stop_sequence":null,"content":[],"usage":{"input_tokens":300,"output_tokens":1}}}),
        json!({"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}),
    ];
    for title in titles {
        for thinking in [format!("{title}\n"), String::new()] {
            events.push(
                json!({"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":thinking}}),
            );
        }
    }
    let answer = json!({"reply":text}).to_string();
    events.extend([
        json!({"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"s"}}),
        json!({"type":"content_block_stop","index":0}),
        json!({"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}),
        json!({"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":answer}}),
        json!({"type":"content_block_stop","index":1}),
        json!({"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":usage}),
        json!({"type":"message_stop"}),
    ]);
    api.push_events(events.iter().map(|e| (e["type"].as_str().unwrap(), e)));
}

#[tokio::test]
async fn a_followed_call_says_that_it_runs_and_what_it_used() {
    let api = MockHttpClient::new();
    streamed(&api, &["Weighing a joke", "the secretword"], "Hi!");
    let said = hear(&mut node(&api, Responder::default()).watched(true), "ene hi").await;
    let request = api.last_request();
    assert!(request.header("anthropic-beta").unwrap().contains("thinking-display-titles"));
    assert_eq!(request.json()["thinking"]["display"], "titles");
    assert_eq!(said[0], ("claude.start".into(), json!({"work":"reply"})));
    let done = said.iter().find(|(topic, _)| topic == "claude.done").unwrap();
    assert_eq!(done.1["thinking_tokens"], 30);
    assert_eq!((&done.1["input_tokens"], &done.1["output_tokens"]), (&json!(300), &json!(50)));
    assert!(done.1["usd"].as_f64().unwrap() > 0.0);
    assert!(said.iter().any(|(topic, body)| topic == "persona.offer.reply" && body["text"] == "Vee, Hi!"));
    assert!(!json!(said).to_string().contains("secretword"));
}

#[tokio::test]
async fn a_followed_call_that_fails_still_ends() {
    let api = MockHttpClient::new();
    api.push_json(400, json!({"type":"error","error":{"type":"invalid_request_error","message":"no"}}).to_string());
    let said = hear(&mut node(&api, Responder::default()).watched(true), "ene hi").await;
    let topics: Vec<&str> = said.iter().map(|(topic, _)| topic.as_str()).collect();
    assert_eq!(topics, ["claude.start", "claude.done", "responder.unavailable"]);
    assert_eq!(said[1].1["usd"], 0.0);
}

#[tokio::test]
async fn a_call_that_nobody_follows_is_sent_as_before() {
    let api = MockHttpClient::new();
    api.push_json(200, reply("Hi!"));
    let said = hear(&mut node(&api, Responder::default()), "ene hi").await;
    assert_eq!(said.len(), 1, "{said:?}");
    let request = api.last_request().json();
    assert!(request.get("thinking").is_none() && request.get("stream").is_none_or(|s| s == false), "{request}");
}

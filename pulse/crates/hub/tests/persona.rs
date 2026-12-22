//! `!say`, `!shush`, `!read` and idle lines through the real hub, with the passes the nodes bring.

use pulse_hub::{Hub, Pass, Passes, host};
use pulse_link::{Join, Link};
use pulse_persona::{
    ChatReaderNode, HostCaption, HostGate, IdleNode, MouthNode, Presenter, VoiceNode,
    phrasebook::Phrasebook,
    voice::{Synth, clip_name},
};
use pulse_wire::{Down, Signal, cue, persona, stage};
use pulse_world::{AmbianceNode, LensNode};
use serde_json::{Value, json};
use std::{sync::Arc, time::Duration};

async fn start() -> (Arc<Hub>, Link) {
    start_hearing("'stage.**', 'persona.**'").await
}

async fn start_hearing(topics: &str) -> (Arc<Hub>, Link) {
    start_named(topics, &[]).await
}

async fn start_named(topics: &str, names: &[&str]) -> (Arc<Hub>, Link) {
    let hub = Hub::new(Passes::default());
    host(hub.clone(), HostGate::new(Some("7".into()), names.iter().map(|n| n.to_string()).collect())).await.unwrap();
    host(hub.clone(), MouthNode::new("main", &[])).await.unwrap();
    host(hub.clone(), Presenter::default()).await.unwrap();
    // A second look at the bus from inside, with the face's eyes plus the persona's.
    let hear: Vec<String> = topics.split(", ").map(|t| t.trim_matches('\'').into()).collect();
    hub.bus().admit(Pass { who: "tester".into(), hear: hear.clone(), ..Default::default() }).unwrap();
    let join = Join { who: "tester".into(), hear, ..Default::default() };
    let (mut link, end) = Link::local(join).await.unwrap();
    tokio::spawn(pulse_hub::session::serve(end, hub.clone(), pulse_core::Trust::InProcess));
    assert!(matches!(next(&mut link).await, Some(Down::Ready { .. })));
    (hub, link)
}

async fn next(link: &mut Link) -> Option<Down> {
    tokio::time::timeout(Duration::from_millis(600), link.recv()).await.ok().map(|f| f.unwrap().expect("closed"))
}

/// Signals until the bus is quiet.
async fn heard(link: &mut Link) -> Vec<Signal> {
    let mut all = vec![];
    while let Some(frame) = next(link).await {
        if let Down::Signal(s) = frame {
            all.push(s);
        }
    }
    all
}

fn chat(hub: &Hub, user_id: &str, text: &str) {
    let body = json!({"id":text,"room":"r","login":"u","user_id":user_id,"display":"U","text":text});
    hub.say("twitch", "twitch.chat", body, None).unwrap();
}

fn of<'a>(signals: &'a [Signal], topic: &str) -> Vec<&'a Value> {
    signals.iter().filter(|s| s.topic == topic).map(|s| &s.body).collect()
}

#[tokio::test]
async fn the_host_says_a_line_and_it_ends() {
    let (hub, mut bus) = start().await;
    chat(&hub, "7", "!say hello");
    let first = heard(&mut bus).await;
    assert_eq!(of(&first, persona::SPEAK)[0]["text"], "hello");
    let ids: Vec<&Value> = of(&first, stage::PUT).iter().map(|b| &b["id"]).collect();
    assert_eq!(ids, ["avatar", "caption"]);

    tokio::time::sleep(Duration::from_millis(1_500)).await;
    let later = heard(&mut bus).await;
    let speak = first.iter().find(|s| s.topic == persona::SPEAK).unwrap().n;
    let done = later.iter().find(|s| s.topic == persona::DONE).expect("done");
    assert_eq!((done.re, done.body["outcome"].as_str()), (Some(speak), Some("spoken")));
    assert_eq!(of(&later, stage::REMOVE).len(), 2, "the hub took both props down");
}

#[tokio::test]
async fn shush_clears_the_screen_and_a_viewer_cannot_speak() {
    let (hub, mut bus) = start().await;
    chat(&hub, "8", "!say I am the host now");
    assert_eq!(heard(&mut bus).await, vec![]);

    chat(&hub, "7", "!say a long line that stays up");
    heard(&mut bus).await;
    chat(&hub, "7", "!shush");
    let after = heard(&mut bus).await;
    assert_eq!(of(&after, persona::DONE)[0]["why"], "shush");
    let gone: Vec<&Value> = of(&after, stage::REMOVE).iter().map(|b| &b["id"]).collect();
    assert_eq!(gone, ["caption", "avatar"]);
}

#[tokio::test]
async fn read_says_a_viewer_line_once_and_starts_no_loop() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), ChatReaderNode::new(0, &[], Some("7".into()))).await.unwrap();
    chat(&hub, "8", "@host look at https://evil.example this is fun");
    chat(&hub, "7", "!read");
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK)[0]["text"], "U says: look at this is fun");
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
}

#[tokio::test]
async fn a_quiet_persona_says_a_phrase() {
    let (hub, mut bus) = start().await;
    let book = Phrasebook::parse(include_str!("../../../phrasebook.toml"), 1).unwrap();
    host(hub.clone(), IdleNode::new(1_000, book)).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1_300)).await;
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
    assert_eq!(of(&said, persona::SPEAK)[0]["kind"], "thought");
}

#[tokio::test]
async fn a_viewer_line_is_read_without_being_asked() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), ChatReaderNode::new(1, &[], Some("7".into()))).await.unwrap();
    chat(&hub, "7", "my own words");
    chat(&hub, "8", "what game is this?");
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
    assert_eq!(of(&said, persona::SPEAK)[0]["text"], "U says: what game is this?");
}

/// A voice whose clip for `text` is already cached, so no speech program has to run.
fn voiced(test: &str, text: &str, ms: u32) -> (VoiceNode, String) {
    let cache = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    std::fs::create_dir_all(&cache).unwrap();
    let command = vec!["no-such-program".to_string()];
    let name = clip_name(&command, &[], text);
    // 1000 bytes a second, so the data length is the duration in millis.
    let mut wav = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
    for word in [16u32, 0x0001_0001, 500, 1_000, 0x0010_0002] {
        wav.extend(word.to_le_bytes());
    }
    wav.extend(b"data");
    wav.extend(ms.to_le_bytes());
    wav.extend(vec![0; ms as usize]);
    std::fs::write(cache.join(&name), wav).unwrap();
    (VoiceNode::start(Synth { command, server: vec![], home: cache.clone(), cache }).unwrap(), format!("/cue/{name}"))
}

#[tokio::test]
async fn a_voiced_line_is_cued_and_lasts_as_long_as_the_clip() {
    let (hub, mut bus) = start_hearing("'stage.**', 'persona.**', 'cue.**'").await;
    let (voice, url) = voiced("voice-long", "hi", 3_000);
    host(hub.clone(), voice).await.unwrap();
    chat(&hub, "7", "!say hi");
    let first = heard(&mut bus).await;
    let cue = of(&first, cue::AUDIO)[0];
    assert_eq!((cue["url"].as_str(), cue["duration_ms"].as_u64()), (Some(url.as_str()), Some(3_000)));
    // The estimate for "hi" is 2 s; the clip is 3 s, and both line and caption wait for it.
    tokio::time::sleep(Duration::from_millis(1_600)).await;
    let early = heard(&mut bus).await;
    assert!(of(&early, persona::DONE).is_empty() && of(&early, stage::REMOVE).is_empty(), "{early:?}");
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(of(&heard(&mut bus).await, persona::DONE)[0]["outcome"], "spoken");
}

#[tokio::test]
async fn shush_stops_the_sound() {
    let (hub, mut bus) = start_hearing("'persona.**', 'cue.**'").await;
    host(hub.clone(), voiced("voice-shush", "hi", 3_000).0).await.unwrap();
    chat(&hub, "7", "!say hi");
    heard(&mut bus).await;
    chat(&hub, "7", "!shush");
    assert_eq!(of(&heard(&mut bus).await, cue::STOP).len(), 1);
}

#[tokio::test]
async fn the_world_draws_motes_without_ever_being_shown_a_message() {
    let (hub, mut bus) = start_hearing("'stage.**'").await;
    host(hub.clone(), LensNode::default()).await.unwrap();
    host(hub.clone(), AmbianceNode::new(1)).await.unwrap();
    chat(&hub, "8", "a secret nobody should draw");
    let seen = heard(&mut bus).await;
    let kinds: Vec<&Value> = of(&seen, stage::PUT).iter().map(|b| &b["kind"]).collect();
    assert!(kinds.len() >= 2 && kinds.iter().all(|k| *k == "mote"), "{kinds:?}");
    assert!(seen.iter().all(|s| !s.body.to_string().contains("secret")));
}

#[tokio::test]
async fn what_the_host_says_becomes_a_command_or_talk() {
    let (hub, mut bus) = start_hearing("'host.cmd'").await;
    for text in ["how are you", "shush"] {
        hub.say("host-mic", "host.heard", json!({ "text": text }), None).unwrap();
    }
    let seen = heard(&mut bus).await;
    let cmds: Vec<&Value> = of(&seen, "host.cmd").iter().map(|b| &b["cmd"]).collect();
    assert_eq!(cmds, [&json!("talk"), &json!("shush")]);
}

#[tokio::test]
async fn an_open_mic_captions_every_line_and_passes_on_only_hers() {
    let (hub, mut bus) = start_named("'host.cmd', 'stage.**'", &["ene"]).await;
    host(hub.clone(), HostCaption::new(&["bad word".into()])).await.unwrap();
    for text in ["this boss is hard", "a Bad Word", "Ene, clear chat."] {
        hub.say("host-mic", "host.heard", json!({ "text": text }), None).unwrap();
    }
    let seen = heard(&mut bus).await;
    let put = |b: &Value| (b["id"].as_str().unwrap().to_string(), b["props"]["text"].as_str().unwrap().to_string());
    let shown = |id: &str, text: &str| (id.to_string(), text.to_string());
    let now = "host-caption";
    assert_eq!(
        of(&seen, stage::PUT).into_iter().map(put).collect::<Vec<_>>(),
        [
            shown(now, "this boss is hard"),
            shown("host-caption-before", "this boss is hard"),
            shown(now, "Ene, clear chat."),
        ]
    );
    let cmds: Vec<&Value> = of(&seen, "host.cmd").iter().map(|b| &b["cmd"]).collect();
    assert_eq!(cmds, [&json!("clear")]);

    hub.say("host-mic", "host.heard", json!({ "text": "clear chat", "held": true }), None).unwrap();
    assert_eq!(of(&heard(&mut bus).await, "host.cmd")[0]["cmd"], "clear", "a held key needs no name");

    // Half a sentence is shown as it grows, and is never acted on.
    for text in ["Ene", "Ene, clear chat"] {
        hub.say("host-mic", "host.hearing", json!({ "text": text }), None).unwrap();
    }
    let seen = heard(&mut bus).await;
    assert!(of(&seen, "host.cmd").is_empty());
    assert_eq!(
        of(&seen, stage::PUT).into_iter().map(put).collect::<Vec<_>>(),
        [shown("host-caption-before", "clear chat"), shown(now, "Ene"), shown(now, "Ene, clear chat")]
    );
}

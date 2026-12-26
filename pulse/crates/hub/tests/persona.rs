//! `!say`, `!shush`, `!read` and idle lines through the real hub, with the passes the nodes bring.

use pulse_core::Limits;
use pulse_hub::{
    Hub, Pass, Passes, host,
    host::{host_with, pass_of},
};
use pulse_link::{Grant, Join, Link, Node, Out};
use pulse_persona::{
    ChatReaderNode, HostCaption, HostGate, IdleNode, MouthNode, NowNode, Presenter, VoiceNode,
    phrasebook::Phrasebook,
    voice::{Synth, clip_name},
};
use pulse_settings::{
    cast::{Cast, Files, Persona, Shared, Who},
    config::When,
};
use pulse_wire::{Down, Signal, cue, persona, stage};
use pulse_world::{
    RulesNode, WorldKeeper,
    rules::{Does, Rule},
};
use serde_json::{Value, json};
use std::{collections::HashMap, sync::Arc, time::Duration};

/// The mouth with a bug: it panics when the host says `!crash`.
struct Fragile(MouthNode);

impl Node for Fragile {
    const WHO: &str = MouthNode::WHO;
    const MAY: Grant = MouthNode::MAY;

    fn tick_every(&self) -> Option<Duration> {
        self.0.tick_every()
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        assert_ne!(sig.topic, "do.crash", "asked to");
        self.0.on_signal(sig, out);
    }

    fn on_tick(&mut self, now: u64, out: &mut Out) {
        self.0.on_tick(now, out);
    }
}

async fn start() -> (Arc<Hub>, Link) {
    start_hearing("'stage.**', 'persona.**'").await
}

async fn start_hearing(topics: &str) -> (Arc<Hub>, Link) {
    start_with(topics, false).await
}

/// Ene, who is the main one, and Kaz.
fn cast() -> Cast {
    let mut personas = vec![Persona::new("kaz", "Kaz", "a robot"), Persona::new("ene", "Ene", "a tease")];
    personas[1].avatar.neutral = Files(vec!["ene.png".into()]);
    let shared = Shared { main: Some("ene".into()), media: Some("pics".into()), ..Default::default() };
    Cast::new(shared, personas).unwrap()
}

async fn start_with(topics: &str, needs_name: bool) -> (Arc<Hub>, Link) {
    start_as(cast(), topics, needs_name).await
}

async fn start_as(cast: Cast, topics: &str, needs_name: bool) -> (Arc<Hub>, Link) {
    let hub = Hub::with_limits(Passes::default(), Limits { restart_ms: 50, ..Default::default() });
    let known = cast.clone();
    host(hub.clone(), move || Ok(HostGate::new(Some("7".into()), known.clone(), needs_name))).await.unwrap();
    let bus = hub.clone();
    host(hub.clone(), move || Ok(Fragile(MouthNode::new("ene", &[]).after(bus.bus().recent())))).await.unwrap();
    host(hub.clone(), move || Ok(Presenter::new(cast.clone()))).await.unwrap();
    // A second look at the bus from inside, with the page's eyes plus the persona's.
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

/// Signals until the bus is quiet, without the mouth's own fact.
async fn heard(link: &mut Link) -> Vec<Signal> {
    let mut all = vec![];
    while let Some(frame) = next(link).await {
        if let Down::Signal(s) = frame
            && !(s.from == MouthNode::WHO && s.topic.starts_with("stage."))
        {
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
    assert_eq!(ids, ["speaker-ene", "caption"]);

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
    assert_eq!(gone, ["caption", "speaker-ene"]);
}

#[tokio::test]
async fn a_line_says_whose_it_is_and_never_keeps_the_name_of_the_one_before() {
    let (hub, mut bus) = start().await;
    for (persona, name) in [("ene", Some("Ene")), ("kaz", Some("Kaz")), ("somebody", None)] {
        let speak =
            json!({"persona":persona,"line_id":persona,"text":"x","kind":"reply","mood":"neutral","est_ms":60_000});
        hub.say("mouth", persona::SPEAK, speak, None).unwrap();
        let said = heard(&mut bus).await;
        let told: Vec<Option<&Value>> = of(&said, stage::PUT).iter().map(|put| put["props"].get("who")).collect();
        let who = name.map_or(Value::Null, |name| json!({"id": persona, "name": name, "cast": ["ene", "kaz"]}));
        assert_eq!(told, [Some(&who), Some(&who)], "{persona}, in both props, and `null` takes the old one away");
    }
}

/// The host talks to a persona, who answers this.
fn answers(hub: &Hub, persona: &str, text: &str) {
    let talk = hub.say("host-gate", "do.talk", json!({"args": "hi", "to": persona}), None).unwrap().n;
    let offer = json!({"line_id": format!("reply-{talk}"), "text": text, "persona": persona});
    hub.say("responder", persona::OFFER_REPLY, offer, Some(talk)).unwrap();
}

/// What an avatar does after some signals: `talks`, `looks in`, or `gone`.
fn avatars(signals: &[Signal]) -> Vec<String> {
    let about = signals.iter().filter(|s| s.body["id"].as_str().is_some_and(|id| id.starts_with("speaker-")));
    about
        .map(|s| {
            let does = match (s.topic.as_str(), &s.body["props"]["talking"]) {
                (stage::REMOVE, _) => "gone",
                (_, Value::Bool(false)) => "looks in",
                _ => "talks",
            };
            format!("{} {does}", s.body["id"].as_str().unwrap())
        })
        .collect()
}

#[tokio::test]
async fn somebody_looks_in_until_the_answer_is_said_or_given_up() {
    let (hub, mut bus) = start().await;
    let thinks = |line: &str, persona: &str| {
        let n = hub.say("twitch", "twitch.chat", json!({"id": line}), None).unwrap().n;
        hub.say("responder", "responder.thinking", json!({"line_id": line, "persona": persona}), Some(n)).unwrap();
        n
    };
    thinks("a", "ene");
    let lost = thinks("b", "kaz");
    assert_eq!(avatars(&heard(&mut bus).await), ["speaker-ene looks in", "speaker-kaz looks in"]);
    hub.say("responder", "responder.unavailable", json!({"why": "x"}), Some(lost)).unwrap();
    assert_eq!(avatars(&heard(&mut bus).await), ["speaker-kaz gone"]);

    let offer = json!({"line_id": "a", "text": "a long answer that stays up", "persona": "ene"});
    hub.say("responder", persona::OFFER_REPLY, offer, None).unwrap();
    assert_eq!(avatars(&heard(&mut bus).await), ["speaker-ene talks"]);
    // She works on the next one while she talks, and is not taken off the line for it.
    thinks("c", "ene");
    assert!(avatars(&heard(&mut bus).await).is_empty());
    chat(&hub, "7", "!shush");
    assert_eq!(avatars(&heard(&mut bus).await), ["speaker-ene gone", "speaker-ene looks in"]);
}

#[tokio::test]
async fn a_line_and_the_thought_before_it_have_pictures_of_their_own_that_take_turns() {
    let mut ene = Persona::new("ene", "Ene", "a tease");
    let files = |names: &[&str]| Files(names.iter().map(|name| name.to_string()).collect());
    ene.avatar.neutral = files(&["a.png", "b.png"]);
    ene.avatar.thinking = files(&["hm.png"]);
    let shared = Shared { media: Some("pics".into()), ..Default::default() };
    let (hub, mut bus) = start_as(Cast::new(shared, vec![ene]).unwrap(), "'stage.**', 'persona.**'", false).await;
    let pictures = |signals: &[Signal]| -> Vec<Value> {
        of(signals, stage::PUT).iter().filter_map(|put| put["props"].get("src")).cloned().collect()
    };
    let thinks = json!({"line_id": "a", "persona": "ene"});
    hub.say("responder", "responder.thinking", thinks, None).unwrap();
    let offer = json!({"line_id": "a", "text": "a long answer that stays up", "persona": "ene", "mood": "happy"});
    hub.say("responder", persona::OFFER_REPLY, offer, None).unwrap();
    assert_eq!(pictures(&heard(&mut bus).await), ["/media/hm.png", "/media/a.png"], "a happy one is not there");
    chat(&hub, "7", "!shush");
    chat(&hub, "7", "!say another line that stays up");
    assert_eq!(pictures(&heard(&mut bus).await), ["/media/b.png"]);
}

#[tokio::test]
async fn read_says_a_viewer_line_once_and_starts_no_loop() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), || Ok(ChatReaderNode::new(20_000, &cast(), Some("7".into())))).await.unwrap();
    chat(&hub, "8", "@host look at https://evil.example this is fun");
    chat(&hub, "7", "!read");
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK)[0]["text"], "U says: look at this is fun");
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
}

/// Offers a line for each command and each message, as the responder and the sessions do.
struct Eager;

impl Node for Eager {
    const WHO: &str = "eager";
    const MAY: Grant = Grant { say: &[persona::OFFER_REPLY], hear: &["do.*", "twitch.chat"], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let text = sig.body["args"].as_str().or(sig.body["text"].as_str()).unwrap();
        out.say(persona::OFFER_REPLY, json!({ "line_id": format!("r-{}", sig.n), "text": text }));
    }
}

#[tokio::test]
async fn a_line_the_host_asked_for_is_not_held_to_the_limits_of_chat() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), || Ok(Eager)).await.unwrap();
    let why = |seen: &[Signal]| -> Vec<Value> {
        of(seen, persona::DONE).iter().map(|d| d.get("why").cloned().unwrap_or(Value::Null)).collect()
    };
    let ask = |text: &str| hub.say("host-gate", "do.talk", json!({"args": text}), None).unwrap();
    ask("one");
    ask("two");
    assert_eq!(why(&heard(&mut bus).await), [Value::Null; 0], "the second waits its turn");
    hub.say("host-gate", "do.shush", json!({}), None).unwrap();
    heard(&mut bus).await;
    ask("one");
    let seen = heard(&mut bus).await;
    assert_eq!(of(&seen, persona::SPEAK)[0]["text"], "one", "it was said a moment ago, and asked for again");
    chat(&hub, "8", "three");
    chat(&hub, "8", "one");
    assert_eq!(why(&heard(&mut bus).await), [json!("duplicate")], "a viewer's line keeps the limits, or waits");
}

#[tokio::test]
async fn a_quiet_persona_says_a_phrase() {
    let (hub, mut bus) = start().await;
    let book = Phrasebook::parse(include_str!("../../../phrasebook.toml"), &cast(), 1).unwrap();
    let who = Who::from(vec!["kaz".to_string()]);
    host(hub.clone(), move || Ok(IdleNode::new(book.clone()).by(who.clone()))).await.unwrap();
    hub.say("rules", "do.idle", json!({}), None).unwrap();
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
    assert_eq!(of(&said, persona::SPEAK)[0]["kind"], "thought");
    assert_eq!(of(&said, persona::SPEAK)[0]["persona"], "kaz", "and not the main one");
}

fn asks_idle(idle: &mut IdleNode, from: &str, out: &mut Out) {
    let (topic, from) = ("do.idle".into(), from.into());
    idle.on_signal(&Signal { n: 8, at: 0, topic, from, re: None, root: 8, depth: 0, body: Value::Null }, out);
}

#[test]
fn a_quiet_persona_that_has_just_talked_says_nothing_until_it_has_rested() {
    let ene = Persona { rest_seconds: 60, ..Persona::new("ene", "Ene", "a tease") };
    let cast = Cast::new(Shared::default(), vec![ene]).unwrap();
    let book = Phrasebook::parse("[[line]]\ntext = 'so dry'", &cast, 1).unwrap();
    let (mut idle, mut out) = (IdleNode::new(book).resting(&cast), Out::new(None));
    let body =
        json!({"persona": "ene", "line_id": "reply-9", "text": "x", "kind": "reply", "mood": "neutral", "est_ms": 1});
    let (topic, from) = (persona::SPEAK.into(), "mouth".into());
    idle.on_signal(&Signal { n: 9, at: 0, topic, from, re: None, root: 9, depth: 0, body }, &mut out);
    asks_idle(&mut idle, "rules", &mut out);
    assert!(out.drain().is_empty());
    asks_idle(&mut idle, "host-gate", &mut out);
    assert_eq!(out.drain()[0].1["text"], "so dry", "the host may wake her up");
}

#[tokio::test]
async fn an_effect_comes_with_the_line_that_names_it_and_not_with_one_that_is_dropped() {
    let (hub, mut bus) = start_with("persona.**, world.ask", true).await;
    let book = Phrasebook::parse("[[line]]\ntext = 'so dry'\neffect = 'rain'", &cast(), 1).unwrap();
    host(hub.clone(), move || Ok(IdleNode::new(book.clone()))).await.unwrap();
    hub.say("rules", "do.idle", json!({}), None).unwrap();
    let said = heard(&mut bus).await;
    let (speak, ask) = (of(&said, persona::SPEAK), of(&said, "world.ask"));
    assert_eq!((speak[0]["text"].as_str(), ask), (Some("so dry"), vec![&json!({"effect": "rain", "by": "persona"})]));

    // Another line is said in its place.
    let book = Phrasebook::parse("[[line]]\ntext = 'so dry'\neffect = 'rain'", &cast(), 1).unwrap();
    let (mut idle, mut out) = (IdleNode::new(book), Out::new(None));
    asks_idle(&mut idle, "rules", &mut out);
    assert_eq!(out.drain()[0].1["line_id"], "idle-1");
    let other =
        json!({"persona": "ene", "line_id": "reply-9", "text": "x", "kind": "reply", "mood": "neutral", "est_ms": 1});
    let (topic, from) = (persona::SPEAK.into(), "mouth".into());
    let sig = Signal { n: 9, at: 0, topic, from, re: None, root: 9, depth: 0, body: other };
    idle.on_signal(&sig, &mut out);
    assert!(out.drain().is_empty());
}

#[tokio::test]
async fn a_viewer_line_is_read_when_a_rule_asks() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), || Ok(ChatReaderNode::new(20_000, &cast(), Some("7".into())))).await.unwrap();
    chat(&hub, "7", "my own words");
    chat(&hub, "8", "what game is this?");
    hub.say("rules", "do.read", json!({}), None).unwrap();
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
    assert_eq!(of(&said, persona::SPEAK)[0]["text"], "U says: what game is this?");
}

/// Ene's voice, and so everybody's.
fn hers(voice: &Synth) -> VoiceNode {
    VoiceNode::new("ene", HashMap::from([("ene".to_string(), voice.clone())]))
}

/// A voice whose clip for `text` is already cached, so no speech program has to run.
fn voiced(test: &str, text: &str, ms: u32) -> (Synth, String) {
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
    let synth = Synth { command, server: vec![], volume: 1.0, answers: Arc::default(), home: cache.clone(), cache };
    (synth, format!("/cue/{name}"))
}

#[tokio::test]
async fn a_voiced_line_is_cued_and_lasts_as_long_as_the_clip() {
    let (hub, mut bus) = start_hearing("'stage.**', 'persona.**', 'cue.**'").await;
    let (voice, url) = voiced("voice-long", "hi", 3_000);
    host(hub.clone(), move || Ok(hers(&voice))).await.unwrap();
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
async fn whoever_the_host_calls_speaks_with_its_own_voice_and_picture() {
    let (hub, mut bus) = start_with("'stage.**', 'persona.**', 'cue.**', 'do.*'", true).await;
    let (ene, her_clip) = voiced("voice-ene", "hello", 100);
    let (mut kaz, _) = voiced("voice-kaz", "hello", 100);
    // Another voice, so another name for the same words.
    kaz.command.push("kaz".into());
    kaz.volume = 0.4;
    let clip = clip_name(&kaz.command, &[], "hello");
    std::fs::copy(ene.cache.join(clip_name(&ene.command, &[], "hello")), kaz.cache.join(&clip)).unwrap();
    let voices = HashMap::from([("ene".to_string(), ene), ("kaz".to_string(), kaz)]);
    host(hub.clone(), move || Ok(VoiceNode::new("ene", voices.clone()))).await.unwrap();

    answers(&hub, "ene", "hello");
    let first = heard(&mut bus).await;
    assert_eq!(of(&first, persona::SPEAK)[0]["persona"], "ene");
    assert_eq!(of(&first, stage::PUT)[0]["props"]["src"], "/media/ene.png");
    let cue = of(&first, cue::AUDIO)[0];
    assert_eq!((&cue["url"], &cue["volume"]), (&json!(her_clip), &json!(1.0)));

    // The same words again, because the host asked for them.
    answers(&hub, "kaz", "hello");
    let second = heard(&mut bus).await;
    assert_eq!(of(&second, persona::SPEAK)[0]["persona"], "kaz");
    // A picture of its own, so that hers can fade behind it.
    assert_eq!(
        (&of(&first, stage::PUT)[0]["id"], &of(&second, stage::PUT)[0]["id"]),
        (&json!("speaker-ene"), &json!("speaker-kaz"))
    );
    assert_eq!(of(&second, stage::PUT)[0]["props"].get("src").filter(|src| !src.is_null()), None);
    let longer: Vec<_> = of(&second, stage::PUT)[2..].iter().map(|b| b["id"].clone()).collect();
    assert_eq!(longer, ["speaker-kaz", "caption"], "both last as long as the clip");
    let cue = of(&second, cue::AUDIO)[0];
    assert_eq!((&cue["url"], &cue["volume"]), (&json!(format!("/cue/{clip}")), &json!(0.4)), "the clip is the same");

    hub.say("host-mic", "host.heard", json!({"text": "how are you"}), None).unwrap();
    assert_eq!(heard(&mut bus).await, vec![], "an open mic and nobody named");
    chat(&hub, "7", "!say to nobody");
    assert_eq!(of(&heard(&mut bus).await, persona::SPEAK)[0]["persona"], "ene", "so it is for the main one");

    chat(&hub, "7", "!talk kaz, how are you");
    chat(&hub, "7", "!talk how is kaz doing");
    let typed = heard(&mut bus).await;
    let cmds: Vec<_> = of(&typed, "do.talk").iter().map(|c| (c["args"].clone(), c.get("to").cloned())).collect();
    assert_eq!(cmds, [(json!("how are you"), Some(json!("kaz"))), (json!("how is kaz doing"), None)]);
}

#[tokio::test]
async fn a_persona_without_a_voice_sounds_like_the_main_one() {
    for (whose, clips) in [("ene", 1), ("kaz", 0)] {
        let (hub, mut bus) = start_with("'cue.**', 'persona.speak'", true).await;
        let voices = HashMap::from([(whose.to_string(), voiced(&format!("voice-of-{whose}"), "hello", 100).0)]);
        host(hub.clone(), move || Ok(VoiceNode::new("ene", voices.clone()))).await.unwrap();
        // Whoever has no voice of its own.
        let name = if whose == "ene" { "kaz" } else { "ene" };
        answers(&hub, name, "hello");
        let said = heard(&mut bus).await;
        assert_eq!((of(&said, persona::SPEAK).len(), of(&said, cue::AUDIO).len()), (1, clips), "{name}");
    }
}

#[tokio::test]
async fn shush_stops_the_sound() {
    let (hub, mut bus) = start_hearing("'persona.**', 'cue.**'").await;
    let voice = voiced("voice-shush", "hi", 3_000).0;
    host(hub.clone(), move || Ok(hers(&voice))).await.unwrap();
    chat(&hub, "7", "!say hi");
    heard(&mut bus).await;
    chat(&hub, "7", "!shush");
    assert_eq!(of(&heard(&mut bus).await, cue::STOP).len(), 1);
}

#[tokio::test]
async fn a_message_that_is_removed_while_she_speaks_is_never_said() {
    let (hub, mut bus) = start().await;
    host(hub.clone(), || Ok(ChatReaderNode::new(20_000, &cast(), Some("7".into())))).await.unwrap();
    let remove = |body| hub.say("twitch", "twitch.removed", body, None).unwrap();
    chat(&hub, "7", "!say one moment");
    // The mouth holds the first, because the host asked for it. The reader holds the second.
    chat(&hub, "8", "slur one");
    heard(&mut bus).await;
    chat(&hub, "7", "!read");
    heard(&mut bus).await;
    chat(&hub, "9", "slur two");
    remove(json!({"kind":"message","id":"slur one"}));
    remove(json!({"kind":"viewer","user_id":"9"}));
    let done = heard(&mut bus).await;
    assert_eq!(of(&done, persona::DONE)[0]["why"], "removed");
    tokio::time::sleep(Duration::from_millis(5_000)).await;
    let later = heard(&mut bus).await;
    assert_eq!(of(&later, persona::DONE).len(), 1, "her own line");
    assert_eq!(of(&later, persona::SPEAK), Vec::<&Value>::new());
}

#[tokio::test]
async fn a_clip_that_is_late_is_not_played_over_the_next_line() {
    let mut voice = hers(&voiced("voice-late", "slow", 3_000).0);
    let mut out = Out::new(None);
    let signal = |n, topic: &str, body| Signal {
        n,
        at: 0,
        topic: topic.into(),
        from: "mouth".into(),
        re: None,
        root: n,
        depth: 0,
        body,
    };
    let speak =
        |id: &str| json!({"persona":"ene","line_id":id,"text":"slow","kind":"reply","mood":"neutral","est_ms":1});
    voice.on_signal(&signal(1, persona::SPEAK, speak("a")), &mut out);
    let done = json!({"persona":"ene","line_id":"a","outcome":"spoken"});
    voice.on_signal(&signal(2, persona::DONE, done), &mut out);
    voice.on_signal(&signal(3, persona::SPEAK, speak("b")), &mut out);
    let mut cued = vec![];
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(20)).await;
        voice.on_tick(0, &mut out);
        cued.extend(out.drain().into_iter().map(|(_, body, _)| body["line_id"].clone()));
    }
    assert_eq!(cued, ["b"]);
}

#[tokio::test]
async fn a_mouth_that_breaks_ends_its_line_and_speaks_again() {
    let (hub, mut bus) = start_hearing("'stage.**', 'persona.**', 'cue.**'").await;
    let voice = voiced("voice-crash", "hi", 3_000).0;
    host(hub.clone(), move || Ok(hers(&voice))).await.unwrap();
    host(hub.clone(), || Ok(ChatReaderNode::new(20_000, &cast(), Some("7".into())))).await.unwrap();
    chat(&hub, "7", "!say hi");
    let first = heard(&mut bus).await;
    let speak = first.iter().find(|s| s.topic == persona::SPEAK).unwrap();
    assert_eq!(of(&first, cue::AUDIO).len(), 1);
    chat(&hub, "7", "!crash");
    chat(&hub, "8", "what game is this?");
    let after = heard(&mut bus).await;
    let done: Vec<_> = after.iter().filter(|s| s.topic == persona::DONE).collect();
    assert_eq!((done.len(), done[0].re), (1, Some(speak.n)), "one end for the one line");
    assert_eq!(done[0].body["line_id"], speak.body["line_id"]);
    assert_eq!((&done[0].body["outcome"], &done[0].body["why"]), (&json!("dropped"), &json!("restart")));
    assert_eq!((of(&after, stage::REMOVE).len(), of(&after, cue::STOP).len()), (2, 1), "caption, picture and sound");

    hub.say("rules", "do.read", json!({}), None).unwrap();
    let later = heard(&mut bus).await;
    let said: Vec<&Value> = [&after, &later].iter().flat_map(|s| of(s, persona::SPEAK)).collect();
    assert_eq!(said.iter().map(|b| b["text"].as_str().unwrap()).collect::<Vec<_>>(), ["U says: what game is this?"]);
}

#[tokio::test]
async fn the_world_counts_messages_without_ever_being_shown_one() {
    let (hub, mut bus) = start_hearing("'stage.**'").await;
    host(hub.clone(), || Ok(WorldKeeper::new(vec![]))).await.unwrap();
    chat(&hub, "8", "a secret nobody should draw");
    let seen = heard(&mut bus).await;
    let kinds: Vec<&Value> = of(&seen, stage::PUT).iter().map(|b| &b["kind"]).collect();
    assert!(!kinds.is_empty() && kinds.iter().all(|kind| *kind == "crowd"), "{kinds:?}");
    assert!(seen.iter().all(|s| !s.body.to_string().contains("secret")));
}

#[tokio::test]
async fn what_the_host_says_becomes_talk() {
    let (hub, mut bus) = start_hearing("'do.*'").await;
    for text in ["how are you", "shush"] {
        hub.say("host-mic", "host.heard", json!({ "text": text }), None).unwrap();
    }
    let seen = heard(&mut bus).await;
    assert_eq!(seen.iter().map(|sig| sig.topic.as_str()).collect::<Vec<_>>(), ["do.talk", "do.talk"]);
}

#[tokio::test]
async fn an_open_mic_captions_every_line_and_passes_on_only_hers() {
    let (hub, mut bus) = start_with("'do.*', 'stage.**'", true).await;
    host(hub.clone(), || Ok(HostCaption::new(&["bad word".into()]))).await.unwrap();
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
    let told = |seen: &[Signal]| seen.iter().filter(|sig| sig.topic.starts_with("do.")).count();
    assert_eq!((of(&seen, "do.talk").len(), told(&seen)), (1, 1));

    hub.say("host-mic", "host.heard", json!({ "text": "clear chat", "held": true }), None).unwrap();
    assert_eq!(of(&heard(&mut bus).await, "do.talk")[0]["args"], "clear chat", "a held key needs no name");

    // Half a sentence is shown as it grows, and is never acted on.
    for text in ["Ene", "Ene, clear chat"] {
        hub.say("host-mic", "host.hearing", json!({ "text": text }), None).unwrap();
    }
    let seen = heard(&mut bus).await;
    assert_eq!(told(&seen), 0);
    assert_eq!(
        of(&seen, stage::PUT).into_iter().map(put).collect::<Vec<_>>(),
        [shown("host-caption-before", "clear chat"), shown(now, "Ene"), shown(now, "Ene, clear chat")]
    );
}

#[tokio::test]
async fn the_host_says_what_is_on_and_she_confirms() {
    let (hub, mut bus) = start_hearing("'host.now', 'persona.speak', 'stage.**'").await;
    let mut careful = cast();
    careful.deny = vec!["secretword".into()];
    host(hub.clone(), move || Ok(NowNode::new(&careful))).await.unwrap();
    chat(&hub, "8", "!now a lie from a viewer");
    chat(&hub, "7", "!now Elden Ring https://evil.example");
    let seen = heard(&mut bus).await;
    assert_eq!(of(&seen, "host.now"), [&json!({"text": "Elden Ring"})]);
    assert_eq!(of(&seen, persona::SPEAK)[0]["text"], "Got it, now it's Elden Ring.");
    let on = |seen: &[Signal]| of(seen, stage::PUT).into_iter().filter(|put| put["kind"] == "now").count();
    assert_eq!(on(&seen), 1);

    chat(&hub, "7", "!now secretword");
    chat(&hub, "7", "!now");
    let seen = heard(&mut bus).await;
    assert_eq!(of(&seen, "host.now"), [&json!({"text": ""})], "unfit text changes nothing");
    assert_eq!(on(&seen), 0);
    assert!(of(&seen, stage::REMOVE).contains(&&json!({"id": "now"})));
}

#[tokio::test]
async fn a_voice_that_fails_says_so_once_and_says_when_it_works_again() {
    let mut voice = hers(&voiced("voice-fails", "good", 100).0);
    let mut statuses = vec![];
    for (n, text) in [(1, "bad"), (2, "bad"), (3, "good"), (4, "good")] {
        let body =
            json!({"persona":"ene","line_id":n.to_string(),"text":text,"kind":"reply","mood":"neutral","est_ms":1});
        let (topic, from) = (persona::SPEAK.into(), "mouth".into());
        let mut out = Out::new(None);
        voice.on_signal(&Signal { n, at: 0, topic, from, re: None, root: n, depth: 0, body }, &mut out);
        for _ in 0..20 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            voice.on_tick(0, &mut out);
        }
        statuses.extend(out.drain().into_iter().filter(|(topic, ..)| topic == "part.status").map(|s| s.1));
    }
    assert_eq!(statuses.len(), 2, "{statuses:?}");
    assert!(statuses[0]["down"].as_str().unwrap().contains("no-such-program"));
    assert_eq!(statuses[1], json!({"down": null}));
}

#[tokio::test]
async fn a_rule_that_starts_late_knows_the_stage_and_speaks_when_it_is_quiet() {
    let (hub, mut bus) = start().await;
    let on_stage = || hub.bus().recent().any(|s| s.topic == stage::PUT && s.body["props"]["quiet"] == true);
    while !on_stage() {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let facts = json!({"if": {"voice": {"quiet": true}}, "for_seconds": 1, "do": "!say so quiet"});
    let when: When = serde_json::from_value(facts).unwrap();
    let does = when.commands().map(Does::Command).collect();
    let pass = Pass { say: vec!["do.say".into()], hear: vec!["stage.**".into()], ..pass_of::<RulesNode>() };
    let rules = vec![Rule { when, does }];
    host_with(hub.clone(), pass, move || Ok(RulesNode::new(rules.clone(), &[], vec![]))).await.unwrap();
    tokio::time::sleep(Duration::from_millis(1_300)).await;
    let said = heard(&mut bus).await;
    assert_eq!(of(&said, persona::SPEAK).len(), 1);
    assert_eq!(of(&said, persona::SPEAK)[0]["text"], "so quiet");
}

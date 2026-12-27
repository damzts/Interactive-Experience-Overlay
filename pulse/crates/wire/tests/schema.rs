//! `fixtures/schema.json` is what non-Rust nodes and the world code against.
//! Regenerate it with `BLESS=1 cargo test -p pulse-wire --test schema`.

use pulse_wire::{claude, cue, digest, host, part, persona, responder, stage, twitch, vote, world};
use schemars::schema_for;
use serde_json::{Value, json};

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/schema.json");

fn current() -> Value {
    json!({
        "topics": {
            "twitch.chat": schema_for!(twitch::Chat),
            "twitch.ignored": schema_for!(twitch::Chat),
            "twitch.event": schema_for!(twitch::Event),
            "twitch.removed": schema_for!(twitch::Removed),
            "do": schema_for!(host::Order),
            "host.heard": schema_for!(host::Heard),
            "host.hearing": schema_for!(host::Hearing),
            "host.now": schema_for!(host::Now),
            "part.status": schema_for!(part::Status),
            "persona.offer": schema_for!(persona::Offer),
            "persona.speak": schema_for!(persona::Speak),
            "persona.done": schema_for!(persona::Done),
            "claude.start": schema_for!(claude::Start),
            "claude.thinking": schema_for!(claude::Thinking),
            "claude.done": schema_for!(claude::Done),
            "digest.ready": schema_for!(digest::Ready),
            "digest.unavailable": schema_for!(digest::Unavailable),
            "responder.thinking": schema_for!(responder::Thinking),
            "responder.asked": schema_for!(responder::Asked),
            "cue.audio": schema_for!(cue::Audio),
            "cue.stop": schema_for!(cue::Stop),
            "vote.open": schema_for!(vote::Open),
            "vote.result": schema_for!(vote::Outcome),
            "vote.soon": schema_for!(vote::Soon),
            "world.ask": schema_for!(world::Ask),
        },
        "props": {
            "message": schema_for!(stage::MessageProps),
            "crowd": schema_for!(stage::CrowdProps),
            "chat": schema_for!(stage::ChatProps),
            "voice": schema_for!(stage::VoiceProps),
            "reader": schema_for!(stage::ReaderProps),
            "flow": schema_for!(stage::FlowProps),
            "raid": schema_for!(stage::RaidProps),
            "evening": schema_for!(stage::EveningProps),
            "vote": schema_for!(stage::VoteProps),
            "job": schema_for!(stage::JobProps),
            "work": schema_for!(stage::WorkProps),
            "usage": schema_for!(stage::UsageProps),
            "question": schema_for!(stage::QuestionProps),
            "speaker": schema_for!(stage::SpeakerProps),
            "cast": schema_for!(stage::CastProps),
            "caption": schema_for!(stage::CaptionProps),
            "notice": schema_for!(stage::NoticeProps),
            "now": schema_for!(stage::NowProps),
            "effect": schema_for!(stage::EffectProps),
            "theme": schema_for!(stage::ThemeProps),
        },
    })
}

#[test]
fn the_committed_schema_is_current() {
    if std::env::var_os("BLESS").is_some() {
        std::fs::write(PATH, serde_json::to_string_pretty(&current()).unwrap() + "\n").unwrap();
    }
    let committed: Value = serde_json::from_str(&std::fs::read_to_string(PATH).expect("run with BLESS=1")).unwrap();
    assert_eq!(committed, current(), "schema changed: rerun with BLESS=1 and review the diff");
}

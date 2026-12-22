//! How a line looks: a caption, and the avatar while it lasts.

use pulse_wire::{
    persona::{Done, Mood, Outcome, Speak},
    stage::{self, Area, AvatarProps, CaptionProps},
};
use serde_json::{Value, json};
use std::collections::HashMap;

const CAPTION: &str = "caption";
const AVATAR: &str = "avatar";

/// Returns the `stage.*` signals for a line. The hub's timer takes them down, so a
/// crashed persona leaves nothing stuck.
pub fn show(line: &Speak, pictures: &HashMap<Mood, String>) -> [(&'static str, Value); 2] {
    let picture = pictures.get(&line.mood).or_else(|| pictures.get(&Mood::Neutral));
    let src = picture.map(|file| format!("/media/{file}"));
    let put = |kind: &str, area: Area, props: Value| {
        (stage::PUT, json!({"id": kind, "kind": kind, "area": area, "props": props, "ttl_ms": line.est_ms}))
    };
    [
        put(AVATAR, Area::Persona, json!(AvatarProps { mood: line.mood, talking: true, src })),
        put(CAPTION, Area::Caption, json!(CaptionProps { text: line.text.clone(), tone: line.kind })),
    ]
}

/// Takes the line down early, only if it was cut and is the one on screen.
pub fn hide(done: &Done, showing: Option<&str>) -> Vec<(&'static str, Value)> {
    if done.outcome != Outcome::Dropped || showing != Some(done.line_id.as_str()) {
        return vec![];
    }
    [CAPTION, AVATAR].map(|id| (stage::REMOVE, json!({"id": id}))).into()
}

/// A voiced line stays up as long as it is heard. Only the deadline changes.
pub fn extend(ms: u64) -> [(&'static str, Value); 2] {
    [AVATAR, CAPTION].map(|id| (stage::PUT, json!({"id": id, "kind": id, "ttl_ms": ms})))
}

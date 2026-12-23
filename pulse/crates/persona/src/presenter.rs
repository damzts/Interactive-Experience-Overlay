//! How a line looks: a caption, and the avatar while it lasts. Whoever thinks about an answer looks in before.

use pulse_wire::{
    persona::{Done, Mood, Outcome, Speak},
    stage::{self, Area, AvatarProps, CaptionProps},
};
use serde_json::{Value, json};
use std::collections::HashMap;

const CAPTION: &str = "caption";
const AVATAR: &str = "avatar";

/// Each persona has a prop of its own, so that one can fade while the next one talks.
fn avatar_id(persona: &str) -> String {
    format!("{AVATAR}-{persona}")
}

/// The pictures of each persona, by its id.
pub type Pictures = HashMap<String, HashMap<Mood, String>>;

/// The picture of a persona, or none for the page to draw its own.
fn avatar(persona: &str, mood: Mood, talking: bool, pictures: &Pictures) -> Value {
    let own = pictures.get(persona);
    let picture = own.and_then(|own| own.get(&mood).or_else(|| own.get(&Mood::Neutral)));
    let src = picture.map(|file| format!("/media/{file}"));
    let mut avatar = json!(AvatarProps { mood, talking, thinking: !talking, src });
    if picture.is_none() {
        // The one of the line before may still be up, and a prop keeps what is not set again.
        avatar["src"] = Value::Null;
    }
    avatar
}

/// Whoever talks is in front of whoever looks in.
fn put_avatar(persona: &str, props: Value, z: i32, ttl_ms: u64) -> (&'static str, Value) {
    let id = avatar_id(persona);
    let put = json!({"id": id, "kind": AVATAR, "area": Area::Persona, "props": props, "z": z, "ttl_ms": ttl_ms});
    (stage::PUT, put)
}

/// Looks in from the edge.
pub fn look_in(persona: &str, pictures: &Pictures, ttl_ms: u64) -> (&'static str, Value) {
    put_avatar(persona, avatar(persona, Mood::Neutral, false, pictures), 0, ttl_ms)
}

/// Returns the `stage.*` signals for a line. The hub's timer takes them down, so a
/// crashed persona leaves nothing stuck.
pub fn show(line: &Speak, pictures: &Pictures) -> [(&'static str, Value); 2] {
    let caption = CaptionProps { text: line.text.clone(), tone: line.kind };
    let caption =
        json!({"id": CAPTION, "kind": CAPTION, "area": Area::Caption, "props": caption, "ttl_ms": line.est_ms});
    let avatar = avatar(&line.persona, line.mood, true, pictures);
    [put_avatar(&line.persona, avatar, 1, line.est_ms), (stage::PUT, caption)]
}

/// Takes the line down early, only if it was cut and is the one on screen.
pub fn hide(done: &Done, showing: Option<&str>) -> Vec<(&'static str, Value)> {
    if done.outcome != Outcome::Dropped || showing != Some(done.line_id.as_str()) {
        return vec![];
    }
    [CAPTION.into(), avatar_id(&done.persona)].map(|id| (stage::REMOVE, json!({"id": id}))).into()
}

/// Whoever looked in is gone.
pub fn look_away(persona: &str) -> (&'static str, Value) {
    (stage::REMOVE, json!({"id": avatar_id(persona)}))
}

/// A voiced line stays up as long as it is heard. Only the deadline changes.
pub fn extend(persona: &str, ms: u64) -> [(&'static str, Value); 2] {
    [(avatar_id(persona), AVATAR), (CAPTION.into(), CAPTION)]
        .map(|(id, kind)| (stage::PUT, json!({"id": id, "kind": kind, "ttl_ms": ms})))
}

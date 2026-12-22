//! How a line looks: a caption, and the avatar while it lasts.

use pulse_wire::{
    persona::{Done, LEAD, Mood, Outcome, Speak},
    stage::{self, Area, AvatarProps, CaptionProps},
};
use serde_json::{Value, json};
use std::collections::HashMap;

const CAPTION: &str = "caption";
const AVATAR: &str = "avatar";

/// Each persona has a prop of its own, so that one can fade while the next one talks.
fn avatar_id(persona: &str) -> String {
    if persona == LEAD { AVATAR.into() } else { format!("{AVATAR}-{persona}") }
}

/// The pictures of each persona, by its id.
pub type Pictures = HashMap<String, HashMap<Mood, String>>;

/// Returns the `stage.*` signals for a line. The hub's timer takes them down, so a
/// crashed persona leaves nothing stuck.
pub fn show(line: &Speak, pictures: &Pictures) -> [(&'static str, Value); 2] {
    let own = pictures.get(&line.persona);
    let picture = own.and_then(|own| own.get(&line.mood).or_else(|| own.get(&Mood::Neutral)));
    let src = picture.map(|file| format!("/media/{file}"));
    let mut avatar = json!(AvatarProps { mood: line.mood, talking: true, src });
    if picture.is_none() {
        // The one of the line before may still be up, and a prop keeps what is not set again.
        avatar["src"] = Value::Null;
    }
    let put = |id: &str, kind: &str, area: Area, props: Value| {
        (stage::PUT, json!({"id": id, "kind": kind, "area": area, "props": props, "ttl_ms": line.est_ms}))
    };
    [
        put(&avatar_id(&line.persona), AVATAR, Area::Persona, avatar),
        put(CAPTION, CAPTION, Area::Caption, json!(CaptionProps { text: line.text.clone(), tone: line.kind })),
    ]
}

/// Takes the line down early, only if it was cut and is the one on screen.
pub fn hide(done: &Done, showing: Option<&str>) -> Vec<(&'static str, Value)> {
    if done.outcome != Outcome::Dropped || showing != Some(done.line_id.as_str()) {
        return vec![];
    }
    [CAPTION.into(), avatar_id(&done.persona)].map(|id| (stage::REMOVE, json!({"id": id}))).into()
}

/// A voiced line stays up as long as it is heard. Only the deadline changes.
pub fn extend(persona: &str, ms: u64) -> [(&'static str, Value); 2] {
    [(avatar_id(persona), AVATAR), (CAPTION.into(), CAPTION)]
        .map(|(id, kind)| (stage::PUT, json!({"id": id, "kind": kind, "ttl_ms": ms})))
}

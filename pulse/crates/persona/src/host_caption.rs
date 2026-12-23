//! The host's words on screen while they are being said, so viewers can follow both sides.

use crate::{mouth::est_ms, nodes::body};
use pulse_core::text::denied;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_wire::{
    Signal, host,
    stage::{self, Area, TextProps},
};
use serde_json::{Value, json};

/// How long a phrase stays above the next one, for those still reading it.
const BEFORE_MS: u64 = 3_000;

/// Below zero, so it stays above her answer in the column.
fn line(id: &str, z: i32, text: &str, ttl_ms: u64) -> Value {
    let props = TextProps { text: text.into(), ..Default::default() };
    json!({"id": id, "kind": "text", "area": Area::Caption, "props": props, "z": z, "ttl_ms": ttl_ms})
}

/// Shows what the host says, above her caption: the phrase being said, and briefly the one
/// before it.
pub struct HostCaption {
    deny: Vec<String>,
    /// The last finished phrase, and when it leaves the screen.
    said: Option<(String, u64)>,
}

impl HostCaption {
    pub fn new(deny: &[String]) -> Self {
        Self { deny: deny.to_vec(), said: None }
    }
}

impl Node for HostCaption {
    const WHO: &str = "host-caption";
    const MAY: Grant = Grant { say: &[stage::PUT], hear: &[host::HEARD, host::HEARING], ..Grant::NONE };

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        let text = if sig.topic == host::HEARD {
            body::<host::Heard>(sig).map(|h| h.text)
        } else {
            body::<host::Hearing>(sig).map(|h| h.text)
        };
        // A recognizer can mishear a word into one that must not be on stream.
        let Some(text) = text.filter(|t| !t.is_empty() && !denied(t, &self.deny)) else { return };
        let now = steady_ms();
        if let Some((before, _)) = self.said.take().filter(|(_, until)| now < *until) {
            out.say(stage::PUT, line("host-caption-before", -2, &before, BEFORE_MS));
        }
        let ttl = est_ms(&text);
        out.say(stage::PUT, line("host-caption", -1, &text, ttl));
        if sig.topic == host::HEARD {
            self.said = Some((text, now + ttl));
        }
    }
}

//! Shows the host's words while they are being said, so viewers can follow both sides.

use crate::mouth::est_ms;
use pulse_link::{Grant, Node, Out, steady_ms};
use pulse_settings::text::denied;
use pulse_wire::{
    Signal, host,
    stage::{self, CaptionProps},
};
use serde_json::{Value, json};

/// How long a phrase stays above the next one, for those still reading it.
const BEFORE_MS: u64 = 3_000;

fn caption(id: &str, past: bool, text: &str, ttl_ms: u64) -> Value {
    let props = CaptionProps::Host { text: text.into(), past };
    json!({"id": id, "kind": "caption", "props": props, "ttl_ms": ttl_ms})
}

/// Shows what the host says: the phrase being said, and briefly the one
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
            sig.read::<host::Heard>().map(|h| h.text)
        } else {
            sig.read::<host::Hearing>().map(|h| h.text)
        };
        // A recognizer can mishear a word into one that must not be on stream.
        let Some(text) = text.filter(|t| !t.is_empty() && !denied(t, &self.deny)) else { return };
        let now = steady_ms();
        if let Some((before, _)) = self.said.take().filter(|(_, until)| now < *until) {
            out.say(stage::PUT, caption("host-caption-before", true, &before, BEFORE_MS));
        }
        let ttl = est_ms(&text).min(12_000);
        out.say(stage::PUT, caption("host-caption", false, &text, ttl));
        if sig.topic == host::HEARD {
            self.said = Some((text, now + ttl));
        }
    }
}

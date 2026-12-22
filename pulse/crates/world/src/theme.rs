//! The look of the overlay. The name is a prop, so the hub's snapshot carries it and a page
//! opened later looks like the others.

use pulse_link::{Grant, Node, Out};
use pulse_wire::{
    Signal, host,
    stage::{self, Theme, ThemeProps},
    vote::{self, Choice, Outcome},
};
use serde_json::{Value, json};
use std::time::Duration;

pub struct ThemeNode {
    /// The look to start with, until it is on stage.
    first: Option<Theme>,
}

impl ThemeNode {
    pub fn new(first: Theme) -> Self {
        Self { first: Some(first) }
    }
}

fn wear(name: Theme, out: &mut Out) {
    out.say(stage::PUT, json!({"id": "theme", "kind": "theme", "props": ThemeProps { name }}));
}

impl Node for ThemeNode {
    const WHO: &str = "theme";
    const MAY: Grant = Grant { say: &[stage::PUT], hear: &[host::CMD, vote::RESULT], ..Grant::NONE };

    fn tick_every(&self) -> Option<Duration> {
        Some(Duration::from_secs(1))
    }

    fn on_signal(&mut self, sig: &Signal, out: &mut Out) {
        if sig.topic == vote::RESULT {
            if let Ok(Outcome { won: Choice::Theme(theme), .. }) = serde_json::from_value(Value::clone(&sig.body)) {
                wear(theme, out);
            }
            return;
        }
        let Ok(cmd) = serde_json::from_value::<host::Cmd>(Value::clone(&sig.body)) else { return };
        if cmd.cmd != "theme" {
            return;
        }
        match Theme::named(&cmd.args) {
            Some(theme) => {
                self.first = None;
                wear(theme, out);
            }
            None => tracing::warn!("no such theme, use one of: {}", Theme::ALL.map(Theme::name).join(", ")),
        }
    }

    fn on_tick(&mut self, _now: u64, out: &mut Out) {
        if let Some(theme) = self.first.take() {
            wear(theme, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn worn(out: &mut Out) -> Vec<Value> {
        out.drain().into_iter().map(|(_, body, _)| body["props"]["name"].clone()).collect()
    }

    fn command(node: &mut ThemeNode, args: &str) -> Vec<Value> {
        hear(node, host::CMD, json!({"cmd": "theme", "args": args}))
    }

    fn hear(node: &mut ThemeNode, topic: &str, body: Value) -> Vec<Value> {
        let sig = Signal { n: 1, at: 0, topic: topic.into(), from: "x".into(), re: None, root: 1, depth: 0, body };
        let mut out = Out::new(Some(1));
        node.on_signal(&sig, &mut out);
        worn(&mut out)
    }

    #[test]
    fn the_configured_look_is_put_once_and_the_host_or_a_vote_can_change_it() {
        let (mut node, mut out) = (ThemeNode::new(Theme::SignalGhost), Out::new(None));
        node.on_tick(0, &mut out);
        node.on_tick(1_000, &mut out);
        assert_eq!(worn(&mut out), ["signal-ghost"]);
        assert_eq!(command(&mut node, "amber-terminal"), ["amber-terminal"]);
        assert_eq!(command(&mut node, "Frutiger Aero."), ["frutiger-aero"], "as it is said");
        assert_eq!(command(&mut node, "plain"), ["plain"]);
        let voted = |about: &str, pick: &str| json!({"about": about, "pick": pick, "votes": 3, "voters": 4});
        assert_eq!(hear(&mut node, vote::RESULT, voted("theme", "signal-ghost")), ["signal-ghost"]);
        assert!(hear(&mut node, vote::RESULT, voted("weather", "busy")).is_empty());
        assert!(command(&mut node, "../../secret").is_empty() && command(&mut node, "").is_empty());
    }
}

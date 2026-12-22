//! A node is a small state machine: it hears signals and says new ones. The same code
//! runs inside the hub or as its own process, because both arrive as a [`Link`].

use crate::{Error, Link, now_ms};
use pulse_wire::{Down, Signal};
use serde_json::Value;
use std::time::Duration;

/// What a node may do on the bus. It is part of the node, so it cannot fall behind it.
#[derive(Debug, Clone, Copy)]
pub struct Grant {
    pub say: &'static [&'static str],
    pub hear: &'static [&'static str],
    /// Topics it learns about without reading: the hub removes the body.
    pub peek: &'static [&'static str],
}

impl Grant {
    pub const NONE: Self = Self { say: &[], hear: &[], peek: &[] };
}

pub trait Node: Send + 'static {
    const WHO: &'static str;
    const MAY: Grant;
    fn tick_every(&self) -> Option<Duration> {
        None
    }
    fn on_signal(&mut self, _sig: &Signal, _out: &mut Out) {}
    fn on_tick(&mut self, _now: u64, _out: &mut Out) {}
}

/// Outbox handed to a node. Anything said during `on_signal` answers that signal
/// (`re`), which keeps loops traceable.
pub struct Out {
    re: Option<u64>,
    said: Vec<(String, Value, Option<u64>)>,
}

impl Out {
    pub fn new(re: Option<u64>) -> Self {
        Self { re, said: vec![] }
    }

    pub fn say(&mut self, topic: &str, body: Value) {
        self.said.push((topic.into(), body, self.re));
    }

    /// Say something caused by signal `re` rather than by the one being handled.
    pub fn answer(&mut self, re: u64, topic: &str, body: Value) {
        self.said.push((topic.into(), body, Some(re)));
    }

    /// What has been said, as `(topic, body, re)`.
    pub fn drain(&mut self) -> Vec<(String, Value, Option<u64>)> {
        std::mem::take(&mut self.said)
    }
}

/// Drives a node over a link that has already been accepted, until the link closes.
pub async fn run<N: Node>(mut link: Link, node: &mut N) -> Result<(), Error> {
    let mut tick = node.tick_every().map(tokio::time::interval);
    loop {
        let mut out;
        tokio::select! {
            frame = link.recv() => match frame? {
                Some(Down::Signal(sig)) => {
                    out = Out::new(Some(sig.n));
                    node.on_signal(&sig, &mut out);
                }
                Some(Down::Nope { code, why, .. }) => {
                    tracing::warn!(who = N::WHO, ?code, %why, "node refused");
                    continue;
                }
                Some(_) => continue,
                None => return Ok(()),
            },
            _ = async { tick.as_mut().expect("guarded").tick().await }, if tick.is_some() => {
                out = Out::new(None);
                node.on_tick(now_ms(), &mut out);
            }
        }
        for (topic, body, re) in out.drain() {
            link.send_say(topic, body, re, None).await?;
        }
    }
}

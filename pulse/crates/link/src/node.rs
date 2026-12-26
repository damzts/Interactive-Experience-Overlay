//! A node is a small state machine: it hears signals and says new ones. The same code
//! runs inside the hub or as its own process, because both arrive as a [`Link`].

use crate::{Backoff, Error, Join, Link, steady_ms};
use pulse_wire::{Down, Resume, Signal, stage::Prop, topic};
use serde_json::Value;
use std::time::Duration;

/// What a node may do on the bus. It is part of the node, so it cannot fall behind it.
#[derive(Debug, Clone, Copy)]
pub struct Grant {
    pub say: &'static [&'static str],
    pub hear: &'static [&'static str],
    /// Topics it learns about without reading: the hub removes the body.
    pub peek: &'static [&'static str],
    /// Signals a second, if it needs more than others. One outside the hub has the rate of its `[[pass]]`.
    pub rate: Option<u32>,
}

impl Grant {
    pub const NONE: Self = Self { say: &[], hear: &[], peek: &[], rate: None };
}

pub trait Node: Send + 'static {
    const WHO: &'static str;
    const MAY: Grant;
    fn tick_every(&self) -> Option<Duration> {
        None
    }
    fn on_signal(&mut self, _sig: &Signal, _out: &mut Out) {}
    fn on_tick(&mut self, _now: u64, _out: &mut Out) {}
    /// Waits for something outside the hub that is too urgent for a tick, and gives what to say about it.
    /// It must be cancel safe, because it is dropped whenever something else comes first.
    fn outside(&mut self) -> impl Future<Output = Out> + Send {
        std::future::pending()
    }
    /// All that is on stage, when it joins and whenever it may have missed something. Only for a node that hears `stage.**`.
    fn on_stage(&mut self, _props: Vec<Prop>, _out: &mut Out) {}
    /// Signals were missed and will not come: the hub has restarted, or its log is too short.
    fn on_reset(&mut self, _out: &mut Out) {}
}

/// Outbox handed to a node. Anything said during `on_signal` answers that signal
/// (`re`), which keeps loops traceable.
pub struct Out {
    re: Option<u64>,
    said: Vec<(String, Value, Option<u64>)>,
    broken: Option<String>,
}

impl Out {
    pub fn new(re: Option<u64>) -> Self {
        Self { re, said: vec![], broken: None }
    }

    pub fn say(&mut self, topic: &str, body: Value) {
        self.said.push((topic.into(), body, self.re));
    }

    /// Say something caused by signal `re` rather than by the one being handled.
    pub fn answer(&mut self, re: u64, topic: &str, body: Value) {
        self.said.push((topic.into(), body, Some(re)));
    }

    /// The node cannot go on. What it said is still sent, and the hub starts another one.
    pub fn fail(&mut self, why: impl Into<String>) {
        self.broken = Some(why.into());
    }

    /// What has been said, as `(topic, body, re)`.
    pub fn drain(&mut self) -> Vec<(String, Value, Option<u64>)> {
        std::mem::take(&mut self.said)
    }
}

/// Whether who hears these topics may know all that is on stage.
pub fn sees_stage<S: AsRef<str>>(hear: &[S]) -> bool {
    hear.iter().any(|topics| topic::covers(topics.as_ref(), "stage.**"))
}

/// Runs a node as a program of its own. It joins over a socket, joins again whenever that ends,
/// and then first hears what it missed.
pub async fn remote<N: Node>(url: &str, key: Option<String>, mut node: N) -> ! {
    let mut backoff = Backoff::new(Duration::from_secs(1), Duration::from_secs(30));
    let mut resume = None;
    loop {
        match session(url, &key, &mut node, &mut resume, &mut backoff).await {
            Ok(()) => tracing::warn!(who = N::WHO, "the hub closed the link"),
            Err(e) => tracing::warn!(who = N::WHO, error = %e, "hub link ended"),
        }
        backoff.wait().await;
    }
}

async fn session<N: Node>(
    url: &str,
    key: &Option<String>,
    node: &mut N,
    resume: &mut Option<Resume>,
    backoff: &mut Backoff,
) -> Result<(), Error> {
    let hear = [N::MAY.hear, N::MAY.peek].concat().into_iter().map(String::from).collect();
    let stage = sees_stage(N::MAY.hear);
    let join = Join { who: N::WHO.into(), key: key.clone(), hear, resume: resume.clone(), stage };
    let mut link = Link::join(url, join).await?;
    let (epoch, n) = match link.recv().await? {
        Some(Down::Ready { epoch, n, .. }) => (epoch, n),
        other => return Err(format!("the hub refused the join: {other:?}").into()),
    };
    backoff.reset();
    let last = resume.get_or_insert(Resume { epoch: epoch.clone(), n });
    if last.epoch != epoch {
        // `n` was of another boot. Until the `reset` arrives, ask for an `n` that brings one.
        *last = Resume { epoch, n: u64::MAX };
    }
    drive(link, node, &mut last.n).await
}

/// Drives a node over a link that has already been accepted, until the link closes.
pub async fn run<N: Node>(link: Link, node: &mut N) -> Result<(), Error> {
    drive(link, node, &mut 0).await
}

/// `last` is the `n` of the last signal the node handled.
async fn drive<N: Node>(mut link: Link, node: &mut N, last: &mut u64) -> Result<(), Error> {
    let mut tick = node.tick_every().map(tokio::time::interval);
    loop {
        let mut out;
        tokio::select! {
            frame = link.recv() => match frame? {
                Some(Down::Signal(sig)) => {
                    out = Out::new(Some(sig.n));
                    node.on_signal(&sig, &mut out);
                    *last = sig.n;
                }
                Some(Down::Reset { n }) => {
                    out = Out::new(None);
                    node.on_reset(&mut out);
                    *last = n;
                }
                Some(Down::Stage { props, .. }) => {
                    out = Out::new(None);
                    node.on_stage(serde_json::from_value(props)?, &mut out);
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
                node.on_tick(steady_ms(), &mut out);
            }
            came = node.outside() => out = came,
        }
        for (topic, body, re) in out.drain() {
            link.send_say(topic, body, re, None).await?;
        }
        if let Some(why) = out.broken {
            return Err(why.into());
        }
    }
}

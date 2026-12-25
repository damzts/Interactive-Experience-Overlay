//! Client SDK: how a node (adapter, agent, test) talks to a hub, and how it runs a program.

pub mod backoff;
pub mod node;
pub mod place;
pub mod program;
pub mod rng;

pub use backoff::Backoff;
pub use node::{Grant, Node, Out};
pub use place::Place;

use futures_util::{SinkExt, StreamExt};
pub use pulse_wire::Resume;
use pulse_wire::{Down, PROTOCOL, Up};
use serde_json::Value;
use std::{
    sync::{
        Arc, LazyLock,
        atomic::{AtomicI64, Ordering::Relaxed},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use tokio::{net::TcpStream, sync::mpsc, time::Instant};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

/// The `target` of a log line with somebody's words in it. The hub shows such a line in its window
/// and leaves it out of the file.
pub const PRIVATE: &str = "private";

pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// How far a test has moved the PC's clock, in millis.
#[doc(hidden)]
pub static CLOCK_MOVED: AtomicI64 = AtomicI64::new(0);

/// The PC's clock, in Unix millis. For what must outlive a restart, such as the spending of 24
/// hours. It can jump when the clock is corrected, so it never measures how long something takes.
pub fn unix_ms() -> u64 {
    let read = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    read.saturating_add_signed(CLOCK_MOVED.load(Relaxed))
}

/// Millis that only go forward, for every wait, gap and length. They count from the PC's clock at
/// the first call, so they are never near zero.
pub fn steady_ms() -> u64 {
    static START: LazyLock<(Instant, u64)> = LazyLock::new(|| (Instant::now(), unix_ms()));
    START.1 + START.0.elapsed().as_millis() as u64
}

#[derive(Debug, Default, Clone)]
pub struct Join {
    pub who: String,
    pub key: Option<String>,
    pub hear: Vec<String>,
    pub resume: Option<Resume>,
    pub stage: bool,
}

/// The hub's end of an in-process link. It carries the same JSON text as a socket.
pub struct HubEnd {
    pub from_node: mpsc::UnboundedReceiver<String>,
    pub to_node: mpsc::Sender<Arc<str>>,
}

enum Transport {
    Socket(Box<WebSocketStream<MaybeTlsStream<TcpStream>>>),
    Local { to_hub: mpsc::UnboundedSender<String>, from_hub: mpsc::Receiver<Arc<str>> },
}

pub struct Link {
    transport: Transport,
}

impl Link {
    /// Connects and sends `join`. The first `recv` is `Ready` or `Nope`.
    pub async fn join(url: &str, j: Join) -> Result<Self, Error> {
        let (ws, _) = connect_async(url).await?;
        Self::open(Transport::Socket(Box::new(ws)), j).await
    }

    /// Joins a hub in the same process: the caller hands [`HubEnd`] to the hub.
    pub async fn local(j: Join) -> Result<(Self, HubEnd), Error> {
        let (to_hub, from_node) = mpsc::unbounded_channel();
        let (to_node, from_hub) = mpsc::channel(64);
        let link = Self::open(Transport::Local { to_hub, from_hub }, j).await?;
        Ok((link, HubEnd { from_node, to_node }))
    }

    async fn open(transport: Transport, j: Join) -> Result<Self, Error> {
        let mut link = Self { transport };
        link.send(&Up::Join { v: PROTOCOL, who: j.who, key: j.key, hear: j.hear, resume: j.resume, stage: j.stage })
            .await?;
        Ok(link)
    }

    pub async fn say(&mut self, topic: &str, body: Value) -> Result<(), Error> {
        self.send_say(topic.into(), body, None, None).await
    }

    /// Say something in answer to signal `re`, tagged so the hub acks or refuses it.
    pub async fn reply(&mut self, topic: &str, body: Value, re: u64, tag: &str) -> Result<(), Error> {
        self.send_say(topic.into(), body, Some(re), Some(tag.into())).await
    }

    pub(crate) async fn send_say(
        &mut self,
        topic: String,
        body: Value,
        re: Option<u64>,
        tag: Option<String>,
    ) -> Result<(), Error> {
        self.send(&Up::Say { topic, body, re, tag }).await
    }

    /// The next frame from the hub, or `None` once the link is closed. Cancel safe.
    pub async fn recv(&mut self) -> Result<Option<Down>, Error> {
        match &mut self.transport {
            Transport::Socket(ws) => {
                while let Some(m) = ws.next().await {
                    if let Message::Text(t) = m? {
                        return Ok(Some(serde_json::from_str(&t)?));
                    }
                }
                Ok(None)
            }
            Transport::Local { from_hub, .. } => match from_hub.recv().await {
                Some(t) => Ok(Some(serde_json::from_str(&t)?)),
                None => Ok(None),
            },
        }
    }

    async fn send(&mut self, up: &Up) -> Result<(), Error> {
        let text = serde_json::to_string(up)?;
        match &mut self.transport {
            Transport::Socket(ws) => ws.send(Message::text(text)).await?,
            Transport::Local { to_hub, .. } => to_hub.send(text)?,
        }
        Ok(())
    }
}

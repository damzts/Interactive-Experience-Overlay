//! Client SDK: how a node (adapter, agent, test) talks to a hub.

use futures_util::{SinkExt, StreamExt};
use pulse_wire::{Down, PROTOCOL, Up};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

pub type Error = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Default, Clone)]
pub struct Join {
    pub who: String,
    pub key: Option<String>,
    pub hear: Vec<String>,
    pub resume: Option<u64>,
    pub stage: bool,
}

pub struct Link {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
}

impl Link {
    /// Connects and sends `join`. The first `recv` is `Ready` or `Nope`.
    pub async fn join(url: &str, j: Join) -> Result<Self, Error> {
        let (ws, _) = connect_async(url).await?;
        let mut link = Self { ws };
        link.send(&Up::Join { v: PROTOCOL, who: j.who, key: j.key, hear: j.hear, resume: j.resume, stage: j.stage })
            .await?;
        Ok(link)
    }

    pub async fn say(&mut self, topic: &str, body: Value) -> Result<(), Error> {
        self.send(&Up::Say { topic: topic.into(), body, re: None, tag: None }).await
    }

    /// Say something in answer to signal `re`, tagged so the hub acks or refuses it.
    pub async fn reply(&mut self, topic: &str, body: Value, re: u64, tag: &str) -> Result<(), Error> {
        self.send(&Up::Say { topic: topic.into(), body, re: Some(re), tag: Some(tag.into()) }).await
    }

    pub async fn recv(&mut self) -> Result<Option<Down>, Error> {
        while let Some(m) = self.ws.next().await {
            if let Message::Text(t) = m? {
                return Ok(Some(serde_json::from_str(&t)?));
            }
        }
        Ok(None)
    }

    async fn send(&mut self, up: &Up) -> Result<(), Error> {
        self.ws.send(Message::text(serde_json::to_string(up)?)).await?;
        Ok(())
    }
}

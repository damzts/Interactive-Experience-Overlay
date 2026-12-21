//! What the session loop needs from a connection, so sockets and in-process links are
//! served by one piece of code.

use axum::extract::ws::{Message, WebSocket};
use pulse_link::HubEnd;
use std::{future::Future, sync::Arc};

/// Something arrived from the node.
pub enum Incoming {
    Frame(String),
    /// Proof of life with nothing to say, such as a pong.
    Alive,
}

pub trait Conn: Send + 'static {
    /// Whether silence can mean the peer is gone. False within one process.
    const CAN_VANISH: bool;
    /// `None` when the node is gone. Cancel safe.
    fn recv(&mut self) -> impl Future<Output = Option<Incoming>> + Send;
    /// False when the node can no longer be written to.
    fn send(&mut self, frame: Arc<str>) -> impl Future<Output = bool> + Send;
    fn ping(&mut self) -> impl Future<Output = bool> + Send;
}

impl Conn for WebSocket {
    const CAN_VANISH: bool = true;

    async fn recv(&mut self) -> Option<Incoming> {
        match WebSocket::recv(self).await? {
            Ok(Message::Text(t)) => Some(Incoming::Frame(t.as_str().to_owned())),
            Ok(Message::Close(_)) | Err(_) => None,
            Ok(_) => Some(Incoming::Alive),
        }
    }

    async fn send(&mut self, frame: Arc<str>) -> bool {
        WebSocket::send(self, Message::text(&*frame)).await.is_ok()
    }

    async fn ping(&mut self) -> bool {
        WebSocket::send(self, Message::Ping(Default::default())).await.is_ok()
    }
}

impl Conn for HubEnd {
    const CAN_VANISH: bool = false;

    async fn recv(&mut self) -> Option<Incoming> {
        self.from_node.recv().await.map(Incoming::Frame)
    }

    async fn send(&mut self, frame: Arc<str>) -> bool {
        self.to_node.send(frame).await.is_ok()
    }

    async fn ping(&mut self) -> bool {
        true
    }
}

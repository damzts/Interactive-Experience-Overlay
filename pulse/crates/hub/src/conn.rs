//! What the session loop needs from a connection, so sockets and in-process links are
//! served by one piece of code.

use axum::extract::ws::{Message, WebSocket};
use pulse_link::HubEnd;
use std::{future::Future, sync::Arc};

pub trait Conn: Send + 'static {
    /// The next text frame from the node, or `None` when it is gone. Cancel safe.
    fn recv(&mut self) -> impl Future<Output = Option<String>> + Send;
    /// False when the node can no longer be written to.
    fn send(&mut self, frame: Arc<str>) -> impl Future<Output = bool> + Send;
}

impl Conn for WebSocket {
    async fn recv(&mut self) -> Option<String> {
        loop {
            match WebSocket::recv(self).await? {
                Ok(Message::Text(t)) => return Some(t.as_str().to_owned()),
                Ok(Message::Close(_)) | Err(_) => return None,
                Ok(_) => {}
            }
        }
    }

    async fn send(&mut self, frame: Arc<str>) -> bool {
        WebSocket::send(self, Message::text(&*frame)).await.is_ok()
    }
}

impl Conn for HubEnd {
    async fn recv(&mut self) -> Option<String> {
        self.from_node.recv().await
    }

    async fn send(&mut self, frame: Arc<str>) -> bool {
        self.to_node.send(frame).await.is_ok()
    }
}

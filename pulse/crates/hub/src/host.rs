//! Runs a node inside the hub process.

use crate::{hub::Hub, session::serve};
use pulse_core::Trust;
use pulse_link::{Error, Join, Link, Node};
use pulse_wire::Down;
use std::sync::Arc;

/// Joins `node` through the same session loop as a remote node. Returns once it has
/// been accepted, so anything said afterwards reaches it.
pub async fn host<N: Node>(hub: Arc<Hub>, node: N) -> Result<tokio::task::JoinHandle<()>, Error> {
    let who = node.who();
    let join =
        Join { who: who.into(), hear: node.hears().iter().map(|s| s.to_string()).collect(), ..Default::default() };
    let (mut link, end) = Link::local(join).await?;
    tokio::spawn(serve(end, hub, Trust::InProcess));
    match link.recv().await? {
        Some(Down::Ready { .. }) => {}
        other => return Err(format!("hub refused {who}: {other:?}").into()),
    }
    Ok(tokio::spawn(async move {
        if let Err(e) = pulse_link::node::run(link, node).await {
            tracing::error!(who, error = %e, "in-process node stopped");
        }
    }))
}

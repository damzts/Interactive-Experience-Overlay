//! Runs a node inside the hub process.

use crate::{hub::Hub, session::serve};
use pulse_core::{Pass, Trust};
use pulse_link::{Error, Join, Link, Node};
use pulse_wire::Down;
use std::sync::Arc;

/// Joins `node` through the same session loop as a remote node. Returns once it has
/// been accepted, so anything said afterwards reaches it.
pub async fn host<N: Node>(hub: Arc<Hub>, node: N) -> Result<tokio::task::JoinHandle<()>, Error> {
    let who = N::WHO;
    let owned = |topics: &[&str]| topics.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    let pass = Pass {
        who: who.into(),
        say: owned(N::MAY.say),
        hear: owned(N::MAY.hear),
        peek: owned(N::MAY.peek),
        ..Default::default()
    };
    let join = Join { who: who.into(), hear: [&pass.hear[..], &pass.peek].concat(), ..Default::default() };
    hub.bus().admit(pass)?;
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

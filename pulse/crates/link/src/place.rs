//! Where a node runs. A feature starts its nodes in a place and does not know which one it is.

use crate::{Error, Join, Link, Node, node::run};
use pulse_wire::Down;

pub trait Place: Sync {
    /// Runs the node that `make` returns. It is given as a way to make it, because the place may need another one.
    fn node<N, F>(&self, make: F) -> impl Future<Output = Result<(), Error>> + Send
    where
        N: Node,
        F: FnMut() -> Result<N, Error> + Send + 'static;
}

/// A program that the hub started for one node. What else a feature starts is left out here.
pub struct Apart {
    pub url: String,
    pub who: String,
    pub key: String,
}

impl Apart {
    /// What the hub hands to a program.
    pub fn from_env() -> Result<Self, Error> {
        let given = |name: &str| {
            std::env::var(name)
                .map_err(|_| format!("there is no {name}. The hub sets it for what is in the `run` of a [[pass]]"))
        };
        Ok(Self { url: given("PULSE_URL")?, who: given("PULSE_WHO")?, key: given("PULSE_KEY")? })
    }
}

impl Place for Apart {
    /// Returns when the link closes. Then this program ends, and the hub starts it again if it is still there.
    async fn node<N, F>(&self, mut make: F) -> Result<(), Error>
    where
        N: Node,
        F: FnMut() -> Result<N, Error> + Send + 'static,
    {
        if N::WHO != self.who {
            return Ok(());
        }
        let mut node = make()?;
        let hear = [N::MAY.hear, N::MAY.peek].concat().into_iter().map(String::from).collect();
        let join = Join { who: self.who.clone(), key: Some(self.key.clone()), hear, ..Join::default() };
        let mut link = Link::join(&self.url, join).await?;
        match link.recv().await? {
            Some(Down::Ready { denied, .. }) if denied.is_empty() => {}
            other => return Err(format!("the hub does not let {} hear what it needs: {other:?}", N::WHO).into()),
        }
        run(link, &mut node).await?;
        Err("the hub closed the link".into())
    }
}

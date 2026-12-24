//! The paid calls of a node, one at a time: the money is set aside, the call runs in a task of its own while viewers
//! may follow it, and its real cost replaces what was set aside. What it asks, and what becomes of the reply, is up to
//! the node.

use crate::{
    budget::Budget,
    watch::{Teller, Watch},
};
use pulse_link::Out;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

/// The worst case of a call, which is on disk by now. Without a call it stays spent, like one that got lost.
#[must_use]
pub(crate) struct Reserved(u64);

/// `T` is the reply, and `C` is what the node keeps about the call until then.
pub(crate) struct Caller<T, C> {
    pub watch: Watch,
    budget: Budget,
    calling: Option<(Receiver<T>, C)>,
}

impl<T: Send + 'static, C> Caller<T, C> {
    /// Clones of a budget share one limit, so a node may have several of these side by side.
    pub fn new(watch: Watch, budget: &Budget) -> Self {
        Self { watch, budget: budget.clone(), calling: None }
    }

    pub fn is_busy(&self) -> bool {
        self.calling.is_some()
    }

    /// What the node keeps about the call under way.
    pub fn about(&self) -> Option<&C> {
        self.calling.as_ref().map(|(_, about)| about)
    }

    pub fn about_mut(&mut self) -> Option<&mut C> {
        self.calling.as_mut().map(|(_, about)| about)
    }

    /// The error says which limit is reached.
    pub fn reserve(&self, worst: u64) -> Result<Reserved, &'static str> {
        self.budget.reserve(worst).map(|()| Reserved(worst))
    }

    /// `call` gives the reply and what it cost.
    pub fn start<F>(&mut self, Reserved(worst): Reserved, about: C, out: &mut Out, call: impl FnOnce(Teller) -> F)
    where
        F: Future<Output = (T, u64)> + Send + 'static,
    {
        let (send, reply) = channel();
        let (budget, call) = (self.budget.clone(), call(self.watch.start(out)));
        tokio::spawn(async move {
            let (came, cost) = call.await;
            budget.settle(worst, cost);
            // The node may be gone by now, and then nobody wants it.
            let _ = send.send(came);
        });
        self.calling = Some((reply, about));
    }

    /// Passes on what viewers may follow, and gives the reply once it is there. The error is a call that broke off,
    /// which counts in full.
    pub fn came(&mut self, out: &mut Out) -> Option<(Result<T, &'static str>, C)> {
        self.watch.pass_on(out);
        let (reply, _) = self.calling.as_ref()?;
        let reply = match reply.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("the call broke off"),
            Ok(reply) => Ok(reply),
        };
        let (_, about) = self.calling.take()?;
        let (day_usd, day_cap_usd) = self.budget.day_usd().unzip();
        let (spent_usd, cap_usd) = (self.budget.spent_usd(), self.budget.cap_usd());
        tracing::info!(work = ?self.watch.work(), spent_usd, cap_usd, day_usd, day_cap_usd, "spend");
        Some((reply, about))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_wire::claude::Work;
    use std::time::Duration;

    const CENT: u64 = 10_000_000;

    fn caller(name: &str) -> Caller<&'static str, u8> {
        let home = std::env::temp_dir().join(format!("pulse-caller-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        Caller::new(Watch::new(Work::Reply, &[], false), &Budget::open(0.5, &home, "x"))
    }

    async fn end(caller: &mut Caller<&'static str, u8>) -> (Result<&'static str, &'static str>, u8) {
        loop {
            if let Some(came) = caller.came(&mut Out::new(None)) {
                return came;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }

    #[tokio::test]
    async fn a_reply_comes_once_with_what_it_is_about_and_costs_what_it_cost() {
        let mut caller = caller("reply");
        let set_aside = caller.reserve(40 * CENT).unwrap();
        assert!(caller.reserve(20 * CENT).is_err(), "the worst case counts before the call");
        caller.start(set_aside, 7, &mut Out::new(None), |_| async { ("hi", CENT) });
        assert!(caller.is_busy() && caller.about() == Some(&7));
        assert_eq!(end(&mut caller).await, (Ok("hi"), 7));
        assert!(!caller.is_busy() && caller.came(&mut Out::new(None)).is_none());
        assert!((caller.budget.spent_usd() - 0.01).abs() < 1e-9);
    }

    #[tokio::test]
    async fn a_call_that_breaks_off_is_told_and_counts_in_full() {
        let mut caller = caller("broken");
        let set_aside = caller.reserve(40 * CENT).unwrap();
        caller.start(set_aside, 7, &mut Out::new(None), |_| async { panic!("as a bug would") });
        assert_eq!(end(&mut caller).await, (Err("the call broke off"), 7));
        assert!((caller.budget.spent_usd() - 0.4).abs() < 1e-9);
    }
}

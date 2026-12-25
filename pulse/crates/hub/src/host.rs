//! Runs a node inside the hub process, and starts another when it stops.
//!
//! A node that lags or panics is replaced by a new one that hears only what is said from then
//! on: a replay could bring back the very signal that broke it. The wait before that doubles
//! while it keeps failing, up to a maximum, and it is never given up, because a stream lasts for
//! hours. The other nodes run on meanwhile. The same holds for a program that a node only asks.

use crate::{
    hub::{Hub, now},
    session::serve,
};
use futures_util::FutureExt;
use pulse_core::{Limits, Pass, Secret, Trust, rate::Rate};
use pulse_link::{
    Backoff, Error, Join, Link, Node, Place,
    node::run,
    program::{Answers, Running, joins},
};
use pulse_wire::{Down, part, stage};
use serde_json::json;
use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    panic::AssertUnwindSafe,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::task::{JoinHandle, spawn_blocking};

/// Joins the node that `make` returns through the same session loop as a remote node, and keeps
/// it up. Returns once it has been accepted, so anything said afterwards reaches it. Only
/// this first start can fail.
pub async fn host<N, F>(hub: Arc<Hub>, mut make: F) -> Result<(), Error>
where
    N: Node,
    F: FnMut() -> Result<N, Error> + Send + 'static,
{
    let node = make()?;
    hub.bus().admit(pass_of::<N>())?;
    let seat = join::<N>(&hub).await?;
    tokio::spawn(supervise(hub, make, node, seat));
    Ok(())
}

/// What a node brings with it.
fn pass_of<N: Node>() -> Pass {
    let owned = |topics: &[&str]| topics.iter().map(|t| t.to_string()).collect::<Vec<_>>();
    Pass {
        who: N::WHO.into(),
        say: owned(N::MAY.say),
        hear: owned(N::MAY.hear),
        peek: owned(N::MAY.peek),
        rate: N::MAY.rate.map(Rate),
        ..Default::default()
    }
}

/// The hub's own process, for nodes that could be anywhere. One that has a pass in the file is left to whoever joins with it.
pub struct Inside(pub Arc<Hub>);

impl Place for Inside {
    async fn node<N, F>(&self, make: F) -> Result<(), Error>
    where
        N: Node,
        F: FnMut() -> Result<N, Error> + Send + 'static,
    {
        if self.0.bus().runs_elsewhere(pass_of::<N>())? {
            tracing::info!(who = N::WHO, "runs in another program, by its [[pass]]");
            return Ok(());
        }
        host(self.0.clone(), make).await
    }
}

/// The name of this program in a `run`.
const ITSELF: &str = "pulse";

/// The program and arguments of a `run`, where `pulse` is this very program.
pub fn command(run: &[String]) -> Vec<String> {
    let mut command = run.to_vec();
    if let Some(name) = command.first_mut().filter(|name| *name == ITSELF)
        && let Ok(me) = std::env::current_exe()
    {
        *name = me.display().to_string();
    }
    command
}

/// A node's end of its link, and the hub's side of it, which ends once the name is free again.
type Seat = (Link, JoinHandle<()>);

async fn join<N: Node>(hub: &Arc<Hub>) -> Result<Seat, Error> {
    let hear = [N::MAY.hear, N::MAY.peek].concat().into_iter().map(String::from).collect();
    let (mut link, end) = Link::local(Join { who: N::WHO.into(), hear, ..Default::default() }).await?;
    let serving = tokio::spawn(serve(end, hub.clone(), Trust::InProcess));
    match link.recv().await? {
        Some(Down::Ready { .. }) => Ok((link, serving)),
        other => Err(format!("hub refused {}: {other:?}", N::WHO).into()),
    }
}

async fn supervise<N, F>(hub: Arc<Hub>, mut make: F, mut node: N, mut seat: Seat)
where
    N: Node,
    F: FnMut() -> Result<N, Error> + Send + 'static,
{
    let mut waits = Waits::new(hub.bus().limits());
    loop {
        let (link, serving) = seat;
        let started = Instant::now();
        let mut why = ended(run(link, &mut node)).await.unwrap_or_else(|| "the hub let go of it".into());
        let mut ran = started.elapsed();
        // What it said last is still being taken in, and its name is taken until then.
        let _ = serving.await;
        // It may own programs, and waits for them to end.
        let _ = spawn_blocking(move || drop(node)).await;
        // The next one does not know what this one put on screen, and nobody else may remove it.
        if N::MAY.say.iter().any(|topic| topic.starts_with("stage.")) {
            let _ = hub.say(N::WHO, stage::CLEAR, json!({}), None);
        }
        (node, seat) = loop {
            tell(&hub, N::WHO, Some(&why));
            waits.next(N::WHO, &why, ran).await;
            ran = Duration::ZERO;
            let mut again = None;
            let start = async {
                let node = make()?;
                again = Some((node, join::<N>(&hub).await?));
                Ok(())
            };
            let failed = ended(start).await;
            match again {
                Some(again) => break again,
                None => why = failed.unwrap_or_default(),
            }
        };
        tell(&hub, N::WHO, None);
        tracing::info!(who = N::WHO, "node started again");
    }
}

/// Says for a part whether it works.
fn tell(hub: &Hub, who: &str, down: Option<&str>) {
    let status = part::Status { down: down.map(String::from) };
    if let Err(e) = hub.say(who, part::STATUS, json!(status), None) {
        tracing::warn!(who, why = %e.why, "its status was refused");
    }
}

/// How often a program is looked at.
const LOOK: Duration = Duration::from_millis(250);

/// The longest that a program may load, in times of `Waits::well`.
const LOADS: u32 = 10;

/// Keeps a program up that others ask, such as a voice that stays loaded. `start` runs it, and
/// only the first time can fail. One that hangs is replaced if somebody tells `answers` of it.
pub fn keep_program<F>(
    hub: Arc<Hub>,
    who: impl Into<String>,
    answers: Arc<Answers>,
    mut start: F,
) -> std::io::Result<()>
where
    F: FnMut() -> std::io::Result<Running> + Send + 'static,
{
    let who = who.into();
    let mut waits = Waits::new(hub.bus().limits());
    // Longer each time, or one that loads slowly would be started again for ever.
    let mut loading = Backoff::new(waits.well, waits.well * LOADS);
    let mut running = start()?;
    answers.started(loading.step());
    tokio::spawn(async move {
        loop {
            tell(&hub, &who, None);
            let started = Instant::now();
            let (mut why, hung) = loop {
                if let Some(why) = running.ended() {
                    break (why, false);
                }
                if let Some(why) = answers.hung() {
                    break (why, true);
                }
                tokio::time::sleep(LOOK).await;
            };
            if answers.any() {
                loading.reset();
            }
            // One that never answered was not well, however long it ran.
            let mut ran = if hung && !answers.any() { Duration::ZERO } else { started.elapsed() };
            // The next one needs its port. This waits for it to end.
            let _ = spawn_blocking(move || drop(running)).await;
            // What it said last is still being taken in.
            let asked = Instant::now();
            while hub.bus().is_here(&who) && asked.elapsed() < LOOK * 4 {
                tokio::time::sleep(LOOK / 10).await;
            }
            hub.bus().clear_after(&who, now());
            running = loop {
                tell(&hub, &who, Some(&why));
                waits.next(&who, &why, ran).await;
                ran = Duration::ZERO;
                match start() {
                    Ok(again) => break again,
                    Err(e) => why = e.to_string(),
                }
            };
            answers.started(loading.step());
        }
    });
    Ok(())
}

/// Starts each program that has a `run` in its pass, and keeps it up. `at` is where the hub listens, and `home` the folder of
/// the settings. Like a node, only its first start can fail.
pub fn programs(hub: &Arc<Hub>, at: SocketAddr, home: &Path) -> Result<(), Error> {
    // Nobody can call an address that stands for all of them.
    let ip = match at.ip() {
        IpAddr::V4(ip) if ip.is_unspecified() => Ipv4Addr::LOCALHOST.into(),
        IpAddr::V6(ip) if ip.is_unspecified() => Ipv6Addr::LOCALHOST.into(),
        ip => ip,
    };
    let url = format!("ws://{}/ws", SocketAddr::new(ip, at.port()));
    let passes = hub.bus().passes().to_vec();
    for pass in passes.into_iter().filter(|pass| !pass.run.is_empty()) {
        let (who, url, home) = (pass.who.clone(), url.clone(), home.to_path_buf());
        let start = move || {
            let key = pass.key.as_ref().and_then(Secret::reveal).unwrap_or_default();
            joins(&command(&pass.run), &home, &url, &pass.who, key)
        };
        keep_program(hub.clone(), who.clone(), Arc::default(), start)
            .map_err(|e| format!("cannot start `run` of the [[pass]] for {who}: {e}"))?;
    }
    Ok(())
}

/// Waits for `work`. Says what went wrong, if something did.
async fn ended(work: impl Future<Output = Result<(), Error>>) -> Option<String> {
    match AssertUnwindSafe(work).catch_unwind().await {
        Ok(Ok(())) => None,
        Ok(Err(e)) => Some(e.to_string()),
        // The panic hook has already printed what it said and where.
        Err(_) => Some("it panicked".into()),
    }
}

/// The waits between one start of a node and the next.
struct Waits {
    backoff: Backoff,
    /// A node that ran for this long was well.
    well: Duration,
}

impl Waits {
    fn new(limits: Limits) -> Self {
        let well = Duration::from_millis(limits.restart_max_ms);
        Self { backoff: Backoff::new(Duration::from_millis(limits.restart_ms), well), well }
    }

    async fn next(&mut self, who: &str, why: &str, ran: Duration) {
        if ran >= self.well {
            self.backoff.reset();
        }
        let wait = self.backoff.step();
        tracing::error!(who, %why, wait_ms = wait.as_millis() as u64, "stopped, starting it again");
        tokio::time::sleep(wait).await;
    }
}

//! Twitch sense: reads a channel's chat anonymously and says `twitch.chat` to the hub, and
//! `twitch.event` for subs, gifts and raids, and `twitch.removed` for what a moderator took away.
//! Follows are not in chat. With the owner's login they come over a second connection.
//!
//! Chat, follows and the hub side run separately, so losing one never drops the others.

pub mod follows;
pub mod irc;
pub mod login;

use futures_util::{SinkExt, StreamExt};
use irc::Line;
use pulse_core::{Pass, rate::Rate};
use pulse_link::{Backoff, Error, Join, Link};
use pulse_wire::{Down, part, twitch};
use serde_json::json;
use std::{
    collections::{HashSet, VecDeque},
    time::Duration,
};
use tokio::{
    sync::{broadcast, watch},
    time::timeout,
};
use tokio_tungstenite::{connect_async, tungstenite::Message};

pub const IRC_URL: &str = "wss://irc-ws.chat.twitch.tv:443";

/// Chat held while the hub is away. Beyond this the oldest is dropped.
const BACKLOG: usize = 256;
/// Message ids remembered, so a redelivery is not said twice.
const REMEMBERED: usize = 1024;

/// Its name on the bus, and all it may say. It hears nothing.
pub const WHO: &str = "twitch";
pub const SAYS: [&str; 2] = ["twitch.**", part::STATUS];

/// Three times a raid of 100 messages a second. One second's worth is also more than
/// [`BACKLOG`], so chat held while the hub was away is not refused when it comes back.
const RATE: Rate = Rate(300);

/// The pass of the reader that the hub starts.
pub fn pass(key: &str) -> Pass {
    Pass {
        who: WHO.into(),
        key: Some(key.to_string().into()),
        rate: Some(RATE),
        say: SAYS.map(String::from).to_vec(),
        ..Default::default()
    }
}

pub struct Config {
    pub hub_url: String,
    pub hub_key: Option<String>,
    /// Channel login, without `#`.
    pub channel: String,
    pub irc_url: String,
    /// Without it there is no login, and nobody hears of follows.
    pub follows: Option<follows::Config>,
    pub timing: Timing,
}

#[derive(Clone, Copy)]
pub struct Timing {
    /// First retry delay; it doubles up to `max`.
    pub retry: Duration,
    pub max: Duration,
    /// How long Twitch may take to confirm the `JOIN`.
    pub join: Duration,
    /// After this long without a word, Twitch is asked whether it is still there.
    pub silence: Duration,
    /// How long it may take to answer that. After it the link is dead.
    pub answer: Duration,
    /// How often the login is checked. Twitch wants it hourly from every app that keeps one.
    pub check: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            retry: Duration::from_secs(1),
            max: Duration::from_secs(30),
            join: Duration::from_secs(10),
            silence: Duration::from_secs(45),
            answer: Duration::from_secs(10),
            check: Duration::from_secs(60 * 60),
        }
    }
}

struct Seen {
    most: usize,
    ids: HashSet<String>,
    order: VecDeque<String>,
}

impl Seen {
    fn of(most: usize) -> Self {
        Self { most, ids: HashSet::new(), order: VecDeque::new() }
    }

    /// False if `id` was already seen. A message without an id is always new.
    fn first_time(&mut self, id: &str) -> bool {
        if id.is_empty() {
            return true;
        }
        if !self.ids.insert(id.into()) {
            return false;
        }
        self.order.push_back(id.into());
        if self.order.len() > self.most
            && let Some(old) = self.order.pop_front()
        {
            self.ids.remove(&old);
        }
        true
    }
}

/// A topic and its body.
type Said = (&'static str, serde_json::Value);

/// What is wrong with each side.
#[derive(Default)]
struct Health {
    chat: Option<String>,
    follows: Option<String>,
}

impl Health {
    fn status(&self) -> part::Status {
        let follows = self.follows.as_ref().map(|why| format!("no follows: {why}"));
        let down: Vec<String> = self.chat.iter().cloned().chain(follows).collect();
        part::Status { down: (!down.is_empty()).then(|| down.join("; ")) }
    }
}

/// Runs for ever, retrying whichever side is down.
pub async fn run(cfg: Config) {
    // `ring` is deprecated for lacking post-quantum key exchange; the alternative needs a
    // heavier native build. Installing twice is fine.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (chat, queued) = broadcast::channel(BACKLOG);
    // Not in the queue of chat, where a flood could push it out.
    let follows = cfg.follows.as_ref().map(|_| "not connected yet".into());
    let health = Health { chat: Some("not in the chat yet".into()), follows };
    let (tell, status) = watch::channel(health);
    let follows = async {
        if let Some(follows) = &cfg.follows {
            follows::run(&cfg, follows, &chat, &tell).await;
        }
    };
    tokio::join!(listen(&cfg, &chat, &tell), follows, publish(&cfg, queued, status));
}

/// Twitch side: keeps a chat session open.
async fn listen(cfg: &Config, chat: &broadcast::Sender<Said>, tell: &watch::Sender<Health>) {
    let mut backoff = Backoff::new(cfg.timing.retry, cfg.timing.max);
    let mut seen = Seen::of(REMEMBERED);
    loop {
        if let Err(e) = chat_session(cfg, chat, tell, &mut seen, &mut backoff).await {
            report(tell, |health| &mut health.chat, Some(e.to_string()));
            tracing::warn!(error = %e, "twitch session ended");
        }
        backoff.wait().await;
    }
}

/// Says it only if it is news.
fn report(tell: &watch::Sender<Health>, side: fn(&mut Health) -> &mut Option<String>, down: Option<String>) {
    tell.send_if_modified(|health| {
        let side = side(health);
        let news = *side != down;
        *side = down;
        news
    });
}

async fn chat_session(
    cfg: &Config,
    chat: &broadcast::Sender<Said>,
    tell: &watch::Sender<Health>,
    seen: &mut Seen,
    backoff: &mut Backoff,
) -> Result<(), Error> {
    let (mut tw, _) = match timeout(cfg.timing.join, connect_async(cfg.irc_url.as_str())).await {
        Ok(Ok(open)) => open,
        Ok(Err(e)) => return Err(format!("cannot reach Twitch: {e}").into()),
        Err(_) => return Err("cannot reach Twitch: it does not answer".into()),
    };
    let nick = format!("justinfan{}", std::process::id() % 90_000 + 10_000);
    let channel = cfg.channel.to_lowercase();
    for line in [
        "CAP REQ :twitch.tv/tags twitch.tv/commands".to_string(),
        "PASS SCHMOOCHIES".to_string(),
        format!("NICK {nick}"),
        format!("JOIN #{channel}"),
    ] {
        tw.send(Message::text(line)).await?;
    }

    let mut joined = false;
    // Whether Twitch was asked if it is still there, and has said nothing since.
    let mut asked = false;
    loop {
        let patience = match (joined, asked) {
            (false, _) => cfg.timing.join,
            (true, false) => cfg.timing.silence,
            (true, true) => cfg.timing.answer,
        };
        let next = match timeout(patience, tw.next()).await {
            Ok(next) => next,
            Err(_) if !joined => {
                return Err(format!("twitch did not let it into #{channel}. Is that the channel's name?").into());
            }
            Err(_) if asked => return Err("twitch stopped answering".into()),
            Err(_) => {
                tw.send(Message::text("PING :pulse")).await?;
                asked = true;
                continue;
            }
        };
        asked = false;
        let Some(message) = next else { return Ok(()) };
        let Message::Text(frame) = message? else { continue };
        for line in frame.lines() {
            match irc::parse(line) {
                Line::Joined { nick: who, room } if who == nick && room == channel => {
                    joined = true;
                    backoff.reset();
                    report(tell, |health| &mut health.chat, None);
                    tracing::info!(%channel, "joined twitch chat");
                }
                Line::Chat(message) if seen.first_time(&message.id) => {
                    // Fails only when the publisher is gone, and `run` holds both.
                    let _ = chat.send((twitch::CHAT, serde_json::to_value(message)?));
                }
                Line::Event(event) if seen.first_time(&event.id) => {
                    let _ = chat.send((twitch::EVENT, serde_json::to_value(event)?));
                }
                Line::Removed(removed) => {
                    let _ = chat.send((twitch::REMOVED, serde_json::to_value(removed)?));
                }
                Line::Ping(p) => tw.send(Message::text(format!("PONG :{p}"))).await?,
                Line::Reconnect => return Ok(()),
                Line::Chat(_) | Line::Event(_) | Line::Joined { .. } | Line::Other => {}
            }
        }
    }
}

/// Hub side: keeps a link open and drains queued chat into it.
async fn publish(cfg: &Config, mut queued: broadcast::Receiver<Said>, mut status: watch::Receiver<Health>) {
    let mut backoff = Backoff::new(cfg.timing.retry, cfg.timing.max);
    let mut pending = None;
    loop {
        if let Err(e) = hub_session(cfg, &mut queued, &mut status, &mut pending, &mut backoff).await {
            tracing::warn!(error = %e, "hub link ended");
        }
        backoff.wait().await;
    }
}

async fn hub_session(
    cfg: &Config,
    queued: &mut broadcast::Receiver<Said>,
    status: &mut watch::Receiver<Health>,
    pending: &mut Option<Said>,
    backoff: &mut Backoff,
) -> Result<(), Error> {
    let join = Join { who: WHO.into(), key: cfg.hub_key.clone(), ..Default::default() };
    let mut hub = Link::join(&cfg.hub_url, join).await?;
    match hub.recv().await? {
        Some(Down::Ready { .. }) => backoff.reset(),
        other => return Err(format!("hub refused join: {other:?}").into()),
    }
    // This hub may not know it.
    status.mark_changed();
    loop {
        if let Some((topic, body)) = pending.as_ref() {
            hub.say(topic, body.clone()).await?;
            *pending = None;
        }
        // Reading is what answers the hub's pings.
        tokio::select! {
            frame = hub.recv() => match frame? {
                Some(Down::Nope { code, why, .. }) => tracing::warn!(?code, %why, "hub refused a message"),
                Some(_) => {}
                None => return Ok(()),
            },
            // Fails only when the other side is gone, and `run` holds both.
            Ok(()) = status.changed() => {
                let now = json!(status.borrow_and_update().status());
                hub.say(part::STATUS, now).await?;
            }
            said = queued.recv() => match said {
                Ok(said) => *pending = Some(said),
                Err(broadcast::error::RecvError::Lagged(n)) => tracing::warn!(dropped = n, "chat backlog overflowed"),
                Err(broadcast::error::RecvError::Closed) => return Ok(()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_redelivered_message_is_recognised_and_memory_is_bounded() {
        let mut seen = Seen::of(REMEMBERED);
        assert!(seen.first_time("a"));
        assert!(!seen.first_time("a"));
        assert!(seen.first_time("") && seen.first_time(""));
        for i in 0..REMEMBERED {
            seen.first_time(&i.to_string());
        }
        assert_eq!(seen.ids.len(), REMEMBERED);
    }
}

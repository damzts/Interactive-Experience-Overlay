//! Twitch sense: reads a channel's chat anonymously and says `twitch.chat` to the hub, and
//! `twitch.event` for subs, gifts and raids, and `twitch.removed` for what a moderator took away.
//! Follows are not in chat. With the owner's login they come over a second connection.
//!
//! Chat and follows run separately, so losing one never drops the other.

pub mod follows;
pub mod irc;
pub mod login;

use futures_util::{SinkExt, StreamExt};
use irc::Line;
use pulse_link::{Backoff, Error, Grant, Node, Out};
use pulse_settings::system;
use pulse_wire::{part, twitch};
use serde_json::json;
use std::{
    collections::{HashSet, VecDeque},
    sync::Arc,
    time::Duration,
};
use tokio::{
    sync::{Mutex, broadcast, broadcast::error::RecvError, watch},
    task::JoinHandle,
    time::timeout,
};
use tokio_tungstenite::{connect_async, tungstenite::Message};

pub const IRC_URL: &str = "wss://irc-ws.chat.twitch.tv:443";

/// Three times a raid of 100 messages a second.
const RATE: u32 = 300;
/// What Twitch sent and the node has not said yet. Beyond this the oldest is dropped. It is less than
/// [`RATE`], so that nothing of it is refused.
const BACKLOG: usize = 256;
/// Message ids remembered, so a redelivery is not said twice.
const REMEMBERED: usize = 1024;

pub struct Config {
    /// Channel login, without `#`.
    pub channel: String,
    pub irc_url: String,
    pub ignored: Ignored,
    /// Without it there is no login, and nobody hears of follows.
    pub follows: Option<follows::Config>,
    pub timing: Timing,
}

/// Accounts, like bots, that no feature shall read, answer or count.
#[derive(Default)]
pub struct Ignored {
    /// In small letters.
    pub logins: Vec<String>,
    /// The other account of the host, who is never ignored.
    pub host_id: Option<String>,
}

impl Ignored {
    fn has(&self, login: &str, user_id: &str) -> bool {
        self.host_id.as_deref() != Some(user_id) && self.logins.iter().any(|name| name == login)
    }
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
        let limits = &system::get().twitch;
        Self {
            retry: Duration::from_secs(limits.retry_seconds),
            max: Duration::from_secs(limits.retry_most_seconds),
            join: Duration::from_secs(10),
            silence: Duration::from_secs(limits.silence_seconds),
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

/// What was said already.
struct Told {
    messages: Seen,
    follows: Seen,
    followers: Seen,
}

/// Reads Twitch for a node, and then for the one that takes its place.
pub struct Reader {
    cfg: Config,
    /// Taken for as long as a node is read for, so that two never read at once.
    told: Mutex<Told>,
}

impl Reader {
    pub fn new(cfg: Config) -> Arc<Self> {
        let [messages, follows, followers] = [REMEMBERED, REMEMBERED, follows::PEOPLE].map(Seen::of);
        Arc::new(Self { cfg, told: Mutex::new(Told { messages, follows, followers }) })
    }

    /// Runs for ever, retrying whichever side is down.
    async fn run(&self, chat: broadcast::Sender<Said>, tell: watch::Sender<Health>) {
        let Self { cfg, told } = self;
        let Told { messages, follows, followers } = &mut *told.lock().await;
        let follows = async {
            if let Some(own) = &cfg.follows {
                follows::run(cfg, own, follows, followers, &chat, &tell).await;
            }
        };
        tokio::join!(listen(cfg, messages, &chat, &tell), follows);
    }
}

pub struct TwitchNode {
    said: broadcast::Receiver<Said>,
    health: watch::Receiver<Health>,
    reading: JoinHandle<()>,
}

impl TwitchNode {
    /// Must be called inside a Tokio runtime.
    pub fn start(reader: Arc<Reader>) -> Self {
        // `ring` is deprecated for lacking post-quantum key exchange; the alternative needs a
        // heavier native build. Installing twice is fine.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (chat, said) = broadcast::channel(BACKLOG);
        // Not in the queue of chat, where a flood could push it out.
        let follows = reader.cfg.follows.as_ref().map(|_| "not connected yet".into());
        let (tell, mut health) = watch::channel(Health { chat: Some("not in the chat yet".into()), follows });
        health.mark_changed();
        let reading = tokio::spawn(async move { reader.run(chat, tell).await });
        Self { said, health, reading }
    }
}

impl Drop for TwitchNode {
    fn drop(&mut self) {
        self.reading.abort();
    }
}

impl Node for TwitchNode {
    const WHO: &str = "twitch";
    const MAY: Grant = Grant {
        say: &[twitch::CHAT, twitch::IGNORED, twitch::EVENT, twitch::REMOVED, part::STATUS],
        rate: Some(RATE),
        ..Grant::NONE
    };

    async fn outside(&mut self) -> Out {
        let mut out = Out::new(None);
        tokio::select! {
            said = self.said.recv() => match said {
                Ok((topic, body)) => out.say(topic, body),
                Err(RecvError::Lagged(n)) => tracing::warn!(dropped = n, "chat backlog overflowed"),
                // `Reader::run` never ends by itself.
                Err(RecvError::Closed) => out.fail("it panicked"),
            },
            Ok(()) = self.health.changed() => out.say(part::STATUS, json!(self.health.borrow().status())),
        }
        out
    }
}

/// Keeps a chat session open.
async fn listen(cfg: &Config, seen: &mut Seen, chat: &broadcast::Sender<Said>, tell: &watch::Sender<Health>) {
    let mut backoff = Backoff::new(cfg.timing.retry, cfg.timing.max);
    loop {
        if let Err(e) = chat_session(cfg, chat, tell, seen, &mut backoff).await {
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
                    let ignored = cfg.ignored.has(&message.login, &message.user_id);
                    // On a topic of its own, so that nobody has to look for it in the others' chat.
                    let topic = if ignored { twitch::IGNORED } else { twitch::CHAT };
                    // Fails only when the node is gone, and then this ends too.
                    let _ = chat.send((topic, serde_json::to_value(message)?));
                }
                Line::Event(event) if seen.first_time(&event.id) => {
                    if event.what.by().is_some_and(|user| cfg.ignored.has(&user.login, &user.user_id)) {
                        continue;
                    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use pulse_link::{Join, Link, node::run};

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

    #[tokio::test]
    async fn a_node_whose_reading_ended_fails_so_that_the_hub_starts_another() {
        let nowhere = "ws://127.0.0.1:9".into();
        let cfg = Config {
            channel: "chan".into(),
            irc_url: nowhere,
            ignored: Ignored::default(),
            follows: None,
            timing: Timing::default(),
        };
        let mut node = TwitchNode::start(Reader::new(cfg));
        node.reading.abort();
        let (link, _hub) = Link::local(Join::default()).await.unwrap();
        assert_eq!(run(link, &mut node).await.unwrap_err().to_string(), "it panicked");
    }
}

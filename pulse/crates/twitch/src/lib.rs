//! Twitch sense: reads a channel's chat anonymously and says `twitch.chat` to the hub.
//! Read-only for now (no OAuth), so there are no follows, subs or redemptions yet.

pub mod irc;

use futures_util::{SinkExt, StreamExt};
use irc::Line;
use pulse_link::{Error, Join, Link};
use pulse_wire::{Down, twitch};
use std::time::Duration;
use tokio_tungstenite::{connect_async, tungstenite::Message};

const IRC_URL: &str = "wss://irc-ws.chat.twitch.tv:443";

pub struct Config {
    pub hub_url: String,
    pub hub_key: Option<String>,
    /// Channel login, without `#`.
    pub channel: String,
}

/// Runs until the hub goes away. Twitch drops are retried with backoff.
pub async fn run(cfg: Config) -> Result<(), Error> {
    let mut hub =
        Link::join(&cfg.hub_url, Join { who: "twitch".into(), key: cfg.hub_key.clone(), ..Default::default() }).await?;
    match hub.recv().await? {
        Some(Down::Ready { .. }) => {}
        other => return Err(format!("hub refused join: {other:?}").into()),
    }

    let mut backoff = Duration::from_secs(1);
    loop {
        match chat_session(&cfg.channel, &mut hub).await {
            Ok(()) => backoff = Duration::from_secs(1),
            Err(e) => tracing::warn!(error = %e, "twitch session ended"),
        }
        tokio::time::sleep(backoff).await;
        backoff = (backoff * 2).min(Duration::from_secs(30));
    }
}

async fn chat_session(channel: &str, hub: &mut Link) -> Result<(), Error> {
    let (mut tw, _) = connect_async(IRC_URL).await?;
    let nick = format!("justinfan{}", std::process::id() % 90_000 + 10_000);
    for line in [
        "CAP REQ :twitch.tv/tags twitch.tv/commands".to_string(),
        "PASS SCHMOOCHIES".to_string(),
        format!("NICK {nick}"),
        format!("JOIN #{}", channel.to_lowercase()),
    ] {
        tw.send(Message::text(line)).await?;
    }
    tracing::info!(%channel, "joined twitch chat");

    while let Some(m) = tw.next().await {
        let Message::Text(frame) = m? else { continue };
        for line in frame.lines() {
            match irc::parse(line) {
                Line::Chat(chat) => hub.say(twitch::CHAT, serde_json::to_value(chat)?).await?,
                Line::Ping(p) => tw.send(Message::text(format!("PONG :{p}"))).await?,
                Line::Joined { .. } | Line::Reconnect | Line::Other => {}
            }
        }
    }
    Ok(())
}

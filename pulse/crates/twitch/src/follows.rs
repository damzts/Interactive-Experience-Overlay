//! New followers, over Twitch's EventSub. A lost connection has no replay: whoever follows while it
//! is away is never told.

use crate::{Health, Said, Seen, irc, login::Login, report};
use futures_util::StreamExt;
use pulse_link::{Backoff, Error, unix_ms};
use pulse_wire::twitch::{EVENT, Event, Happening, User};
use serde_json::{Value, json};
use std::{path::PathBuf, time::Duration};
use tokio::{
    net::TcpStream,
    sync::{broadcast, mpsc, watch},
    time::{Instant, sleep_until, timeout, timeout_at},
};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream, connect_async, tungstenite::Message};

/// Who follows again in one run of the hub is not told again, as long as fewer than this many
/// others came in between.
pub(crate) const PEOPLE: usize = 10_000;
/// Those who follow within this long of the first are told together.
const MOMENT: Duration = Duration::from_secs(1);
/// More than this in a moment are a crowd. It is told as a number, because one signal for each
/// would push chat out of the queue and use up what this node may say.
const EACH: usize = 5;
/// A crowd is told once nobody has come for this long, so that it is one line.
const QUIET: Duration = Duration::from_secs(5);
/// But it waits no longer than this.
const LONGEST: Duration = Duration::from_secs(60);

pub struct Config {
    /// The app that the owner registered on dev.twitch.tv. It is public.
    pub client_id: String,
    pub login: PathBuf,
    pub urls: Urls,
}

pub struct Urls {
    pub id: String,
    pub api: String,
    pub events: String,
}

impl Default for Urls {
    fn default() -> Self {
        Self {
            id: "https://id.twitch.tv/oauth2".into(),
            api: "https://api.twitch.tv/helix".into(),
            events: "wss://eventsub.wss.twitch.tv/ws".into(),
        }
    }
}

/// A follow and the id of the message that told it.
type Follow = (String, User);
type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;

#[derive(Debug, PartialEq)]
enum Frame {
    /// The id of the session, and how often Twitch says something.
    Welcome(String, Duration),
    Follow(Follow),
    /// Twitch closes this connection soon, and goes on at this address.
    Move(String),
    /// Why Twitch sends no more follows.
    Revoked(String),
    /// One that only shows that Twitch is still there, or that is not known.
    Other,
}

fn read(text: &str) -> Frame {
    let frame: Value = serde_json::from_str(text).unwrap_or_default();
    let at = |place: &str| frame.pointer(place).and_then(Value::as_str).map(irc::clean).filter(|v| !v.is_empty());
    let known = || {
        Some(match at("/metadata/message_type")?.as_str() {
            "session_welcome" => {
                let seconds = frame.pointer("/payload/session/keepalive_timeout_seconds").and_then(Value::as_u64);
                // From 10 to 600, says Twitch.
                Frame::Welcome(at("/payload/session/id")?, Duration::from_secs(seconds.unwrap_or(10).min(600)))
            }
            "session_reconnect" => Frame::Move(at("/payload/session/reconnect_url")?),
            "revocation" => Frame::Revoked(at("/payload/subscription/status")?),
            "notification" if at("/metadata/subscription_type")? == "channel.follow" => {
                let login = at("/payload/event/user_login")?;
                let display = at("/payload/event/user_name").unwrap_or_else(|| login.clone());
                let who = User { user_id: at("/payload/event/user_id")?, login, display };
                Frame::Follow((at("/metadata/message_id")?, who))
            }
            _ => return None,
        })
    };
    known().unwrap_or(Frame::Other)
}

/// Runs for ever.
pub(crate) async fn run(
    cfg: &crate::Config,
    own: &Config,
    seen: &mut Seen,
    known: &mut Seen,
    said: &broadcast::Sender<Said>,
    tell: &watch::Sender<Health>,
) {
    let (came, coming) = mpsc::unbounded_channel();
    tokio::join!(listen(cfg, own, seen, came, tell), gather(&cfg.channel, known, coming, said));
}

/// Keeps the login and the connection.
async fn listen(
    cfg: &crate::Config,
    own: &Config,
    seen: &mut Seen,
    came: mpsc::UnboundedSender<Follow>,
    tell: &watch::Sender<Health>,
) {
    let mut backoff = Backoff::new(cfg.timing.retry, cfg.timing.max);
    let mut login = None;
    loop {
        let Err(e) = session(cfg, own, &mut login, &came, seen, tell, &mut backoff).await;
        report(tell, |health| &mut health.follows, Some(e.to_string()));
        tracing::warn!(error = %e, "no news of follows");
        backoff.wait().await;
    }
}

async fn session(
    cfg: &crate::Config,
    own: &Config,
    login: &mut Option<Login>,
    came: &mpsc::UnboundedSender<Follow>,
    seen: &mut Seen,
    tell: &watch::Sender<Health>,
    backoff: &mut Backoff,
) -> Result<std::convert::Infallible, Error> {
    let timing = &cfg.timing;
    let login = match login {
        Some(login) => login,
        none => none.insert(Login::open(&own.client_id, &cfg.channel, &own.urls.id, &own.login, timing.join)?),
    };
    if let Some(why) = login.missing() {
        let asked = login.ask().await?;
        let why = format!("{why}. To log in, open the address in Pulse's window");
        tracing::warn!("no news of follows: {why}");
        report(tell, |health| &mut health.follows, Some(why));
        login.approved(asked).await?;
    }
    let channel = login.check().await?;
    let (mut socket, session, mut pace) = connect(&own.urls.events, timing.join).await?;
    login.subscribe(&own.urls.api, &channel, &session).await?;
    backoff.reset();
    report(tell, |health| &mut health.follows, None);
    tracing::info!("hears of new followers");

    // Fails only when the other side is gone, and `run` holds both.
    let mut follow = |(id, who): Follow| {
        if seen.first_time(&id) && !cfg.ignored.has(&who.login, &who.user_id) {
            let _ = came.send((id, who));
        }
    };
    let (mut heard, mut checked) = (Instant::now(), Instant::now());
    loop {
        tokio::select! {
            biased;
            message = socket.next() => {
                let text = match message {
                    Some(Ok(Message::Text(text))) => text,
                    Some(Ok(Message::Close(why))) => {
                        let code = why.map_or(0, |why| why.code.into());
                        return Err(format!("Twitch closed the connection, code {code}").into());
                    }
                    // A ping does not count as a sign of life here, says Twitch.
                    Some(Ok(_)) => continue,
                    Some(Err(e)) => return Err(e.into()),
                    None => return Err("Twitch closed the connection".into()),
                };
                heard = Instant::now();
                match read(&text) {
                    Frame::Follow(new) => follow(new),
                    Frame::Revoked(why) => return Err(format!("Twitch stopped telling who follows: {why}").into()),
                    Frame::Move(url) => {
                        let (new, _, new_pace) = connect(&url, timing.join).await?;
                        let mut old = std::mem::replace(&mut socket, new);
                        pace = new_pace;
                        // What the old one got before the new one was there is still in it.
                        let rest = async {
                            let _ = old.close(None).await;
                            while let Some(Ok(message)) = old.next().await {
                                if let Message::Text(text) = message
                                    && let Frame::Follow(new) = read(&text)
                                {
                                    follow(new);
                                }
                            }
                        };
                        let _ = timeout(timing.answer, rest).await;
                        heard = Instant::now();
                    }
                    Frame::Welcome(..) | Frame::Other => {}
                }
            }
            () = sleep_until(heard + pace + timing.answer) => return Err("Twitch stopped answering".into()),
            () = sleep_until(checked + timing.check) => {
                checked = Instant::now();
                if let Err(e) = login.check().await {
                    if login.missing().is_some() {
                        return Err(e);
                    }
                    tracing::warn!(error = %e, "could not check the login on Twitch, follows go on");
                }
            }
        }
    }
}

/// Connects and waits for the welcome.
async fn connect(url: &str, patience: Duration) -> Result<(Socket, String, Duration), Error> {
    let open = async {
        let (mut socket, _) = connect_async(url).await.map_err(|e| format!("cannot reach Twitch: {e}"))?;
        while let Some(message) = socket.next().await {
            if let Message::Text(text) = message?
                && let Frame::Welcome(session, pace) = read(&text)
            {
                return Ok((socket, session, pace));
            }
        }
        Err("Twitch closed the connection".into())
    };
    timeout(patience, open).await.map_err(|_| "cannot reach Twitch: it does not answer")?
}

/// Says who came: one by one, or as a number when it is a crowd.
async fn gather(
    room: &str,
    known: &mut Seen,
    mut coming: mpsc::UnboundedReceiver<Follow>,
    said: &broadcast::Sender<Said>,
) {
    while let Some(first) = coming.recv().await {
        if !known.first_time(&first.1.user_id) {
            continue;
        }
        let start = Instant::now();
        let (mut last, mut who, mut count) = (start, vec![first], 1);
        loop {
            let crowd = count > EACH;
            let end = if crowd { (last + QUIET).min(start + LONGEST) } else { start + MOMENT };
            let Ok(Some(next)) = timeout_at(end, coming.recv()).await else { break };
            if known.first_time(&next.1.user_id) {
                last = Instant::now();
                count += 1;
                if !crowd {
                    who.push(next);
                }
            }
        }
        let say = |id: String, what: Happening| {
            let event = Event { id, room: room.to_lowercase(), at: unix_ms(), what };
            let _ = said.send((EVENT, json!(event)));
        };
        if count > EACH {
            let id = who.swap_remove(0).0;
            say(id, Happening::Follows { count: count as u32 });
        } else {
            who.into_iter().for_each(|(id, who)| say(id, Happening::Follow { who }));
        }
    }
}

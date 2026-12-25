//! The owner's login on Twitch, which only follows need. The owner approves it on Twitch's own
//! page, so there is no password here. A token is never part of an error or of a log line.

use crate::irc;
use pulse_core::secret::Secret;
use pulse_link::{Error, PRIVATE};
use reqwest::{Client, RequestBuilder, StatusCode, redirect};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::json;
use std::{
    fmt,
    fs::File,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::time::{Instant, sleep};

/// All that the login may do: read who follows the channel.
const SCOPE: &str = "moderator:read:followers";
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// The file of the login.
#[derive(Deserialize)]
struct Kept {
    /// The app that it was given to. No other app can renew it.
    client_id: String,
    access_token: Secret,
    refresh_token: Secret,
    /// A renewal has begun. Twitch takes a refresh token once, so if the hub dies before the next
    /// one is written, this one may be used up.
    renewing: bool,
}

impl Kept {
    /// Written aside, forced to the disk and renamed, so there is always one whole login.
    fn save(&self, file: &Path) -> io::Result<()> {
        let kept = json!({
            "client_id": self.client_id,
            "access_token": self.access_token.reveal(),
            "refresh_token": self.refresh_token.reveal(),
            "renewing": self.renewing,
        });
        std::fs::create_dir_all(file.parent().unwrap_or(Path::new("")))?;
        let part = file.with_extension("part");
        let mut out = File::create(&part)?;
        out.write_all(kept.to_string().as_bytes())?;
        out.sync_all()?;
        drop(out);
        std::fs::rename(part, file)
    }
}

/// The login in `file`, if there is one for this app.
fn load(file: &Path, client_id: &str) -> Result<Option<Kept>, String> {
    let text = match std::fs::read(file) {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read {}: {e}", file.display())),
    };
    // What the parser says may quote a token.
    let kept: Kept = serde_json::from_slice(&text).map_err(|_| format!("{} is damaged", file.display()))?;
    Ok(Some(kept).filter(|kept| kept.client_id == client_id))
}

/// The owner's login on Twitch, below the folder of the settings.
pub fn file(home: &Path) -> PathBuf {
    home.join("cache").join("twitch-login.json")
}

/// What the owner has to do before follows can work, as far as the file tells.
pub fn missing(file: &Path, client_id: &str) -> Result<(), String> {
    let why = match load(file, client_id) {
        Ok(Some(_)) => return Ok(()),
        Ok(None) => "nobody has logged in yet".into(),
        Err(why) => why,
    };
    Err(format!("{why}. Start Pulse, open the address that its window shows, and approve it"))
}

/// A login that waits for the owner.
#[derive(Deserialize)]
pub struct Asked {
    device_code: Secret,
    user_code: String,
    verification_uri: String,
    /// In seconds, like `interval`.
    expires_in: u64,
    interval: u64,
}

/// Twitch understood, and said no.
struct Refusal {
    status: StatusCode,
    message: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {:?}", self.status.as_u16(), self.message)
    }
}

/// An error is a try that says nothing about the login, such as one without a network.
async fn send<T: DeserializeOwned>(request: RequestBuilder) -> Result<Result<T, Refusal>, Error> {
    let answer = request.send().await.map_err(|e| format!("cannot reach Twitch: {}", e.without_url()))?;
    let status = answer.status();
    if status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS {
        return Err(format!("Twitch cannot answer now: {}", status.as_u16()).into());
    }
    if !status.is_success() {
        #[derive(Default, Deserialize)]
        #[serde(default)]
        struct Body {
            message: String,
        }
        let message = answer.json::<Body>().await.unwrap_or_default().message;
        return Ok(Err(Refusal { status, message: irc::clean(&message).chars().take(120).collect() }));
    }
    // What the parser says may quote a token.
    Ok(Ok(answer.json().await.map_err(|_| "Twitch's answer cannot be read")?))
}

pub struct Login {
    client: Client,
    client_id: String,
    /// Login of the channel, whose owner has to approve.
    channel: String,
    id_url: String,
    file: PathBuf,
    kept: Option<Kept>,
    /// Why there is none, if there is none.
    gone: String,
}

impl Login {
    pub fn open(client_id: &str, channel: &str, id_url: &str, file: &Path, patience: Duration) -> Result<Self, Error> {
        let (kept, gone) = match load(file, client_id) {
            Ok(kept) => (kept, "nobody has logged in on Twitch".into()),
            Err(why) => (None, why),
        };
        Ok(Self {
            client: Client::builder().timeout(patience).redirect(redirect::Policy::none()).build()?,
            client_id: client_id.into(),
            channel: channel.to_lowercase(),
            id_url: id_url.into(),
            file: file.into(),
            kept,
            gone,
        })
    }

    /// What the owner has to know when there is no login.
    pub fn missing(&self) -> Option<&str> {
        self.kept.is_none().then_some(self.gone.as_str())
    }

    /// A login that is of no more use. Gives the reason back as an error.
    fn forget(&mut self, why: String) -> Error {
        self.kept = None;
        self.gone = why;
        if let Err(e) = std::fs::remove_file(&self.file)
            && e.kind() != ErrorKind::NotFound
        {
            tracing::warn!("cannot delete {}: {e}", self.file.display());
        }
        self.gone.as_str().into()
    }

    /// Shows the owner where to approve.
    pub async fn ask(&self) -> Result<Asked, Error> {
        let form = [("client_id", self.client_id.as_str()), ("scopes", SCOPE)];
        let started = send(self.client.post(format!("{}/device", self.id_url)).form(&form)).await?;
        let asked: Asked = started
            .map_err(|no| format!("Twitch refused to start the login: {no}. Is `client_id` the one of your app?"))?;
        tracing::info!(
            target: PRIVATE,
            "\n\n  To thank new followers, log in on Twitch once:\n  1. Open {}\n  2. Use the account of {}, and \
             look for the code {}\n  3. Approve it there\n",
            irc::clean(&asked.verification_uri),
            self.channel,
            irc::clean(&asked.user_code),
        );
        Ok(asked)
    }

    /// Waits until that is done.
    pub async fn approved(&mut self, asked: Asked) -> Result<(), Error> {
        let code = asked.device_code.reveal().unwrap_or_default();
        let form = [
            ("client_id", self.client_id.as_str()),
            ("scopes", SCOPE),
            ("device_code", code),
            ("grant_type", DEVICE_GRANT),
        ];
        let until = Instant::now() + Duration::from_secs(asked.expires_in.min(86_400));
        while Instant::now() < until {
            sleep(Duration::from_secs(asked.interval.clamp(1, 60))).await;
            match self.grant(&form).await {
                Ok(Ok(kept)) => {
                    self.keep(kept);
                    return Ok(());
                }
                Ok(Err(no)) if no.message != "authorization_pending" => {
                    return Err(format!("Twitch ended the login: {no}").into());
                }
                // The code stays good while the network is away.
                Ok(Err(_)) | Err(_) => {}
            }
        }
        Err("nobody approved the login in time".into())
    }

    async fn grant(&self, form: &[(&str, &str)]) -> Result<Result<Kept, Refusal>, Error> {
        #[derive(Deserialize)]
        struct Granted {
            access_token: Secret,
            refresh_token: Secret,
        }
        let granted = send::<Granted>(self.client.post(format!("{}/token", self.id_url)).form(form)).await?;
        Ok(granted.map(|Granted { access_token, refresh_token }| Kept {
            client_id: self.client_id.clone(),
            access_token,
            refresh_token,
            renewing: false,
        }))
    }

    fn keep(&mut self, kept: Kept) {
        if let Err(e) = kept.save(&self.file) {
            let file = self.file.display();
            tracing::error!("cannot write {file}: {e}. After a restart you have to log in on Twitch again");
        }
        self.kept = Some(kept);
    }

    /// The channel's `user_id`, if the login still holds. Renews it when it has run out. After an
    /// error, [`Self::missing`] says whether there still is one to try again.
    pub async fn check(&mut self) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct Account {
            login: String,
            user_id: String,
        }
        let ask = |login: &Self| login.sign(login.client.get(format!("{}/validate", login.id_url)));
        let mut answer = send::<Account>(ask(self)).await?;
        if answer.as_ref().is_err_and(|no| no.status == StatusCode::UNAUTHORIZED) {
            self.renew().await?;
            answer = send(ask(self)).await?;
        }
        let account = answer.map_err(|no| format!("Twitch refused the login: {no}"))?;
        if account.login != self.channel {
            let why = format!("the login was approved with another account than {}'s", self.channel);
            return Err(self.forget(why));
        }
        Ok(account.user_id)
    }

    async fn renew(&mut self) -> Result<(), Error> {
        let kept = self.kept.as_mut().ok_or("nobody has logged in yet")?;
        let cut_off = std::mem::replace(&mut kept.renewing, true);
        // If this cannot be written, neither could the new login, so the old one is not spent.
        if let Err(e) = kept.save(&self.file) {
            kept.renewing = cut_off;
            return Err(
                format!("cannot renew the login, because {} cannot be written: {e}", self.file.display()).into()
            );
        }
        let token = kept.refresh_token.clone();
        let form = [
            ("client_id", self.client_id.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", token.reveal().unwrap_or_default()),
        ];
        match self.grant(&form).await? {
            Ok(renewed) => {
                self.keep(renewed);
                Ok(())
            }
            Err(no)
                if no.status == StatusCode::UNAUTHORIZED
                    || no.message.eq_ignore_ascii_case("invalid refresh token") =>
            {
                let why = if cut_off { "a renewal of it was cut off" } else { "it ran out or was withdrawn" };
                Err(self.forget(format!("the login on Twitch no longer holds, because {why}")))
            }
            Err(no) => Err(format!("Twitch refused to renew the login: {no}. Is the type of your app Public?").into()),
        }
    }

    /// Adds what proves who asks.
    fn sign(&self, request: RequestBuilder) -> RequestBuilder {
        let token = self.kept.as_ref().and_then(|kept| kept.access_token.reveal());
        request.header("Client-Id", &self.client_id).bearer_auth(token.unwrap_or_default())
    }

    /// Asks for the follows of `user_id`, to be sent to the socket `session`.
    pub async fn subscribe(&self, api_url: &str, user_id: &str, session: &str) -> Result<(), Error> {
        let wanted = json!({
            "type": "channel.follow",
            "version": "2",
            "condition": { "broadcaster_user_id": user_id, "moderator_user_id": user_id },
            "transport": { "method": "websocket", "session_id": session },
        });
        let request = self.client.post(format!("{api_url}/eventsub/subscriptions")).json(&wanted);
        let answer = send::<serde::de::IgnoredAny>(self.sign(request)).await?;
        answer.map(drop).map_err(|no| format!("Twitch refused to tell who follows: {no}").into())
    }
}

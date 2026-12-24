use super::{Config, Table};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Twitch {
    /// Channel login, without `#`.
    pub channel: String,
    /// Of the app that the owner registered on dev.twitch.tv, for new followers. It is public.
    #[serde(default)]
    client_id: String,
}

impl Twitch {
    /// Nothing without one, and then there is no login and no news of followers.
    pub fn client_id(&self) -> Option<&str> {
        Some(self.client_id.as_str()).filter(|id| !id.is_empty())
    }
}

impl Table for Twitch {
    fn check(&self, _config: &Config) -> Result<(), String> {
        if self.channel.is_empty() {
            return Err("set `channel` under [twitch]".into());
        }
        if !self.client_id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("[twitch] `client_id` must be only the Client ID of your app on dev.twitch.tv".into());
        }
        Ok(())
    }
}

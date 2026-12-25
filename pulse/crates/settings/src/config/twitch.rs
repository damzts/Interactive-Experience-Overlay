use super::{Config, Table};
use serde::{Deserialize, Deserializer};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Twitch {
    /// Channel login, without `#`.
    pub channel: String,
    /// Of the app that the owner registered on dev.twitch.tv, for new followers. It is public.
    #[serde(default)]
    client_id: String,
    /// Logins of accounts, like bots, whose chat is only shown. In small letters and without `@`.
    #[serde(default, deserialize_with = "logins")]
    pub ignore: Vec<String>,
}

fn login(name: &str) -> String {
    name.strip_prefix('@').unwrap_or(name).to_lowercase()
}

fn logins<'de, D: Deserializer<'de>>(names: D) -> Result<Vec<String>, D::Error> {
    Ok(Vec::<String>::deserialize(names)?.iter().map(|name| login(name)).collect())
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
        // A name on the list may be a slip of the hand, so it is not quoted.
        let is_login = |name: &str| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        for (at, name) in self.ignore.iter().enumerate() {
            let why = if !is_login(name) {
                "is no login name. Use the one in the address of its Twitch page, with only letters, numbers and `_`"
            } else if *name == login(&self.channel) {
                "is your own channel, and the host cannot be ignored"
            } else {
                continue;
            };
            return Err(format!("[twitch] `ignore`: number {} {why}", at + 1));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::config::Config;

    #[test]
    fn whom_to_ignore_is_a_list_of_logins_and_never_the_host() {
        let ignore = |set: &str| {
            Config::parse(&format!("[twitch]\nchannel = 'Chan'\n{set}")).map(|config| config.twitch.unwrap().ignore)
        };
        assert_eq!(ignore("").unwrap(), Vec::<String>::new());
        assert_eq!(ignore("ignore = ['@Nightbot', 'stream_elements2']").unwrap(), ["nightbot", "stream_elements2"]);
        for (set, says) in [
            ("ignore = ['nightbot', 'FAKE KEY']", "`ignore`: number 2 is no login name"),
            ("ignore = ['']", "number 1 is no login name"),
            ("ignore = ['@@x']", "only letters, numbers and `_`"),
            ("ignore = ['nightbot', '@chan']", "number 2 is your own channel, and the host cannot be ignored"),
            ("ignore = 'FAKE'", "line 3: expected a sequence"),
        ] {
            let why = ignore(set).unwrap_err();
            assert!(why.contains(says) && !why.contains("FAKE"), "{set}: {why}");
        }
    }
}

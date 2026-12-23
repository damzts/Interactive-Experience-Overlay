use serde::Deserialize;

/// The one person allowed to command the persona.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Host {
    /// Twitch `user_id`. A login can be renamed, an id cannot.
    #[serde(default)]
    pub user_id: Option<String>,
}

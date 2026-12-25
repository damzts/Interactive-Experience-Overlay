//! Starts the reader of Twitch, if it is on. It does not know where that runs.

use crate::{Config, IRC_URL, Ignored, Reader, TwitchNode, follows, login};
use pulse_link::{Error, Place};
use pulse_settings::Given;
use std::net::SocketAddr;

/// `fake` is connected to instead of Twitch, for tests.
pub async fn start(given: Given<'_>, fake: Option<SocketAddr>, place: &impl Place) -> Result<(), Error> {
    let Some(twitch) = &given.config.twitch else { return Ok(()) };
    let reader = Reader::new(Config {
        channel: twitch.channel.clone(),
        irc_url: fake.map_or(IRC_URL.into(), |at| format!("ws://{at}/irc")),
        ignored: Ignored { logins: twitch.ignore.clone(), host_id: given.config.host.user_id.clone() },
        follows: twitch.client_id().map(|client_id| follows::Config {
            client_id: client_id.into(),
            login: login::file(given.home),
            urls: fake.map_or_else(Default::default, |at| follows::Urls {
                id: format!("http://{at}/oauth2"),
                api: format!("http://{at}/helix"),
                events: format!("ws://{at}/ws"),
            }),
        }),
        timing: Default::default(),
    });
    place.node(move || Ok(TwitchNode::start(reader.clone()))).await
}

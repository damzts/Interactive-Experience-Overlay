use pulse_core::config::Config as File;
use pulse_twitch::{Config, IRC_URL, Timing, run};
use std::{io::ErrorKind, process::exit};

/// The hub password from `pulse.toml`. No file means a `--dev-open` hub, which asks for none.
fn hub_key() -> Result<Option<String>, String> {
    let text = match std::fs::read_to_string("pulse.toml") {
        Ok(text) => text,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read pulse.toml: {e}")),
    };
    let file = File::parse(&text).map_err(|e| format!("pulse.toml: {e}"))?;
    let key = file.key("twitch").ok_or("pulse.toml has no [[pass]] with who = \"twitch\" and a key")?;
    Ok(Some(key.into()))
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let channel = std::env::args().nth(1).or_else(|| std::env::var("TWITCH_CHANNEL").ok()).unwrap_or_else(|| {
        eprintln!("usage: pulse-twitch <channel>   (or TWITCH_CHANNEL)");
        exit(2)
    });
    let hub_key = hub_key().unwrap_or_else(|e| {
        eprintln!("pulse-twitch: {e}");
        exit(2)
    });
    run(Config {
        hub_url: std::env::var("PULSE_URL").unwrap_or_else(|_| "ws://127.0.0.1:7777/ws".into()),
        hub_key,
        channel,
        irc_url: IRC_URL.into(),
        follows: None,
        timing: Timing::default(),
    })
    .await;
}

use pulse_twitch::{Config, IRC_URL, Timing, run};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let channel = std::env::args().nth(1).or_else(|| std::env::var("TWITCH_CHANNEL").ok()).unwrap_or_else(|| {
        eprintln!("usage: pulse-twitch <channel>   (or TWITCH_CHANNEL)");
        std::process::exit(2)
    });
    run(Config {
        hub_url: std::env::var("PULSE_URL").unwrap_or_else(|_| "ws://127.0.0.1:7777/ws".into()),
        hub_key: std::env::var("PULSE_KEY").ok(),
        channel,
        irc_url: IRC_URL.into(),
        timing: Timing::default(),
    })
    .await;
}

//! Prints every signal the hub carries: `cargo run -p pulse-link --example tail [url]`.

use pulse_link::{Join, Link};
use pulse_wire::Down;

#[tokio::main]
async fn main() -> Result<(), pulse_link::Error> {
    let url = std::env::args().nth(1).unwrap_or_else(|| "ws://127.0.0.1:7777/ws".into());
    let mut link = Link::join(&url, Join { who: "tail".into(), hear: vec!["**".into()], ..Default::default() }).await?;
    while let Some(frame) = link.recv().await? {
        if let Down::Signal(s) = frame {
            println!("{:>5} {:<16} {:<10} {}", s.n, s.topic, s.from, s.body);
        }
    }
    Ok(())
}

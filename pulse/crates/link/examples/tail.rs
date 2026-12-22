//! Prints every signal the hub carries: `cargo run -p pulse-link --example tail [url]`. Also the
//! reference for a node that runs as its own program.

use pulse_link::{Grant, Node, Out, node::remote};
use pulse_wire::Signal;

struct Tail;

impl Node for Tail {
    const WHO: &str = "tail";
    const MAY: Grant = Grant { hear: &["**"], ..Grant::NONE };

    fn on_signal(&mut self, s: &Signal, _out: &mut Out) {
        println!("{:>5} {:<16} {:<10} {}", s.n, s.topic, s.from, s.body);
    }

    fn on_reset(&mut self, _out: &mut Out) {
        println!("----- signals were missed -----");
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();
    let url = std::env::args().nth(1).unwrap_or_else(|| "ws://127.0.0.1:7777/ws".into());
    remote(&url, None, Tail).await
}

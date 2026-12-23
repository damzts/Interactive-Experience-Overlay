//! A Twitch on this PC, to try the login and follows on a real hub without an account. It prints
//! what to set, and then takes orders on stdin.

#[path = "../tests/fake/mod.rs"]
mod fake;

use fake::{CHANNEL, CLIENT_ID, Fake};

const ORDERS: &str =
    "orders: approve [login] | follow <name> | crowd <count> | expire | withdraw | close | move <name>";

#[tokio::main]
async fn main() {
    let fake = Fake::start().await;
    println!("Start a debug build of the hub with PULSE_FAKE_TWITCH={}", fake.addr);
    println!("and with `channel = \"{CHANNEL}\"` and `client_id = \"{CLIENT_ID}\"` under [twitch].\n{ORDERS}");
    let mut told = 0;
    for line in std::io::stdin().lines().map_while(Result::ok) {
        told += 1;
        let (order, rest) = line.trim().split_once(' ').unwrap_or((line.trim(), ""));
        match order {
            "approve" => fake.approve(if rest.is_empty() { CHANNEL } else { rest }),
            "follow" => fake.follow(&format!("m{told}"), rest),
            "crowd" => (0..rest.parse().unwrap_or(300)).for_each(|n| {
                fake.follow(&format!("m{told}-{n}"), &format!("Bot{told}_{n}"));
            }),
            "expire" => fake.expire(),
            "withdraw" => fake.withdraw(),
            "close" => fake.close(),
            "move" => fake.move_on(rest),
            _ => println!("{ORDERS}"),
        }
        println!("ok. codes and renewals so far: {:?}, sockets told of follows: {}", fake.asked(), fake.told());
    }
}

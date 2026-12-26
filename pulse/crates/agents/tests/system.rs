//! That a changed `system.toml` changes what the parts do. It has a program of its own, because the file is read once.

use pulse_agents::{
    budget::{cost, worst_case},
    floor::Floor,
};
use pulse_settings::{config::Model, system};

#[test]
fn the_parts_go_by_the_file() {
    system::open(
        "[hub]\nqueue = 300\nrestart_seconds = 2\n[claude.price.haiku]\ninput = 0.25\n[huddle]\nquiet_seconds = 20",
    )
    .unwrap();
    let limits = system::get().limits();
    assert_eq!((limits.queue, limits.restart_ms, limits.rate.0), (300, 2_000, 50));
    // A quarter of a dollar and, as the file comes, half a dollar for a million.
    assert_eq!(cost(Some(Model::Haiku), 1_000_000, 1_000_000), 750_000_000);
    assert_eq!(worst_case(Model::Haiku, 0, 0), 1_000 * 250, "the limit is counted with it too");
    let mut floor = Floor::default();
    floor.host_spoke(1_000);
    floor.begin(["well"], 1_000);
    assert!(floor.next(20_999).is_none() && floor.next(21_000).is_some(), "a huddle waits for a longer silence");
    assert!(system::open("").is_err(), "it is read once");
}

//! That votes and hints go by `system.toml`. It has a program of its own, because the file is read once.

use pulse_settings::{Language, config::Vote, system, viewers::Can};
use pulse_world::{hints::Hints, vote::Votes};

const MINUTE: u64 = 60_000;

#[test]
fn votes_and_hints_go_by_the_file() {
    system::open("[votes]\nnotice_seconds = 300\n[hints]\nshow_seconds = 90").unwrap();
    let mut votes = Votes::new(Vote::default(), vec![], 1);
    assert_eq!(votes.announce(None, 0).unwrap().in_ms, 5 * MINUTE);
    assert!(!votes.due(5 * MINUTE - 1) && votes.due(5 * MINUTE));

    let mut hints = Hints::new(&[Can::BeRead, Can::Stir], Language::English);
    let mut asks = |now: u64| {
        hints.ask();
        hints.due(now).is_some()
    };
    assert!(asks(0));
    assert!(!asks(89_999), "the one before is still on screen");
    assert!(asks(90_000));
}

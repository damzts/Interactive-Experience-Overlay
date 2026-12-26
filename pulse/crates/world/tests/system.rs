//! That votes and hints go by `system.toml`. It has a program of its own, because the file is read once.

use pulse_settings::{Language, config::Vote, system, viewers::Can};
use pulse_world::{hints::Hints, vote::Votes};

const MINUTE: u64 = 60_000;

#[test]
fn votes_and_hints_go_by_the_file() {
    system::open(
        "[chat]\nactive_minutes = 6\n[votes]\nnotice_seconds = 300\n[hints]\nactive_viewers = 1\nshow_seconds = 90",
    )
    .unwrap();
    let config = Vote { every_minutes: 10, min_voters: 1, ..Vote::default() };
    let mut votes = Votes::new(config, vec![], 1);
    assert!(!votes.due(0));
    votes.hear("viewer", "hi", 5 * MINUTE);
    assert!(votes.coming(5 * MINUTE - 1).is_none(), "more than five minutes before");
    assert_eq!(votes.coming(5 * MINUTE).unwrap().in_ms, 5 * MINUTE, "who wrote now still counts at the vote");

    let mut hints = Hints::new(MINUTE, &[Can::BeRead, Can::Stir], Language::English);
    assert!(hints.due(0).is_none());
    assert!(hints.due(MINUTE).is_none(), "nobody is there");
    hints.hear("viewer", MINUTE);
    assert!(hints.due(MINUTE).is_some(), "one viewer is enough");
    assert!(hints.due(2 * MINUTE).is_none(), "the one before is still on screen");
    assert!(hints.due(MINUTE + 90_000).is_some());
}

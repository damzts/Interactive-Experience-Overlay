//! A pass grants a subscription only if it covers it, so coverage must never over-promise.

use proptest::prelude::*;
use pulse_wire::topic::{covers, matches};

fn dotted(segments: &'static [&'static str]) -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(segments), 1..5).prop_map(|s| s.join("."))
}

fn pattern() -> impl Strategy<Value = String> {
    dotted(&["a", "b", "*", "**"])
}

fn topic() -> impl Strategy<Value = String> {
    dotted(&["a", "b", "c"])
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(20_000))]

    #[test]
    fn a_covered_pattern_never_reaches_past_the_pass(pass in pattern(), wanted in pattern(), t in topic()) {
        if covers(&pass, &wanted) && matches(&wanted, &t) {
            prop_assert!(matches(&pass, &t));
        }
    }

    #[test]
    fn matching_a_topic_is_covering_it(p in pattern(), t in topic()) {
        prop_assert_eq!(matches(&p, &t), covers(&p, &t));
    }
}

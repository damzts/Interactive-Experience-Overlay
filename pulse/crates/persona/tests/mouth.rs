//! The mouth's policy, rule by rule and then under random traffic.

use proptest::prelude::*;
use pulse_persona::mouth::{Act, Line, Mouth, est_ms};
use pulse_wire::persona::{Kind, Mood, Outcome};
use std::collections::{HashMap, HashSet};

/// The source of the lines that the host asked for.
const HOST: &str = "host";

fn line(id: &str, kind: Kind, source: &str, text: &str) -> Line {
    Line {
        id: id.into(),
        text: text.into(),
        kind,
        mood: Mood::Neutral,
        source: source.into(),
        asked: source == HOST,
        persona: None,
        about: None,
    }
}

/// `+a` for a speak of line `a`, `a` for spoken, `a:why` for dropped.
fn log(acts: Vec<Act>) -> Vec<String> {
    acts.into_iter()
        .map(|a| match a {
            Act::Speak(s) => format!("+{}", s.line_id),
            Act::Done { done, .. } => match done.why {
                Some(why) => format!("{}:{why}", done.line_id),
                None => done.line_id,
            },
        })
        .collect()
}

#[test]
fn one_line_at_a_time_highest_kind_next() {
    let mut m = Mouth::new("main", &[]);
    assert_eq!(log(m.offer(line("a", Kind::Read, "r", "one"), 0)), ["+a"]);
    assert_eq!(log(m.offer(line("b", Kind::Reply, "s", "two"), 10)), [""; 0]);
    assert_eq!(log(m.offer(line("c", Kind::Attention, HOST, "three"), 20)), [""; 0], "never cut mid-line");
    assert_eq!(log(m.tick(est_ms("one"))), ["a", "+c"]);
}

#[test]
fn everybody_shares_one_mouth_and_each_line_says_whose_it_is() {
    let mut m = Mouth::new("main", &[]);
    let kaz = Line { persona: Some("kaz".into()), ..line("b", Kind::Reply, "s", "two") };
    let mut acts = m.offer(line("a", Kind::Read, "r", "one"), 0);
    acts.extend(m.offer(kaz, 10));
    acts.extend(m.tick(est_ms("one")));
    acts.extend(m.shush());
    let who: Vec<_> = acts
        .into_iter()
        .map(|act| match act {
            Act::Speak(s) => (s.line_id, s.persona),
            Act::Done { done, .. } => (done.line_id, done.persona),
        })
        .collect();
    let said = |id: &str, by: &str| (id.to_string(), by.to_string());
    assert_eq!(who, [said("a", "main"), said("a", "main"), said("b", "kaz"), said("b", "kaz")]);
}

#[test]
fn old_lines_and_thoughts_over_speech_are_dropped() {
    let mut m = Mouth::new("main", &[]);
    m.offer(line("a", Kind::Attention, HOST, &"x".repeat(200)), 0);
    assert_eq!(log(m.offer(line("t", Kind::Thought, "amb", "hm"), 1)), ["t:busy"]);
    m.offer(line("b", Kind::Read, "r", "soon stale"), 2);
    assert_eq!(log(m.tick(30_000)), ["a", "b:stale"]);
}

#[test]
fn sources_are_rate_limited_and_repeats_and_bad_lines_dropped() {
    let mut m = Mouth::new("main", &["Bad Word".into()]);
    m.offer(line("a", Kind::Reply, "s", "hi"), 0);
    assert_eq!(log(m.offer(line("r", Kind::Read, "s", "yo"), 500)), ["r:rate"]);
    assert_eq!(log(m.offer(line("c", Kind::Reply, "u", " HI "), 4_000)), ["a", "c:duplicate"]);
    assert_eq!(log(m.offer(line("d", Kind::Reply, "u", "a bad  word"), 8_000)), ["d:denied"]);
    assert_eq!(log(m.offer(line("d", Kind::Reply, "u", "a b\u{ad}ad word"), 8_000)), ["d:denied"]);
    assert_eq!(log(m.offer(line("e", Kind::Reply, "u", &"x".repeat(301)), 12_000)), ["e:too_long"]);
    assert_eq!(log(m.offer(line("f", Kind::Reply, "u", "  "), 16_000)), ["f:empty"]);
}

#[test]
fn an_answer_that_comes_too_soon_waits_for_its_time() {
    let mut m = Mouth::new("main", &[]);
    assert_eq!(log(m.offer(line("a", Kind::Reply, "s", "hi"), 0)), ["+a"]);
    assert_eq!(log(m.offer(line("b", Kind::Reply, "s", "yo"), 1)), [""; 0]);
    assert_eq!(log(m.offer(line("r", Kind::Read, "r", "chat"), 2)), [""; 0]);
    assert_eq!(log(m.tick(2_000)), ["a", "+r"], "somebody else may talk in the gap between two answers");
    assert_eq!(log(m.tick(4_000)), ["r", "+b"]);
    assert_eq!(log(m.offer(line("c", Kind::Reply, "s", "ho"), 4_001)), [""; 0]);
    assert_eq!(log(m.tick(6_999)), ["b"]);
    assert_eq!(log(m.tick(7_000)), ["+c"]);
}

#[test]
fn what_the_host_asked_for_skips_only_the_limits_meant_for_chat() {
    let mut m = Mouth::new("main", &["bad word".into()]);
    let code = |id| line(id, Kind::Attention, HOST, "That code is wrong.");
    assert_eq!(log(m.offer(code("a"), 0)), ["+a"]);
    assert_eq!(log(m.offer(code("b"), 100)), ["b:duplicate"], "it is being said right now");
    assert_eq!(log(m.offer(code("c"), 10_000)), ["a", "+c"]);
    assert_eq!(log(m.offer(line("d", Kind::Read, HOST, "one"), 20_000)), ["c", "+d"]);
    assert_eq!(log(m.offer(line("e", Kind::Read, HOST, "two"), 20_001)), [""; 0], "waits, and is not dropped");
    assert_eq!(log(m.offer(line("f", Kind::Reply, HOST, "a bad word"), 20_002)), ["f:denied"]);
    assert_eq!(log(m.offer(line("g", Kind::Read, "chat-reader", "three"), 20_003)), ["g:rate"]);
}

#[test]
fn a_full_queue_keeps_the_more_urgent_line() {
    let mut m = Mouth::new("main", &[]);
    m.offer(line("now", Kind::Attention, HOST, "now"), 0);
    for i in 0..16 {
        m.offer(line(&format!("q{i}"), Kind::Attention, HOST, &format!("q{i}")), 0);
    }
    assert_eq!(log(m.offer(line("low", Kind::Reply, "s", "low"), 0)), ["low:full"]);

    let mut m = Mouth::new("main", &[]);
    for i in 0..17 {
        m.offer(line(&format!("q{i}"), Kind::Attention, "lamp", &format!("q{i}")), 0);
    }
    assert_eq!(log(m.offer(line("host", Kind::Attention, HOST, "host"), 0)), ["q16:full"], "a program makes room");
}

#[test]
fn shush_drops_everything_including_the_line_being_said() {
    let mut m = Mouth::new("main", &[]);
    m.offer(line("a", Kind::Attention, HOST, "one"), 0);
    m.offer(line("b", Kind::Attention, HOST, "two"), 0);
    m.committed("a", 7);
    let acts = m.shush();
    assert!(matches!(&acts[0], Act::Done { spoke: Some(7), .. }));
    assert_eq!(log(acts), ["a:shush", "b:shush"]);
    assert_eq!(log(m.tick(60_000)), [""; 0]);
}

#[derive(Debug, Clone)]
enum Op {
    Offer(Kind, u8, u8),
    Wait(u64),
    Shush,
}

fn op() -> impl Strategy<Value = Op> {
    let kind = prop::sample::select(&[Kind::Thought, Kind::Read, Kind::Reply, Kind::Digest, Kind::Attention][..]);
    prop_oneof![
        6 => (kind, 0..3u8, 0..40u8).prop_map(|(k, s, t)| Op::Offer(k, s, t)),
        4 => (1..15_000u64).prop_map(Op::Wait),
        1 => Just(Op::Shush),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2_000))]

    #[test]
    fn never_two_at_once_never_cut_and_every_line_ends_once(ops in prop::collection::vec(op(), 0..120)) {
        let mut m = Mouth::new("main", &[]);
        let (mut now, mut offered, mut ended) = (0, HashSet::new(), HashMap::new());
        let mut open: Option<(String, u64)> = None;
        let mut steps = ops;
        // Long enough afterwards for every queued line to play out or go stale.
        steps.extend(std::iter::repeat_n(Op::Wait(19_000), 20));
        for (i, step) in steps.into_iter().enumerate() {
            let shushing = matches!(step, Op::Shush);
            let acts = match step {
                Op::Offer(kind, source, text) => {
                    offered.insert(i.to_string());
                    let source = [HOST, "a", "b"][source as usize];
                    m.offer(line(&i.to_string(), kind, source, &"x".repeat(text as usize + 1)), now)
                }
                Op::Wait(ms) => {
                    now += ms;
                    m.tick(now)
                }
                Op::Shush => m.shush(),
            };
            for act in acts {
                match act {
                    Act::Speak(s) => {
                        prop_assert!(open.is_none(), "two lines at once");
                        open = Some((s.line_id, now + s.est_ms));
                    }
                    Act::Done { done, .. } => {
                        if let Some((_, until)) = open.take_if(|(id, _)| *id == done.line_id) {
                            prop_assert!(shushing || (done.outcome == Outcome::Spoken && now >= until), "cut mid-line");
                        }
                        prop_assert!(ended.insert(done.line_id, ()).is_none(), "ended twice");
                    }
                }
            }
        }
        prop_assert!(open.is_none());
        prop_assert_eq!(ended.into_keys().collect::<HashSet<_>>(), offered);
    }
}

#[test]
fn a_voiced_line_lasts_as_long_as_its_clip() {
    let mut m = Mouth::new("main", &[]);
    m.offer(line("a", Kind::Attention, HOST, "hi"), 0);
    m.voiced("a", 500, 6_000);
    assert_eq!(log(m.tick(6_799)), [""; 0]);
    assert_eq!(log(m.tick(6_800)), ["a"]);
}

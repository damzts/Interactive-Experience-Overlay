//! That the mouth goes by `system.toml`. It has a program of its own, because the file is read once.

use pulse_persona::mouth::{Act, Line, Mouth};
use pulse_settings::system;
use pulse_wire::persona::{Kind, Mood};

#[test]
fn the_mouth_goes_by_the_file() {
    system::open("[mouth]\nqueue = 1\ngap_seconds = 0\nlongest_clip_seconds = 5\nread_gap_seconds = 40").unwrap();
    let mut mouth = Mouth::new("main", &[]);
    let mut offer = |id: &str| {
        let line = Line {
            id: id.into(),
            text: id.into(),
            kind: Kind::Attention,
            mood: Mood::Neutral,
            source: "s".into(),
            asked: false,
            persona: None,
            about: None,
        };
        let acts = mouth.offer(line, 0);
        acts.into_iter().find_map(|act| if let Act::Done { done, .. } = act { done.why } else { None })
    };
    assert_eq!((offer("said"), offer("waits")), (None, None), "there is no gap");
    assert_eq!(offer("late").as_deref(), Some("full"));
    mouth.voiced("said", 0, 60_000);
    assert!(mouth.tick(5_200).is_empty() && !mouth.tick(5_300).is_empty(), "the clip holds it for 5 seconds");

    let mut mouth = Mouth::new("main", &[]);
    let mut refused = |id: &str, now: u64| {
        let line = Line {
            id: id.into(),
            text: id.into(),
            kind: Kind::Read,
            mood: Mood::Neutral,
            source: "s".into(),
            asked: false,
            persona: None,
            about: None,
        };
        let acts = mouth.offer(line, now);
        acts.into_iter().find_map(|act| if let Act::Done { done, .. } = act { done.why } else { None })
    };
    assert_eq!(refused("one", 0), None);
    assert_eq!(refused("two", 39_999).as_deref(), Some("rate"));
    assert_eq!(refused("three", 40_000), None);
}

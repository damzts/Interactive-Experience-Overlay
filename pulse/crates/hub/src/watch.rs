//! `pulse --watch`: prints what is said on the hub, with what caused it. It goes to the window and never to the log, because
//! chat is not kept.

use pulse_hub::Hub;
use pulse_wire::{Signal, topic};
use std::{collections::BTreeMap, sync::Arc, time::Duration};

const LOOK: Duration = Duration::from_millis(100);
/// So many signals back a cause is still known.
const KEPT: usize = 4096;
/// Of what is in a signal.
const LETTERS: usize = 300;

/// What was said, by its number: how it is called here, and its cause.
#[derive(Default)]
struct Story(BTreeMap<u64, (String, Option<u64>)>);

impl Story {
    /// The line for a signal. What is in it is only told for the topics of `open`.
    fn line(&mut self, sig: &Signal, open: Option<&str>) -> String {
        self.0.insert(sig.n, (format!("{} ({})", sig.topic, sig.from), sig.re));
        while self.0.len() > KEPT {
            self.0.pop_first();
        }
        let causes = std::iter::successors(self.0.get(&sig.n), |(_, re)| self.0.get(&(*re)?));
        let mut chain: Vec<&str> = causes.map(|(name, _)| name.as_str()).collect();
        chain.reverse();
        let mut line = format!("{:>6}  {}", sig.n, chain.join(" > "));
        if open.is_some_and(|open| topic::matches(open, &sig.topic)) {
            // As JSON, so that nothing in it can move the cursor of the window.
            let body = sig.body.to_string();
            line.push_str("\n        ");
            line.extend(body.chars().filter(|c| !c.is_control()).take(LETTERS));
            if body.chars().count() > LETTERS {
                line.push('…');
            }
        }
        line
    }
}

pub fn watch(hub: Arc<Hub>, open: Option<String>) {
    tokio::spawn(async move {
        let (mut story, mut last) = (Story::default(), 0);
        loop {
            let news: Vec<Signal> = hub.bus().since(last).cloned().collect();
            for sig in &news {
                println!("{}", story.line(sig, open.as_deref()));
                last = sig.n;
            }
            tokio::time::sleep(LOOK).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_line_has_the_whole_story_and_what_is_in_it_only_if_asked() {
        let mut story = Story::default();
        let mut line = |n: u64, topic: &str, re: Option<u64>, open: Option<&str>| {
            let (topic, from) = (topic.to_string(), topic.split('.').next().unwrap().to_string());
            let body = json!({"text": "secret\u{1b}[2J"});
            story.line(&Signal { n, at: 0, topic, from, re, root: 1, depth: 0, body }, open)
        };
        assert_eq!(line(1, "door.hello", None, None), "     1  door.hello (door)");
        assert_eq!(line(2, "rules.x", Some(1), Some("door.*")), "     2  door.hello (door) > rules.x (rules)");
        let open = line(3, "stage.put", Some(2), Some("stage.*"));
        assert!(open.starts_with("     3  door.hello (door) > rules.x (rules) > stage.put (stage)\n"), "{open}");
        assert!(open.contains("secret") && !open.contains('\u{1b}'), "{open}");
        assert_eq!(line(9, "late.one", Some(7), None), "     9  late.one (late)", "its cause is gone");
    }
}

//! One joined node as the hub sees it. Every node, in-process or remote, gets one, so
//! there is a single place where a pass is enforced.

use crate::{pass::Pass, refusal::Refusal};
use pulse_wire::{Code, topic};

pub struct Session {
    pub who: String,
    pub pass: Pass,
    /// Only what was both asked for and allowed by the pass.
    pub hear: Vec<String>,
    /// Asked for and not allowed.
    pub denied: Vec<String>,
}

impl Session {
    pub fn new(who: String, pass: Pass, asked: Vec<String>) -> Self {
        let (hear, denied) = asked.into_iter().partition(|p| pass.hear.iter().any(|g| topic::covers(g, p)));
        Self { who, pass, hear, denied }
    }

    pub fn may_say(&self, topic: &str) -> Result<(), Refusal> {
        match topic::matches_any(&self.pass.say, topic) {
            true => Ok(()),
            false => Err(Refusal::new(Code::Denied, format!("pass does not cover {topic}"))),
        }
    }

    pub fn hears(&self, topic: &str) -> bool {
        topic::matches_any(&self.hear, topic)
    }
}

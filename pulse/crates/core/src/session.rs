//! One joined node as the hub sees it. Every node, in-process or remote, gets one, so
//! there is a single place where a pass is enforced.

use crate::{pass::Pass, refusal::Refusal};
use pulse_wire::{Code, topic};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Full,
    /// Who, what topic and when. The body is `null`.
    Envelope,
}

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
        let allowed = |p: &String| pass.hear.iter().chain(&pass.peek).any(|g| topic::covers(g, p));
        let (hear, denied) = asked.into_iter().partition(allowed);
        Self { who, pass, hear, denied }
    }

    pub fn may_say(&self, topic: &str) -> Result<(), Refusal> {
        match topic::matches_any(&self.pass.say, topic) {
            true => Ok(()),
            false => Err(Refusal::new(Code::Denied, format!("pass does not cover {topic}"))),
        }
    }

    /// How much of a signal on `topic` this node gets, if anything. The one place that
    /// decides, for live delivery and catch-up alike.
    pub fn view(&self, topic: &str) -> Option<View> {
        if !topic::matches_any(&self.hear, topic) {
            return None;
        }
        Some(if topic::matches_any(&self.pass.hear, topic) { View::Full } else { View::Envelope })
    }
}
